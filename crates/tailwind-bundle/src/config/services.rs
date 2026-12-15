//! Port of `config/services.php`: the builder, the two commands and the
//! `AssetMapper` compiler.
//!
//! The file is embedded at [`SERVICES_PHP`] (see
//! [`symfony_finder::embedded`]); [`php_files`] gives its port to the
//! `PhpFileLoader` that loads it.
//!
//! Upstream: symfonycasts/tailwind-bundle config/services.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};
use symfony_finder::embedded;

use crate::asset_mapper::tailwind_css_asset_compiler::CLASS as TAILWIND_CSS_ASSET_COMPILER;
use crate::command::tailwind_build_command::CLASS as TAILWIND_BUILD_COMMAND;
use crate::command::tailwind_init_command::CLASS as TAILWIND_INIT_COMMAND;
use crate::symfonycasts_tailwind_bundle::PACKAGE_DIR;
use crate::tailwind_builder::CLASS as TAILWIND_BUILDER;

/// `config`, relative to the embedded vendor directory.
pub const CONFIG_DIR: &str = "symfonycasts/tailwind-bundle/config";

/// `config/services.php`, relative to [`CONFIG_DIR`].
pub const SERVICES_PHP: &str = "services.php";

/// The service files, embedded, with their Rust ports: each file's URL
/// and its port, for `PhpFileLoader::register()`.
#[must_use]
pub fn php_files() -> Vec<(String, PhpFile)> {
    debug_assert!(CONFIG_DIR.starts_with(PACKAGE_DIR));
    vec![(
        embedded::embed(&format!("{CONFIG_DIR}/{SERVICES_PHP}"), b""),
        PhpFile::callable(ConfigCallable::new(|arguments| {
            configure(&arguments.configurator)
        })),
    )]
}

/// `return static function (ContainerConfigurator $container): void { ... }`.
fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(Some("tailwind.builder"), Some(TAILWIND_BUILDER))?
        .args(php_array![
            param("kernel.project_dir"),
            abstract_arg("path to source Tailwind CSS file"),
            Value::from(format!("{}/var/tailwind", param("kernel.project_dir"))),
            abstract_arg("path to tailwind binary"),
            abstract_arg("Tailwind binary version"),
            abstract_arg("path to Tailwind CSS config file"),
            abstract_arg("path to PostCSS config file"),
            abstract_arg("Tailwind binary platform"),
        ])?;

    services
        .set(Some("tailwind.command.build"), Some(TAILWIND_BUILD_COMMAND))?
        .args(php_array![service("tailwind.builder")])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(Some("tailwind.command.init"), Some(TAILWIND_INIT_COMMAND))?
        .args(php_array![service("tailwind.builder")])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(
            Some("tailwind.css_asset_compiler"),
            Some(TAILWIND_CSS_ASSET_COMPILER),
        )?
        .args(php_array![
            service("tailwind.builder"),
            abstract_arg("strict mode"),
        ])?
        // run before core CssAssetUrlCompiler that resolves url() references
        .tag("asset_mapper.compiler", php_array!["priority" => 10])?;

    Ok(())
}
