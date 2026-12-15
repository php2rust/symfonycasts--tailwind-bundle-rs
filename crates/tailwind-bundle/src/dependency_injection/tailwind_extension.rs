//! Port of `Symfonycasts\TailwindBundle\DependencyInjection\TailwindExtension`:
//! the `symfonycasts_tailwind` configuration tree, and the services of
//! `config/services.php` with its arguments.
//!
//! The extension is its own configuration (`getConfiguration()` returns
//! `$this`): [`TailwindConfiguration`] is that tree.
//!
//! Upstream: symfonycasts/tailwind-bundle src/DependencyInjection/TailwindExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "file locators are shared (Arc), as the loader stores them"
)]

use std::result::Result;
use std::sync::Arc;

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_config::definition::builder::TreeBuilder;
use symfony_config::loader::LoaderInterface as _;
use symfony_config::{ConfigurationInterface, Error as ConfigError, FileLocator};
use symfony_dependency_injection::extension::extension_trait::with_shared;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::loader::{
    PhpFileLoader, SharedContainer, from_config_error, lock,
};
use symfony_dependency_injection::{ContainerBuilder, Result as DiResult};

use crate::config::services::{CONFIG_DIR, SERVICES_PHP, php_files};

/// `TailwindExtension::class`.
pub const CLASS: &str = "Symfonycasts\\TailwindBundle\\DependencyInjection\\TailwindExtension";

/// `class TailwindExtension extends Extension implements
/// ConfigurationInterface`.
#[derive(Debug)]
pub struct TailwindExtension {
    base: Extension,
}

impl Default for TailwindExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl TailwindExtension {
    /// `new TailwindExtension()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: Extension::new(CLASS),
        }
    }

    /// `load($configs, $container)` on the shared container.
    fn load_shared(&self, configs: &[PhpArray], shared: &SharedContainer) -> DiResult<()> {
        let loader = PhpFileLoader::new(
            shared.clone(),
            Arc::new(FileLocator::new([
                format!("vendor://{CONFIG_DIR}").as_bytes()
            ])),
            None,
            false,
        );
        for (path, php) in php_files() {
            loader.register(&path, php);
        }
        loader
            .load(&Value::from(SERVICES_PHP), None)
            .map_err(|e| from_config_error(&e))?;

        let config = Value::Array(
            self.base
                .process_configuration(&TailwindConfiguration, configs)?,
        );

        let container = lock(shared);
        let strict_mode = match get(&config, "strict_mode") {
            Value::Null => Value::Bool(
                container
                    .get_parameter("kernel.environment")?
                    .to_php_string()
                    .is_none_or(|environment| environment.as_bytes() != b"test"),
            ),
            strict_mode => strict_mode,
        };

        container
            .find_definition("tailwind.css_asset_compiler")?
            .replace_argument(1, strict_mode)?;

        container
            .find_definition("tailwind.builder")?
            .replace_argument(1, get(&config, "input_css"))?
            .replace_argument(3, get(&config, "binary"))?
            .replace_argument(4, get(&config, "binary_version"))?
            .replace_argument(5, get(&config, "config_file"))?
            .replace_argument(6, get(&config, "postcss_config_file"))?
            .replace_argument(7, get(&config, "binary_platform"))?;
        drop(container);

        Ok(())
    }
}

/// `$array[$key]`, `null` when it is not set.
fn get(array: &Value, key: &str) -> Value {
    array
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .cloned()
        .unwrap_or(Value::Null)
}

impl ExtensionInterface for TailwindExtension {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, configs: &[PhpArray], container: &mut ContainerBuilder) -> DiResult<()> {
        with_shared(container, |shared| self.load_shared(configs, shared))
    }

    /// `getAlias()`.
    fn get_alias(&self) -> String {
        "symfonycasts_tailwind".to_owned()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }

    /// `getConfiguration()`: the extension itself.
    fn get_configuration_class(
        &self,
        _config: &[PhpArray],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(CLASS.to_owned())
    }

    fn get_configuration(
        &self,
        _config: &[PhpArray],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(TailwindConfiguration))
    }
}

/// The extension as a `ConfigurationInterface`: its
/// `getConfigTreeBuilder()`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TailwindConfiguration;

impl ConfigurationInterface for TailwindConfiguration {
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, ConfigError> {
        let tree_builder = TreeBuilder::new("symfonycasts_tailwind")?;
        let platforms = [
            "auto",
            "linux-arm64",
            "linux-arm64-musl",
            "linux-x64",
            "linux-x64-musl",
            "macos-arm64",
            "macos-x64",
            "windows-x64",
        ];

        tree_builder
            .get_root_node()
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
            .info("Tailwind CLI version to download - null means the latest version")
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
            .values(platforms.into_iter().map(Value::from).collect())?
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
            .end();

        Ok(tree_builder)
    }
}
