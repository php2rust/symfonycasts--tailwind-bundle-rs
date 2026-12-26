//! Port of `Symfonycasts\TailwindBundle\Command\TailwindInitCommand`:
//! `tailwind:init`, which initializes Tailwind CSS for the project.
//!
//! The config file and the directives it writes are upstream's heredocs,
//! kept as files beside this module.
//!
//! Upstream: symfonycasts/tailwind-bundle src/Command/TailwindInitCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "the version finder is a shared service (Arc)"
)]

use std::fs;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::output::output::OutputInterface;
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;
use php2rs_rustfony_console::{ConsoleError, Result};

use super::tailwind_config_command::{TailwindConfigCommand, set_option, string_option};
use super::{console_error, wait_writing};
use crate::exception::{Class, Error};
use crate::php;
use crate::tailwind_builder::{TailwindBuilder, TailwindBuilderArgs};
use crate::tailwind_version_finder::TailwindVersionFinder;

/// `TailwindInitCommand::class`.
pub const CLASS: &str = "Symfonycasts\\TailwindBundle\\Command\\TailwindInitCommand";

/// The `tailwind.config.js` the command writes.
const TAILWIND_CONFIG: &str = include_str!("tailwind.config.js");

/// The Tailwind v3 directives.
const DIRECTIVES_V3: &str = include_str!("tailwind_directives_v3.css");

/// The Tailwind v4 directive.
const DIRECTIVES_V4: &str = include_str!("tailwind_directives_v4.css");

/// `final class TailwindInitCommand extends TailwindConfigCommand`
/// (`@internal`).
#[derive(Debug)]
pub struct TailwindInitCommand {
    version_finder: Arc<TailwindVersionFinder>,
    input_css: Vec<String>,
    config: TailwindConfigCommand,
}

impl TailwindInitCommand {
    /// `new TailwindInitCommand($versionFinder, $inputCss, $rootDir)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(
        version_finder: Arc<TailwindVersionFinder>,
        input_css: Vec<String>,
        root_dir: impl Into<String>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                version_finder,
                input_css,
                config: TailwindConfigCommand {
                    root_dir: root_dir.into(),
                },
            },
            None,
        )
    }

    /// The binary's path or version, asked and written to the bundle's
    /// configuration, which it returns.
    fn configure_binary(&self, io: &mut SymfonyStyle<'_>) -> Result<PhpArray> {
        let mut bundle_config = self.config.bundle_config().map_err(|e| console_error(&e))?;

        let (option, value) = if io.confirm(
            "Are you managing your own Tailwind CSS binary (if unsure, choose no and one will be downloaded)?",
            false,
        )? {
            let binary_path = io.ask(
                "Enter the path to your Tailwind CSS binary:",
                Some("node_modules/.bin/tailwindcss"),
                None,
            )?;
            ("binary", binary_path)
        } else {
            let major_version = io.ask("Which major version do you wish to use?", Some("4"), None)?;
            let latest_version = self
                .version_finder
                .latest_version_for(&php::string_of(&major_version))
                .map_err(|e| console_error(&e))?;
            ("binary_version", Value::from(latest_version))
        };

        set_option(&mut bundle_config, option, value)
            .and_then(|()| self.config.write_bundle_config(bundle_config.clone()))
            .map_err(|e| console_error(&e))?;
        Ok(bundle_config)
    }

    /// The builder of the new configuration.
    fn builder(&self, bundle_config: &PhpArray) -> Result<TailwindBuilder> {
        let root_dir = &self.config.root_dir;
        let mut args = TailwindBuilderArgs::new(
            root_dir.as_str(),
            self.input_css.clone(),
            format!("{root_dir}/var/tailwind"),
        );
        args.binary_path = string_option(bundle_config, "binary");
        args.binary_version = string_option(bundle_config, "binary_version");
        TailwindBuilder::new(args).map_err(|e| console_error(&e))
    }

    /// `createTailwindConfig($io, $builder)`.
    fn create_tailwind_config(
        io: &mut SymfonyStyle<'_>,
        builder: &TailwindBuilder,
    ) -> Result<bool> {
        let binary = builder.create_binary().map_err(|e| console_error(&e))?;
        if binary.is_v4().map_err(|e| console_error(&e))? {
            io.note(&["Tailwind v4 detected: skipping config file creation."])?;

            return Ok(true);
        }

        let config_file = builder.get_config_file_path().to_owned();
        if php::file_exists(&config_file) {
            io.note(&[&format!(
                "Tailwind config file already exists in \"{config_file}\""
            )])?;

            return Ok(true);
        }

        let process = builder.run_init(Some(io)).map_err(|e| console_error(&e))?;
        wait_writing(&process, io)?;
        if !process.is_successful() {
            io.error(&["Tailwind CSS init failed: see output above."])?;

            return Ok(false);
        }

        io.note(&["Updating tailwind.config.js for Symfony paths..."])?;

        php::file_put_contents(&config_file, TAILWIND_CONFIG.as_bytes())
            .map_err(|e| console_error(&e))?;

        Ok(true)
    }

    /// `addTailwindDirectives($io, $builder)`.
    fn add_tailwind_directives(io: &mut SymfonyStyle<'_>, builder: &TailwindBuilder) -> Result<()> {
        let input_file = builder
            .get_input_css_paths()
            .first()
            .cloned()
            .unwrap_or_default();
        let contents = if php::is_file(&input_file) {
            fs::read(&input_file).map_err(|e| {
                warning(&format!(
                    "file_get_contents({input_file}): Failed to open stream: {}",
                    php::io_message(&e)
                ))
            })?
        } else {
            Vec::new()
        };
        let text = String::from_utf8_lossy(&contents);
        if text.contains("@tailwind base") || text.contains("@import \"tailwindcss\"") {
            io.note(&[&format!(
                "Tailwind directives already exist in \"{input_file}\""
            )])?;

            return Ok(());
        }

        io.note(&[&format!("Adding Tailwind directives to \"{input_file}\"")])?;
        let binary = builder.create_binary().map_err(|e| console_error(&e))?;
        let tailwind_directives = if binary.is_v4().map_err(|e| console_error(&e))? {
            DIRECTIVES_V4
        } else {
            DIRECTIVES_V3
        };

        let mut new_contents = format!("{tailwind_directives}\n\n").into_bytes();
        new_contents.extend_from_slice(&contents);
        php::file_put_contents(&input_file, &new_contents).map_err(|e| console_error(&e))
    }
}

/// A PHP warning, as the console shows it.
fn warning(message: &str) -> ConsoleError {
    console_error(&Error::new(Class::Warning, message))
}

impl CommandHandler for TailwindInitCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "tailwind:init",
            Some("Initializes Tailwind CSS for your project"),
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
        let interactive = input.is_interactive();
        let mut io = SymfonyStyle::new(input, output)?;

        if !interactive {
            return Err(console_error(&Error::runtime(
                "tailwind:init command must be run interactively.",
            )));
        }

        let bundle_config = self.configure_binary(&mut io)?;
        let builder = self.builder(&bundle_config)?;

        if !Self::create_tailwind_config(&mut io, &builder)? {
            return Ok(FAILURE);
        }

        Self::add_tailwind_directives(&mut io, &builder)?;

        io.success(&["Tailwind CSS is ready to use!"])?;
        io.warning(&[
            "Run \"php bin/console cache:clear\" so the updated configuration is picked.",
        ])?;

        Ok(SUCCESS)
    }
}
