//! Port of `Symfonycasts\TailwindBundle\Command\TailwindUpdateCommand`:
//! `tailwind:update`, which updates the Tailwind CSS binary to the latest
//! version within the current major.
//!
//! Upstream: symfonycasts/tailwind-bundle src/Command/TailwindUpdateCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "the version finder is a shared service (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_console::Result;
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::command::command::{Command, CommandHandler, SUCCESS};
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::output::output::OutputInterface;
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;

use super::console_error;
use super::tailwind_config_command::{TailwindConfigCommand, set_option};
use crate::exception::Error;
use crate::php;
use crate::tailwind_version_finder::TailwindVersionFinder;

/// `TailwindUpdateCommand::class`.
pub const CLASS: &str = "Symfonycasts\\TailwindBundle\\Command\\TailwindUpdateCommand";

/// `final class TailwindUpdateCommand extends TailwindConfigCommand`
/// (`@internal`).
#[derive(Debug)]
pub struct TailwindUpdateCommand {
    version_finder: Arc<TailwindVersionFinder>,
    config: TailwindConfigCommand,
    binary_path: Option<String>,
    binary_version: Option<String>,
}

impl TailwindUpdateCommand {
    /// `new TailwindUpdateCommand($versionFinder, $rootDir, $binaryPath,
    /// $binaryVersion)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(
        version_finder: Arc<TailwindVersionFinder>,
        root_dir: impl Into<String>,
        binary_path: Option<String>,
        binary_version: Option<String>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                version_finder,
                config: TailwindConfigCommand {
                    root_dir: root_dir.into(),
                },
                binary_path,
                binary_version,
            },
            None,
        )
    }
}

impl CommandHandler for TailwindUpdateCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "tailwind:update",
            Some("Updates the Tailwind CSS binary to the latest version within the current major"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut io = SymfonyStyle::new(input, output)?;

        if php::truthy(self.binary_path.as_deref()) {
            return Err(console_error(&Error::runtime(
                "Cannot update: you are managing your own Tailwind CSS binary. Update it manually.",
            )));
        }

        let Some(binary_version) = self
            .binary_version
            .as_deref()
            .filter(|version| php::truthy(Some(version)))
        else {
            return Err(console_error(&Error::runtime(
                "Cannot determine the current version. Set \"binary_version\" in your symfonycasts_tailwind config (or run \"tailwind:init\").",
            )));
        };

        io.note(&[&format!(
            "Current version: {binary_version} — looking for the latest release in the same major..."
        )])?;

        let latest_version = self
            .version_finder
            .latest_version_for(binary_version)
            .map_err(|e| console_error(&e))?;

        if latest_version == binary_version {
            io.success(&[&format!(
                "Already on the latest version ({latest_version}). Nothing to do!"
            )])?;

            return Ok(SUCCESS);
        }

        let mut bundle_config = self.config.bundle_config().map_err(|e| console_error(&e))?;

        if bundle_config.is_empty() {
            return Err(console_error(&Error::runtime(
                "You are using a non-standard Symfony setup. Update \"binary_version\" in your config manually.",
            )));
        }

        set_option(
            &mut bundle_config,
            "binary_version",
            Value::from(latest_version.as_str()),
        )
        .and_then(|()| self.config.write_bundle_config(bundle_config))
        .map_err(|e| console_error(&e))?;

        io.success(&[&format!(
            "Tailwind CSS updated from {binary_version} to {latest_version}!"
        )])?;
        io.warning(&[
            "Run \"php bin/console cache:clear\" so the updated configuration is picked up.",
        ])?;
        io.warning(&[
            "If \"tailwind:build --watch\" is running, restart it to use the new version.",
        ])?;

        Ok(SUCCESS)
    }
}
