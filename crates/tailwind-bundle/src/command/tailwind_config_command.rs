//! Port of `Symfonycasts\TailwindBundle\Command\TailwindConfigCommand`:
//! what `tailwind:init` and `tailwind:update` share, the bundle's
//! configuration file.
//!
//! The YAML component is always there, so the exception for a missing one
//! is not thrown.
//!
//! Upstream: symfonycasts/tailwind-bundle src/Command/TailwindConfigCommand.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_yaml::Flags;

use crate::exception::{Class, Error, Result};
use crate::php;

/// `TailwindConfigCommand::class`.
const CLASS: &str = "Symfonycasts\\TailwindBundle\\Command\\TailwindConfigCommand";

/// The bundle's key in the configuration file.
const EXTENSION: &str = "symfonycasts_tailwind";

/// `abstract class TailwindConfigCommand` (`@internal`).
#[derive(Debug, Clone)]
pub(super) struct TailwindConfigCommand {
    /// `$rootDir`.
    pub(super) root_dir: String,
}

impl TailwindConfigCommand {
    /// `bundleConfigFile()`.
    fn bundle_config_file(&self) -> String {
        format!(
            "{}/config/packages/symfonycasts_tailwind.yaml",
            self.root_dir
        )
    }

    /// `bundleConfig()`: the file's configuration, empty without a file.
    pub(super) fn bundle_config(&self) -> Result<PhpArray> {
        let file = self.bundle_config_file();
        if !php::file_exists(&file) {
            return Ok(PhpArray::new());
        }

        match symfony_yaml::parse_file(&file, Flags::NONE)
            .map_err(|e| Error::new(Class::Yaml, e.to_string()))?
        {
            Value::Array(config) => Ok(config),
            other => Err(Error::new(
                Class::TypeError,
                format!(
                    "{CLASS}::bundleConfig(): Return value must be of type array, {} returned",
                    other.debug_type()
                ),
            )),
        }
    }

    /// `writeBundleConfig($bundleConfig)`.
    pub(super) fn write_bundle_config(&self, bundle_config: PhpArray) -> Result<()> {
        let yaml = symfony_yaml::dump(&Value::Array(bundle_config), 2, 4, Flags::NONE)
            .map_err(|e| Error::new(Class::Yaml, e.to_string()))?;
        php::file_put_contents(&self.bundle_config_file(), yaml.as_bytes())
    }
}

/// `$bundleConfig['symfonycasts_tailwind'][$key] = $value`.
pub(super) fn set_option(bundle_config: &mut PhpArray, key: &str, value: Value) -> Result<()> {
    let mut options = match bundle_config.get(&Key::from(EXTENSION)).cloned() {
        Some(Value::Array(options)) => options,
        None | Some(Value::Null | Value::Bool(false)) => PhpArray::new(),
        Some(Value::String(_)) => {
            return Err(Error::new(
                Class::TypeError,
                "Cannot access offset of type string on string",
            ));
        }
        Some(_) => {
            return Err(Error::new(
                Class::Error,
                "Cannot use a scalar value as an array",
            ));
        }
    };
    options.insert(key, value);
    bundle_config.insert(EXTENSION, Value::Array(options));
    Ok(())
}

/// `$bundleConfig['symfonycasts_tailwind'][$key] ?? null`, given to a
/// `?string` parameter.
pub(super) fn string_option(bundle_config: &PhpArray, key: &str) -> Option<String> {
    bundle_config
        .get(&Key::from(EXTENSION))?
        .as_array()?
        .get(&Key::from(key))
        .filter(|value| !value.is_null())
        .map(php::string_of)
}
