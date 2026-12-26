//! Port of tests/Command/BaseCommandTestCase.php: what the command tests
//! share.
//!
//! Upstream: symfonycasts/tailwind-bundle tests/Command/BaseCommandTestCase.php

mod tailwind_build_command_test;
mod tailwind_init_command_test;
mod tailwind_update_command_test;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::{Application, SharedCommand};
use php2rs_rustfony_console::tester::command_tester::CommandTester;
use rstest::fixture;
use symfony_yaml::Flags;
use tempfile::TempDir;

use crate::tailwind_test_kernel::TailwindTestKernel;

/// `$this->tempDir`: made by `setUp()`, removed by `tearDown()`.
#[fixture]
fn temp_dir() -> TempDir {
    tempfile::tempdir().unwrap()
}

/// The directory's path, with `/`.
fn path(temp_dir: &TempDir) -> String {
    temp_dir.path().to_str().unwrap().replace('\\', "/")
}

/// `self::bootKernel([...])`, then `$this->commandTester($name)`.
fn command_tester(
    name: &str,
    project_dir: &str,
    tailwind_config: PhpArray,
    version_finder_releases: Option<&[&str]>,
) -> CommandTester {
    let service = TailwindTestKernel {
        environment: "test",
        project_dir,
        tailwind_config: Some(tailwind_config),
        version_finder_releases,
    }
    .get(&name.replace("tailwind:", ".tailwind.command."));

    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application
        .add_command(SharedCommand::from_value(&service).unwrap())
        .unwrap();
    CommandTester::new(application.find(name).unwrap())
}

/// `expectException(\RuntimeException::class)` and
/// `expectExceptionMessage($message)`.
fn assert_runtime_exception(error: &ConsoleError, message: &str) {
    let ConsoleError::Other {
        class,
        message: actual,
    } = error
    else {
        panic!("{error:?}");
    };
    assert_eq!("RuntimeException", class);
    assert!(actual.contains(message), "{actual}");
}

/// `Yaml::parseFile($configFile)['symfonycasts_tailwind']['binary_version']`.
fn binary_version(config_file: &str) -> String {
    let config = symfony_yaml::parse_file(config_file, Flags::NONE).unwrap();
    let options = config
        .as_array()
        .unwrap()
        .get(&Key::from("symfonycasts_tailwind"));
    let options = options.unwrap().as_array().unwrap();
    match options.get(&Key::from("binary_version")) {
        Some(Value::String(version)) => version.to_string_lossy().into_owned(),
        other => panic!("{other:?}"),
    }
}
