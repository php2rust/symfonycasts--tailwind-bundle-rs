//! The objects of the bundle's run-time services and their constructors.
//!
//! The builder, the version finder and the `AssetMapper` compiler are Rust
//! values shared by the container ([`ServiceObject`]); the commands are
//! console commands ([`SharedCommand`]). [`register_classes`] declares
//! their constructors to a booted container.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::fmt::Debug;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use php2rs_rustfony_console::application::SharedCommand;
use php2rs_rustfony_console::command::command::Command;
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};

use crate::asset_mapper::tailwind_css_asset_compiler::{
    CLASS as TAILWIND_CSS_ASSET_COMPILER, TailwindCssAssetCompiler,
};
use crate::command::tailwind_build_command::{
    CLASS as TAILWIND_BUILD_COMMAND, TailwindBuildCommand,
};
use crate::command::tailwind_init_command::{CLASS as TAILWIND_INIT_COMMAND, TailwindInitCommand};
use crate::command::tailwind_update_command::{
    CLASS as TAILWIND_UPDATE_COMMAND, TailwindUpdateCommand,
};
use crate::exception::Error;
use crate::php;
use crate::tailwind_builder::{
    CLASS as TAILWIND_BUILDER, TailwindBuilder, TailwindBuilderArgs, console_error,
};
use crate::tailwind_version_finder::{CLASS as TAILWIND_VERSION_FINDER, TailwindVersionFinder};

/// A service whose object is a Rust value shared by the container.
#[derive(Debug, Clone)]
pub struct ServiceObject<T> {
    class: &'static str,
    /// The Rust value.
    pub inner: Arc<T>,
}

impl<T: Debug + Send + Sync + 'static> ServiceObject<T> {
    /// `inner` as a PHP object of the class `class`.
    #[must_use]
    pub fn value(class: &'static str, inner: T) -> Value {
        Value::Object(new_object(Self {
            class,
            inner: Arc::new(inner),
        }))
    }

    /// The Rust value of a PHP value, if it is one.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<T>> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| Arc::clone(&object.inner))
    }
}

impl<T: Debug + Send + Sync + 'static> PhpObject for ServiceObject<T> {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.class == TAILWIND_CSS_ASSET_COMPILER
            && class.trim_start_matches('\\').eq_ignore_ascii_case(
                "Symfony\\Component\\AssetMapper\\Compiler\\AssetCompilerInterface",
            )
    }
}

/// The `.tailwind.builder` service.
pub type TailwindBuilderObject = ServiceObject<TailwindBuilder>;
/// The `.tailwind.version_finder` service.
pub type TailwindVersionFinderObject = ServiceObject<TailwindVersionFinder>;
/// The `.tailwind.css_asset_compiler` service.
pub type TailwindCssAssetCompilerObject = ServiceObject<TailwindCssAssetCompiler>;

/// The bundle's exception, thrown out of a constructor.
fn di_error(error: &Error) -> DiError {
    DiError::new(
        ErrorKind::Other(error.class.name().to_owned()),
        error.message.clone(),
    )
}

/// A `TypeError` of `$class::__construct()`'s argument `#position`.
fn type_error(class: &str, position: i64, name: &str, types: &str, value: &Value) -> DiError {
    DiError::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {types}, {} given",
            value.debug_type()
        ),
    )
}

