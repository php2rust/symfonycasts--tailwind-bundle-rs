//! The `Command` namespace, and what its commands share.
//!
//! Upstream: none

pub mod tailwind_build_command;
mod tailwind_config_command;
pub mod tailwind_init_command;
pub mod tailwind_update_command;

use std::thread;
use std::time::Duration;

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;
use php2rs_rustfony_process::Process;

use crate::exception::Error;

/// The bundle's exception, as the console shows it.
pub(crate) fn console_error(e: &Error) -> ConsoleError {
    ConsoleError::Other {
        class: e.class.name().to_owned(),
        message: e.message.clone(),
    }
}

/// `$process->wait(function ($type, $buffer) use ($io) { $io->write($buffer); })`.
///
/// `Process::wait()`'s callback must be `Send`, which a style borrowing
/// the command's output is not: this reads the output and the error
/// output as they come instead, and writes them in that order.
pub(crate) fn wait_writing(
    process: &Process,
    io: &mut SymfonyStyle<'_>,
) -> Result<(), ConsoleError> {
    let process_error = |e: php2rs_rustfony_process::Error| console_error(&Error::from(e));
    loop {
        let running = process.is_running();
        for buffer in [
            process.get_incremental_output().map_err(process_error)?,
            process
                .get_incremental_error_output()
                .map_err(process_error)?,
        ] {
            if !buffer.is_empty() {
                io.write_all(&[buffer], false, 1)?;
            }
        }
        if !running {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    process.wait().map_err(process_error)?;
    for buffer in [
        process.get_incremental_output().map_err(process_error)?,
        process
            .get_incremental_error_output()
            .map_err(process_error)?,
    ] {
        if !buffer.is_empty() {
            io.write_all(&[buffer], false, 1)?;
        }
    }
    Ok(())
}
