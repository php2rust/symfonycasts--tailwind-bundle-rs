//! The objects of the bundle's run-time services and their constructors.
//!
//! The builder and the `AssetMapper` compiler are Rust values shared by the
//! container ([`ServiceObject`]); [`register_classes`] declares their
//! constructors to a booted container.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects"
)]

use std::fmt::Debug;
use std::sync::Arc;

use php_value::value::new_object;
use php_value::{Key, PhpArray, PhpObject, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error as DiError, ErrorKind};

use crate::asset_mapper::tailwind_css_asset_compiler::{
    CLASS as TAILWIND_CSS_ASSET_COMPILER, TailwindCssAssetCompiler,
};
use crate::exception::Error;
use crate::php;
use crate::tailwind_builder::{CLASS as TAILWIND_BUILDER, TailwindBuilder, TailwindBuilderArgs};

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

/// The `tailwind.builder` service.
pub type TailwindBuilderObject = ServiceObject<TailwindBuilder>;
/// The `tailwind.css_asset_compiler` service.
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
            TAILWIND_BUILDER,
            position,
            name,
            if nullable { "?string" } else { "string" },
            &other.unwrap_or_default(),
        )),
    }
}

/// `new TailwindBuilder($projectRootDir, $inputPaths, $tailwindVarDir,
/// $binaryPath, $binaryVersion, $configPath, $postCssConfigPath,
/// $binaryPlatform)`.
fn new_tailwind_builder(arguments: &PhpArray) -> DiResult<Value> {
    let input_paths = match arguments.get(&Key::Int(1)).cloned().unwrap_or_default() {
        Value::Array(paths) => paths.values().map(php::string_of).collect(),
        other => {
            return Err(type_error(
                TAILWIND_BUILDER,
                2,
                "inputPaths",
                "array",
                &other,
            ));
        }
    };
    let mut args = TailwindBuilderArgs::new(
        string_argument(arguments, 1, "projectRootDir", false)?.unwrap_or_default(),
        input_paths,
        string_argument(arguments, 3, "tailwindVarDir", false)?.unwrap_or_default(),
    );
    args.binary_path = string_argument(arguments, 4, "binaryPath", true)?;
    args.binary_version = string_argument(arguments, 5, "binaryVersion", true)?;
    if arguments.get(&Key::Int(5)).is_some() {
        args.config_path = string_argument(arguments, 6, "configPath", false)?.unwrap_or_default();
    }
    args.post_css_config_path = string_argument(arguments, 7, "postCssConfigPath", true)?;
    if arguments.get(&Key::Int(7)).is_some() {
        args.binary_platform =
            string_argument(arguments, 8, "binaryPlatform", false)?.unwrap_or_default();
    }
    let builder = TailwindBuilder::new(args).map_err(|e| di_error(&e))?;
    Ok(TailwindBuilderObject::value(TAILWIND_BUILDER, builder))
}

/// `new TailwindCssAssetCompiler($tailwindBuilder, $strictMode)`.
fn new_tailwind_css_asset_compiler(arguments: &PhpArray) -> DiResult<Value> {
    let builder_value = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
    let builder = TailwindBuilderObject::of(&builder_value).ok_or_else(|| {
        type_error(
            TAILWIND_CSS_ASSET_COMPILER,
            1,
            "tailwindBuilder",
            TAILWIND_BUILDER,
            &builder_value,
        )
    })?;
    let strict_mode = arguments.get(&Key::Int(1)).is_none_or(Value::is_truthy);
    Ok(TailwindCssAssetCompilerObject::value(
        TAILWIND_CSS_ASSET_COMPILER,
        TailwindCssAssetCompiler::new(builder, strict_mode),
    ))
}

/// A class constructor.
type Constructor = fn(&PhpArray) -> DiResult<Value>;

/// Declares to `registry` the constructors of the bundle's services.
pub fn register_classes(registry: &mut ClassRegistry) {
    let constructors: [(&str, Constructor); 2] = [
        (TAILWIND_BUILDER, new_tailwind_builder),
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
