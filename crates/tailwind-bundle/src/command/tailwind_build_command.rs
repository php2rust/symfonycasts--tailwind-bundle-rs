//! Port of `Symfonycasts\TailwindBundle\Command\TailwindBuildCommand`:
//! `tailwind:build`, which builds the Tailwind CSS assets.
//!
//! Upstream: symfonycasts/tailwind-bundle src/Command/TailwindBuildCommand.php

#![expect(
    clippy::disallowed_types,
    reason = "the builder is a shared service (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_console::Result;
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::OPTIONAL;
use php2rs_rustfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use php2rs_rustfony_console::output::output::OutputInterface;
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;

use super::{console_error, wait_writing};
use crate::php;
use crate::tailwind_builder::{BuildOptions, TailwindBuilder};

/// `TailwindBuildCommand::class`.
pub const CLASS: &str = "Symfonycasts\\TailwindBundle\\Command\\TailwindBuildCommand";

/// `final class TailwindBuildCommand extends Command` (`@internal`).
#[derive(Debug)]
pub struct TailwindBuildCommand {
    tailwind_builder: Arc<TailwindBuilder>,
}

impl TailwindBuildCommand {
    /// `new TailwindBuildCommand($tailwindBuilder)`.
    ///
    /// # Errors
    ///
    /// The errors of `Command::__construct()`.
    pub fn command(tailwind_builder: Arc<TailwindBuilder>) -> Result<Command> {
        Command::with_handler(Self { tailwind_builder }, None)
    }
}

/// A string option or argument, `null` when it is not given.
fn optional_string(value: &Value) -> Option<String> {
    (!value.is_null()).then(|| php::string_of(value))
}

impl CommandHandler for TailwindBuildCommand {
    fn class(&self) -> &str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "tailwind:build",
            Some("Builds the Tailwind CSS assets."),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "input_css",
                Some(OPTIONAL),
                "The input CSS file to compile",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "watch",
                Shortcut::One("w"),
                None,
                "Watch for changes and rebuild automatically",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "poll",
                Shortcut::None,
                None,
                "Use polling instead of filesystem events when watching",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "minify",
                Shortcut::One("m"),
                Some(VALUE_NONE),
                "Minify the output CSS",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "postcss",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Load custom PostCSS configuration",
                Value::Null,
                SuggestedValues::None,
            )?;
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let options = BuildOptions {
            watch: input.get_option("watch")?.is_truthy(),
            poll: input.get_option("poll")?.is_truthy(),
            minify: input.get_option("minify")?.is_truthy(),
            input_file: optional_string(&input.get_argument("input_css")?),
            post_css_config_file: optional_string(&input.get_option("postcss")?),
        };
        let mut io = SymfonyStyle::new(input, output)?;
        let process = self
            .tailwind_builder
            .run_build(options, Some(&mut io))
            .map_err(|e| console_error(&e))?;
        wait_writing(&process, &mut io)?;

        if !process.is_successful() {
            io.error(&["Tailwind CSS build failed: see output above."])?;

            return Ok(FAILURE);
        }

        Ok(SUCCESS)
    }
}
