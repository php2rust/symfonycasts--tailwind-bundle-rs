//! Port of `Symfonycasts\TailwindBundle\Command\TailwindInitCommand`:
//! `tailwind:init`, which initializes Tailwind CSS for the project.
//!
//! The config file and the directives it writes are upstream's heredocs,
//! kept as files beside this module.
//!
//! Upstream: symfonycasts/tailwind-bundle src/Command/TailwindInitCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "the builder is a shared service (Arc)"
)]

use std::fs;
use std::sync::Arc;

use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::{ConsoleError, Result};

use super::{console_error, wait_writing};
use crate::exception::{Class, Error};
use crate::php;
use crate::tailwind_builder::TailwindBuilder;

/// `TailwindInitCommand::class`.
pub const CLASS: &str = "Symfonycasts\\TailwindBundle\\Command\\TailwindInitCommand";

/// The `tailwind.config.js` the command writes.
const TAILWIND_CONFIG: &str = include_str!("tailwind.config.js");

/// The Tailwind v3 directives.
const DIRECTIVES_V3: &str = include_str!("tailwind_directives_v3.css");

/// The Tailwind v4 directive.
const DIRECTIVES_V4: &str = include_str!("tailwind_directives_v4.css");

/// `class TailwindInitCommand extends Command`.
#[derive(Debug)]
pub struct TailwindInitCommand {
    tailwind_builder: Arc<TailwindBuilder>,
}

impl TailwindInitCommand {
    /// `new TailwindInitCommand($tailwindBuilder)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(tailwind_builder: Arc<TailwindBuilder>) -> Result<Command> {
        Command::with_handler(Self { tailwind_builder }, None)
    }

    /// `createTailwindConfig($io)`.
    fn create_tailwind_config(&self, io: &mut SymfonyStyle<'_>) -> Result<bool> {
        let binary = self
            .tailwind_builder
            .create_binary()
            .map_err(|e| console_error(&e))?;
        if binary.is_v4().map_err(|e| console_error(&e))? {
            io.note(&["Tailwind v4 detected: skipping config file creation."])?;

            return Ok(true);
        }

        let config_file = self.tailwind_builder.get_config_file_path().to_owned();
        if php::file_exists(&config_file) {
            io.note(&[&format!(
                "Tailwind config file already exists in \"{config_file}\""
            )])?;

            return Ok(true);
        }

        let process = self
            .tailwind_builder
            .run_init(Some(io))
            .map_err(|e| console_error(&e))?;
        wait_writing(&process, io)?;
        if !process.is_successful() {
            io.error(&["Tailwind CSS init failed: see output above."])?;

            return Ok(false);
        }

        io.note(&["Updating tailwind.config.js for Symfony paths..."])?;

        file_put_contents(&config_file, TAILWIND_CONFIG.as_bytes())?;

        Ok(true)
    }

    /// `addTailwindDirectives($io)`.
    fn add_tailwind_directives(&self, io: &mut SymfonyStyle<'_>) -> Result<()> {
        let input_file = self
            .tailwind_builder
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
        let binary = self
            .tailwind_builder
            .create_binary()
            .map_err(|e| console_error(&e))?;
        let tailwind_directives = if binary.is_v4().map_err(|e| console_error(&e))? {
            DIRECTIVES_V4
        } else {
            DIRECTIVES_V3
        };

        let mut new_contents = format!("{tailwind_directives}\n\n").into_bytes();
        new_contents.extend_from_slice(&contents);
        file_put_contents(&input_file, &new_contents)
    }
}

/// A PHP warning, as the console shows it.
fn warning(message: &str) -> ConsoleError {
    console_error(&Error::new(Class::Warning, message))
}

/// `file_put_contents($path, $contents)`.
fn file_put_contents(path: &str, contents: &[u8]) -> Result<()> {
    fs::write(path, contents).map_err(|e| {
        warning(&format!(
            "file_put_contents({path}): Failed to open stream: {}",
            php::io_message(&e)
        ))
    })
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
        let mut io = SymfonyStyle::new(input, output)?;

        if !self.create_tailwind_config(&mut io)? {
            return Ok(FAILURE);
        }

        self.add_tailwind_directives(&mut io)?;

        io.success(&["Tailwind CSS is ready to use!"])?;

        Ok(SUCCESS)
    }
}
