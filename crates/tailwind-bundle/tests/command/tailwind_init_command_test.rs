//! Port of tests/Command/TailwindInitCommandTest.php.
//!
//! Upstream: symfonycasts/tailwind-bundle tests/Command/TailwindInitCommandTest.php

use std::fs;
use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_console::command::command::SUCCESS;
use php2rs_rustfony_console::tester::command_tester::ExecuteOptions;
use rstest::rstest;
use tempfile::TempDir;

use super::{assert_runtime_exception, binary_version, command_tester, path, temp_dir};
use crate::support::fixtures;

/// `['interactive' => $interactive]`.
fn interactive(interactive: bool) -> ExecuteOptions {
    ExecuteOptions {
        interactive: Some(interactive),
        ..ExecuteOptions::default()
    }
}

#[rstest]
fn testInit(temp_dir: TempDir) {
    let temp_dir = path(&temp_dir);
    let css_file = format!("{temp_dir}/assets/styles/app.css");
    fs::create_dir_all(format!("{temp_dir}/assets/styles")).unwrap();
    fs::write(&css_file, "/* existing styles */").unwrap();
    // config/packages always exists in a real Symfony app
    fs::create_dir_all(format!("{temp_dir}/config/packages")).unwrap();

    let mut tester = command_tester(
        "tailwind:init",
        &temp_dir,
        php_array![
            "input_css" => php_array![css_file.as_str()],
            "binary_version" => "v3.4.17",
        ],
        Some(&["v4.1.0", "v3.4.20", "v3.4.17"]),
    );

    let config_file = format!("{temp_dir}/config/packages/symfonycasts_tailwind.yaml");
    assert!(!Path::new(&config_file).exists());
    assert!(
        !fs::read_to_string(&css_file)
            .unwrap()
            .contains("@import \"tailwindcss\";")
    );

    // 1) not managing own binary, 2) major version 4 (v4 needs no binary to init)
    tester.set_inputs(["no", "4"]);
    let status = tester.execute(PhpArray::new(), interactive(true)).unwrap();

    assert_eq!(SUCCESS, status, "{}", tester.get_display(false).unwrap());

    assert_eq!("v4.1.0", binary_version(&config_file));

    let css = fs::read_to_string(&css_file).unwrap();
    assert!(css.contains("@import \"tailwindcss\";"), "{css}");
    assert!(css.contains("/* existing styles */"), "{css}");
}

#[rstest]
fn testMustBeRunInteractively(temp_dir: TempDir) {
    let mut tester = command_tester(
        "tailwind:init",
        &path(&temp_dir),
        php_array![
            "input_css" => php_array![format!("{}/assets/styles/app.css", fixtures())],
            "binary_version" => "v3.4.17",
        ],
        None,
    );

    let error = tester
        .execute(PhpArray::new(), interactive(false))
        .unwrap_err();
    assert_runtime_exception(&error, "tailwind:init command must be run interactively");
}