/// A `string` or `?string` argument.
fn string_argument(
    class: &str,
    arguments: &PhpArray,
    position: i64,
    name: &str,
    nullable: bool,
) -> DiResult<Option<String>> {
    match arguments.get(&Key::Int(position - 1)).cloned() {
        Some(Value::Null) | None if nullable => Ok(None),
        Some(value @ (Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
            Ok(Some(php::string_of(&value)))
        }
        other => Err(type_error(
            class,
            position,
            name,
            if nullable { "?string" } else { "string" },
            &other.unwrap_or_default(),
        )),
    }
}

/// An `array` argument, of strings.
fn strings_argument(
    class: &str,
    arguments: &PhpArray,
    position: i64,
    name: &str,
) -> DiResult<Vec<String>> {
    match arguments
        .get(&Key::Int(position - 1))
        .cloned()
        .unwrap_or_default()
    {
        Value::Array(strings) => Ok(strings.values().map(php::string_of).collect()),
        other => Err(type_error(class, position, name, "array", &other)),
    }
}

/// An argument that is a [`ServiceObject`] of the class `type`.
fn service_argument<T: Debug + Send + Sync + 'static>(
    class: &str,
    arguments: &PhpArray,
    position: i64,
    name: &str,
    r#type: &str,
) -> DiResult<Arc<T>> {
    let value = arguments
        .get(&Key::Int(position - 1))
        .cloned()
        .unwrap_or_default();
    ServiceObject::of(&value).ok_or_else(|| type_error(class, position, name, r#type, &value))
}

/// A command, or what its constructor throws, as the container holds it.
fn command(command: php2rs_rustfony_console::Result<Command>) -> DiResult<Value> {
    command
        .map(|command| SharedCommand::new(command).to_value())
        .map_err(|e| di_error(&console_error(&e)))
}

/// `new TailwindBuilder($projectRootDir, $inputPaths, $tailwindVarDir,
/// $binaryPath, $binaryVersion, $configPath, $postCssConfigPath,
/// $binaryPlatform, $processTimeout)`.
fn new_tailwind_builder(arguments: &PhpArray) -> DiResult<Value> {
    let input_paths = strings_argument(TAILWIND_BUILDER, arguments, 2, "inputPaths")?;
    let mut args = TailwindBuilderArgs::new(
        string_argument(TAILWIND_BUILDER, arguments, 1, "projectRootDir", false)?
            .unwrap_or_default(),
        input_paths,
        string_argument(TAILWIND_BUILDER, arguments, 3, "tailwindVarDir", false)?
            .unwrap_or_default(),
    );
    args.binary_path = string_argument(TAILWIND_BUILDER, arguments, 4, "binaryPath", true)?;
    args.binary_version = string_argument(TAILWIND_BUILDER, arguments, 5, "binaryVersion", true)?;
    if arguments.get(&Key::Int(5)).is_some() {
        args.config_path = string_argument(TAILWIND_BUILDER, arguments, 6, "configPath", false)?
            .unwrap_or_default();
    }
    args.post_css_config_path =
        string_argument(TAILWIND_BUILDER, arguments, 7, "postCssConfigPath", true)?;
    if arguments.get(&Key::Int(7)).is_some() {
        args.binary_platform =
            string_argument(TAILWIND_BUILDER, arguments, 8, "binaryPlatform", false)?
                .unwrap_or_default();
    }
    match arguments.get(&Key::Int(8)) {
        Some(Value::Int(process_timeout)) => args.process_timeout = *process_timeout,
        Some(other) => {
            return Err(type_error(
                TAILWIND_BUILDER,
                9,
                "processTimeout",
                "int",
                other,
            ));
        }
        None => {}
    }
    let builder = TailwindBuilder::new(args).map_err(|e| di_error(&e))?;
    Ok(TailwindBuilderObject::value(TAILWIND_BUILDER, builder))
}

/// `new TailwindCssAssetCompiler($tailwindBuilder, $strictMode)`.
fn new_tailwind_css_asset_compiler(arguments: &PhpArray) -> DiResult<Value> {
    let builder = service_argument(
        TAILWIND_CSS_ASSET_COMPILER,
        arguments,
        1,
        "tailwindBuilder",
        TAILWIND_BUILDER,
    )?;
    let strict_mode = arguments.get(&Key::Int(1)).is_none_or(Value::is_truthy);
    Ok(TailwindCssAssetCompilerObject::value(
        TAILWIND_CSS_ASSET_COMPILER,
        TailwindCssAssetCompiler::new(builder, strict_mode),
    ))
}

/// `new TailwindVersionFinder()`.
fn new_tailwind_version_finder(_arguments: &PhpArray) -> DiResult<Value> {
    let finder = TailwindVersionFinder::new().map_err(|e| di_error(&e))?;
    Ok(TailwindVersionFinderObject::value(
        TAILWIND_VERSION_FINDER,
        finder,
    ))
}

/// `new TailwindBuildCommand($tailwindBuilder)`.
fn new_tailwind_build_command(arguments: &PhpArray) -> DiResult<Value> {
    command(TailwindBuildCommand::command(service_argument(
        TAILWIND_BUILD_COMMAND,
        arguments,
        1,
        "tailwindBuilder",
        TAILWIND_BUILDER,
    )?))
}

/// `$versionFinder`, the first argument of two commands.
fn version_finder(class: &str, arguments: &PhpArray) -> DiResult<Arc<TailwindVersionFinder>> {
    service_argument(
        class,
        arguments,
        1,
        "versionFinder",
        TAILWIND_VERSION_FINDER,
    )
}

/// `new TailwindInitCommand($versionFinder, $inputCss, $rootDir)`.
fn new_tailwind_init_command(arguments: &PhpArray) -> DiResult<Value> {
    let class = TAILWIND_INIT_COMMAND;
    command(TailwindInitCommand::command(
        version_finder(class, arguments)?,
        strings_argument(class, arguments, 2, "inputCss")?,
        string_argument(class, arguments, 3, "rootDir", false)?.unwrap_or_default(),
    ))
}

/// `new TailwindUpdateCommand($versionFinder, $rootDir, $binaryPath,
/// $binaryVersion)`.
fn new_tailwind_update_command(arguments: &PhpArray) -> DiResult<Value> {
    let class = TAILWIND_UPDATE_COMMAND;
    command(TailwindUpdateCommand::command(
        version_finder(class, arguments)?,
        string_argument(class, arguments, 2, "rootDir", false)?.unwrap_or_default(),
        string_argument(class, arguments, 3, "binaryPath", true)?,
        string_argument(class, arguments, 4, "binaryVersion", true)?,
    ))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the constructors of the bundle's services.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 6] = [
        (TAILWIND_BUILDER, new_tailwind_builder),
        (TAILWIND_VERSION_FINDER, new_tailwind_version_finder),
        (TAILWIND_BUILD_COMMAND, new_tailwind_build_command),
        (TAILWIND_INIT_COMMAND, new_tailwind_init_command),
        (TAILWIND_UPDATE_COMMAND, new_tailwind_update_command),
        (TAILWIND_CSS_ASSET_COMPILER, new_tailwind_css_asset_compiler),
    ];
    for (class, constructor) in constructors {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
