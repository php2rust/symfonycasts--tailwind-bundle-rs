//! Port of `config/services.php`: the builder, the version finder, the
//! commands and the `AssetMapper` compiler.
//!
//! The file is embedded at [`SERVICES_PHP`] (see
//! [`php2rs_rustfony_finder::embedded`]); [`php_files`] gives its port to the
//! `PhpFileLoader` that loads it.
//!
//! Upstream: symfonycasts/tailwind-bundle config/services.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_finder::embedded;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};

use crate::asset_mapper::tailwind_css_asset_compiler::CLASS as TAILWIND_CSS_ASSET_COMPILER;
use crate::command::tailwind_build_command::CLASS as TAILWIND_BUILD_COMMAND;
use crate::command::tailwind_init_command::CLASS as TAILWIND_INIT_COMMAND;
use crate::command::tailwind_update_command::CLASS as TAILWIND_UPDATE_COMMAND;
use crate::symfonycasts_tailwind_bundle::PACKAGE_DIR;
use crate::tailwind_builder::CLASS as TAILWIND_BUILDER;
use crate::tailwind_version_finder::CLASS as TAILWIND_VERSION_FINDER;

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
        .set(Some(".tailwind.builder"), Some(TAILWIND_BUILDER))?
        .args(php_array![
            param("kernel.project_dir"),
            abstract_arg("path to source Tailwind CSS file"),
            Value::from(format!("{}/var/tailwind", param("kernel.project_dir"))),
            abstract_arg("path to tailwind binary"),
            abstract_arg("Tailwind binary version"),
            abstract_arg("path to Tailwind CSS config file"),
            abstract_arg("path to PostCSS config file"),
            abstract_arg("Tailwind binary platform"),
            abstract_arg("process timeout in seconds"),
        ])?;

    services.set(
        Some(".tailwind.version_finder"),
        Some(TAILWIND_VERSION_FINDER),
    )?;

    services
        .set(
            Some(".tailwind.command.build"),
            Some(TAILWIND_BUILD_COMMAND),
        )?
        .args(php_array![service(".tailwind.builder")])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(Some(".tailwind.command.init"), Some(TAILWIND_INIT_COMMAND))?
        .args(php_array![
            service(".tailwind.version_finder"),
            abstract_arg("path to source Tailwind CSS file"),
            param("kernel.project_dir"),
        ])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(
            Some(".tailwind.command.update"),
            Some(TAILWIND_UPDATE_COMMAND),
        )?
        .args(php_array![
            service(".tailwind.version_finder"),
            param("kernel.project_dir"),
            abstract_arg("path to tailwind binary"),
            abstract_arg("Tailwind binary version"),
        ])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(
            Some(".tailwind.css_asset_compiler"),
            Some(TAILWIND_CSS_ASSET_COMPILER),
        )?
        .args(php_array![
            service(".tailwind.builder"),
            abstract_arg("strict mode"),
        ])?
        // run before core CssAssetUrlCompiler that resolves url() references
        .tag("asset_mapper.compiler", php_array!["priority" => 10])?;

    Ok(())
}
