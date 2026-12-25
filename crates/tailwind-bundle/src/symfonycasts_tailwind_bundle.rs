//! Port of `Symfonycasts\TailwindBundle\SymfonycastsTailwindBundle`: the
//! `symfonycasts_tailwind` configuration tree, and the services of
//! `config/services.php` with its arguments.
//!
//! It is an [`AbstractBundle`]; its path is the package's directory, in the
//! embedded vendor directory (see [`php2rs_rustfony_finder::embedded`]).
//!
//! Upstream: symfonycasts/tailwind-bundle src/SymfonycastsTailwindBundle.php

use std::result::Result;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_finder::embedded;
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::AbstractBundleSubclass;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{IgnoreErrors, PhpFile, SharedContainer, lock};
use symfony_http_kernel::bundle::AbstractBundle;

use crate::config::services;

/// The package's directory, relative to the embedded vendor directory.
pub const PACKAGE_DIR: &str = "symfonycasts/tailwind-bundle";

/// `SymfonycastsTailwindBundle::PLATFORMS`.
const PLATFORMS: [&str; 8] = [
    "auto",
    "linux-arm64",
    "linux-arm64-musl",
    "linux-x64",
    "linux-x64-musl",
    "macos-arm64",
    "macos-x64",
    "windows-x64",
];

/// `class SymfonycastsTailwindBundle extends AbstractBundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SymfonycastsTailwindBundle;

impl SymfonycastsTailwindBundle {
    /// `SymfonycastsTailwindBundle::class`.
    pub const CLASS: &'static str = "Symfonycasts\\TailwindBundle\\SymfonycastsTailwindBundle";

    /// `new SymfonycastsTailwindBundle()`.
    #[must_use]
    pub fn new() -> AbstractBundle<Self> {
        embedded::embed(
            &format!("{PACKAGE_DIR}/src/SymfonycastsTailwindBundle.php"),
            b"",
        );
        AbstractBundle::new(Self::CLASS, Self).with_path(format!("vendor://{PACKAGE_DIR}"))
    }
}

impl ConfigurableInterface for SymfonycastsTailwindBundle {
    /// `configure($definition)`.
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), ConfigError> {
        definition
            .root_node()
            .children()
            .array_node("input_css", None)?
            .prototype("scalar")?
            .end()
            .before_normalization()
            .cast_to_array()
            .end()?
            .info("Paths to CSS files to process through Tailwind")
            .default_value(Value::Array(PhpArray::list([Value::from(
                "%kernel.project_dir%/assets/styles/app.css",
            )])))?
            .end()
            .scalar_node("config_file")?
            .info("Path to the tailwind.config.js file")
            .default_value(Value::from("%kernel.project_dir%/tailwind.config.js"))?
            .end()
            .scalar_node("binary")?
            .info("The tailwind binary to use instead of downloading a new one")
            .default_null()?
            .end()
            .scalar_node("binary_version")?
            .info("Tailwind CLI version to download - required unless \"binary\" is set (run \"tailwind:init\" to configure)")
            .default_null()?
            .before_normalization()
            .if_string()
            .then(|version| {
                let version = version.to_php_string().unwrap_or_default();
                let bytes = version.as_bytes();
                let trimmed = bytes
                    .iter()
                    .position(|&b| b != b'v' && b != b'V')
                    .map_or(&[][..], |start| &bytes[start..]);
                let mut normalized = b"v".to_vec();
                normalized.extend_from_slice(trimmed);
                Ok(Value::from(PhpString::from(normalized)))
            })
            .end()?
            .end()
            .enum_node("binary_platform")?
            .values(PLATFORMS.into_iter().map(Value::from).collect())?
            .info("Tailwind CLI platform to download - \"auto\" will try to detect the platform automatically")
            .default_value(Value::from("auto"))?
            .end()
            .scalar_node("postcss_config_file")?
            .info("Path to PostCSS config file which is passed to the Tailwind CLI")
            .default_null()?
            .end()
            .boolean_node("strict_mode")?
            .info("When enabled, an exception will be thrown if there are no built assets (default: false in `test` env, true otherwise)")
            .default_null()?
            .end()
            .integer_node("process_timeout")?
            .info("Timeout in seconds for the Tailwind build process - use \"0\" to disable")
            .default_value(Value::from(60))?
            .end()
            .end();

        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        format!("vendor://{PACKAGE_DIR}/src/SymfonycastsTailwindBundle.php").into_bytes()
    }
}

/// `$array[$key]`, `null` when it is not set.
fn get(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or_default()
}

impl ConfigurableExtensionInterface for SymfonycastsTailwindBundle {
    /// `AbstractBundle::prependExtension()`: nothing.
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> DiResult<()> {
        Ok(())
    }

    /// `loadExtension($config, $container, $builder)`.
    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> DiResult<()> {
        configurator.import(
            "../config/services.php",
            None,
            IgnoreErrors::Bool(false),
            &Value::Null,
        )?;

        let container = lock(container);
        let strict_mode = match get(config, "strict_mode") {
            Value::Null => Value::Bool(
                container
                    .get_parameter("kernel.environment")?
                    .to_php_string()
                    .is_none_or(|environment| environment.as_bytes() != b"test"),
            ),
            strict_mode => strict_mode,
        };

        container
            .find_definition(".tailwind.css_asset_compiler")?
            .replace_argument(1, strict_mode)?;

        container
            .find_definition(".tailwind.builder")?
            .replace_argument(1, get(config, "input_css"))?
            .replace_argument(3, get(config, "binary"))?
            .replace_argument(4, get(config, "binary_version"))?
            .replace_argument(5, get(config, "config_file"))?
            .replace_argument(6, get(config, "postcss_config_file"))?
            .replace_argument(7, get(config, "binary_platform"))?
            .replace_argument(8, get(config, "process_timeout"))?;

        container
            .find_definition(".tailwind.command.init")?
            .replace_argument(1, get(config, "input_css"))?;

        container
            .find_definition(".tailwind.command.update")?
            .replace_argument(2, get(config, "binary"))?
            .replace_argument(3, get(config, "binary_version"))?;
        drop(container);

        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        services::php_files()
    }
}

impl AbstractBundleSubclass for SymfonycastsTailwindBundle {}
