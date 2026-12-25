//! Port of tests/Command/TailwindBuildCommandTest.php.
//!
//! Upstream: symfonycasts/tailwind-bundle tests/Command/TailwindBuildCommandTest.php

use std::path::Path;

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_console::command::command::SUCCESS;
use symfony_console::tester::command_tester::ExecuteOptions;
use tempfile::TempDir;

use super::{command_tester, path, temp_dir};
use crate::support::fixtures;

#[rstest]
fn testBuild(temp_dir: TempDir) {
    let temp_dir = path(&temp_dir);
    let mut tester = command_tester(
        "tailwind:build",
        &temp_dir,
        php_array![
            "input_css" => php_array![format!("{}/assets/styles/v4.css", fixtures())],
            "binary_version" => "v4.0.7",
        ],
        None,
    );

    let built_css = format!("{temp_dir}/var/tailwind/v4.built.css");
    assert!(!Path::new(&built_css).exists());

    let status = tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(SUCCESS, status, "{}", tester.get_display(false).unwrap());
    assert!(Path::new(&built_css).exists());
}
