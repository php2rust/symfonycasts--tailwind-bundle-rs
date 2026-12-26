//! Port of tests/Command/TailwindUpdateCommandTest.php.
//!
//! Upstream: symfonycasts/tailwind-bundle tests/Command/TailwindUpdateCommandTest.php

use std::fs;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_console::command::command::SUCCESS;
use php2rs_rustfony_console::tester::command_tester::ExecuteOptions;
use rstest::rstest;
use tempfile::TempDir;

use super::{assert_runtime_exception, binary_version, command_tester, path, temp_dir};
use crate::support::fixtures;

/// `[self::FIXTURES_DIR.'/assets/styles/app.css']`.
fn input_css() -> PhpArray {
    php_array![format!("{}/assets/styles/app.css", fixtures())]
}

#[rstest]
fn testUpdate(temp_dir: TempDir) {
    let temp_dir = path(&temp_dir);
    let config_file = format!("{temp_dir}/config/packages/symfonycasts_tailwind.yaml");
    fs::create_dir_all(format!("{temp_dir}/config/packages")).unwrap();
    fs::write(
        &config_file,
        "symfonycasts_tailwind:\n    binary_version: v3.4.17\n",
    )
    .unwrap();

    let mut tester = command_tester(
        "tailwind:update",
        &temp_dir,
        php_array!["binary_version" => "v3.4.17", "input_css" => input_css()],
        Some(&["v4.1.0", "v3.4.20", "v3.4.17"]),
    );

    assert_eq!("v3.4.17", binary_version(&config_file));

    let status = tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    let display = tester.get_display(false).unwrap();
    assert_eq!(SUCCESS, status, "{display}");
    assert!(
        display.contains("updated from v3.4.17 to v3.4.20"),
        "{display}"
    );
    assert_eq!("v3.4.20", binary_version(&config_file));
}

#[rstest]
#[case::testCannotUpdateWhenManagingOwnBinary(
    php_array!["binary" => "node_modules/.bin/tailwindcss", "input_css" => input_css()],
    None,
    "you are managing your own Tailwind CSS binary"
)]
// no binary_version configured, so the current version is unknown
#[case::testCannotUpdateWithoutCurrentVersion(
    php_array!["input_css" => input_css()],
    None,
    "Cannot determine the current version"
)]
// a newer release is available, but there is no config file to update
#[case::testCannotUpdateWithoutABundleConfigFile(
    php_array!["binary_version" => "v3.4.17", "input_css" => input_css()],
    Some(&["v3.4.20", "v3.4.17"][..]),
    "non-standard Symfony setup"
)]
fn cannot_update(
    temp_dir: TempDir,
    #[case] tailwind_config: PhpArray,
    #[case] version_finder_releases: Option<&[&str]>,
    #[case] message: &str,
) {
    let mut tester = command_tester(
        "tailwind:update",
        &path(&temp_dir),
        tailwind_config,
        version_finder_releases,
    );

    let error = tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap_err();
    assert_runtime_exception(&error, message);
}
