//! Port of tests/TailwindBinaryTest.php.
//!
//! The binary download goes to the real Tailwind CSS releases in
//! `testGetVersionFromBinary`, as upstream's does.
//!
//! Upstream: symfonycasts/tailwind-bundle tests/TailwindBinaryTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the binary takes its HTTP client as Arc, as a shared service"
)]

use std::fs;
use std::path::Path;
use std::sync::Arc;

use php_value::PhpArray;
use rstest::rstest;
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};
use symfony_process::Process;
use tailwind_bundle::TailwindBinary;

use crate::support::{fixtures, serial, tests_dir};

/// A fresh `fixtures/download` directory.
fn download_dir() -> String {
    let binary_download_dir = format!("{}/download", fixtures());
    if Path::new(&binary_download_dir).exists() {
        fs::remove_dir_all(&binary_download_dir).unwrap();
    }
    fs::create_dir_all(&binary_download_dir).unwrap();
    binary_download_dir
}

#[rstest]
#[case::linux_arm64_3("3.4.17", "linux-arm64", "tailwindcss-linux-arm64")]
#[case::linux_armv7_3("3.4.17", "linux-armv7", "tailwindcss-linux-armv7")]
#[case::linux_x64_3("3.4.17", "linux-x64", "tailwindcss-linux-x64")]
#[case::macos_arm64_3("3.4.17", "macos-arm64", "tailwindcss-macos-arm64")]
#[case::macos_x64_3("3.4.17", "macos-x64", "tailwindcss-macos-x64")]
#[case::windows_x64_3("3.4.17", "windows-x64", "tailwindcss-windows-x64.exe")]
#[case::linux_arm64_4("4.0.0", "linux-arm64", "tailwindcss-linux-arm64")]
#[case::linux_arm64_musl_4("4.0.0", "linux-arm64-musl", "tailwindcss-linux-arm64-musl")]
#[case::linux_x64_4("4.0.0", "linux-x64", "tailwindcss-linux-x64")]
#[case::linux_x64_musl_4("4.0.0", "linux-x64-musl", "tailwindcss-linux-x64-musl")]
#[case::macos_arm64_4("4.0.0", "macos-arm64", "tailwindcss-macos-arm64")]
#[case::macos_x64_4("4.0.0", "macos-x64", "tailwindcss-macos-x64")]
#[case::windows_x64_4("4.0.0", "windows-x64", "tailwindcss-windows-x64.exe")]
fn testBinaryIsDownloadedAndProcessCreated(
    #[case] _version: &str,
    #[case] platform: &str,
    #[case] expected_binary_name: &str,
) {
    let _serial = serial();
    let binary_download_dir = download_dir();

    let client = Arc::new(MockHttpClient::with_factory(ResponseFactory::response(
        MockResponse::new("fake binary contents", PhpArray::new()),
    )));

    let binary = TailwindBinary::new(
        &binary_download_dir,
        &tests_dir(),
        None,
        Some("fake-version"),
        Some(client),
        platform,
    )
    .unwrap();
    let process = binary
        .create_process(&["-i".to_owned(), "fake.css".to_owned()], None)
        .unwrap();
    let binary_file = format!("{binary_download_dir}/fake-version/{expected_binary_name}");
    assert!(Path::new(&binary_file).is_file());

    assert_eq!(
        Process::with(
            [binary_file.as_str(), "-i", "fake.css"],
            Some(&tests_dir()),
            None,
            None,
            Some(60.0)
        )
        .unwrap()
        .get_command_line(),
        process.get_command_line()
    );
}

#[rstest]
#[case::v3("v3.4.17")]
#[case::v4("v4.0.7")]
fn testGetVersionFromBinary(#[case] version: &str) {
    let _serial = serial();
    let binary_download_dir = download_dir();
    let binary_file = format!(
        "{binary_download_dir}/{version}/{}",
        TailwindBinary::get_binary_name(version.trim_start_matches('v'), "auto").unwrap()
    );

    let binary1 = TailwindBinary::new(
        &binary_download_dir,
        &tests_dir(),
        None,
        Some(version),
        None,
        "auto",
    )
    .unwrap();

    binary1.create_process(&[], None).unwrap();
    assert!(Path::new(&binary_file).is_file());
    assert_eq!(version, binary1.get_version().unwrap());

    // add both the binary path and invalid version to ensure version isn't used
    let binary2 = TailwindBinary::new(
        &binary_download_dir,
        &tests_dir(),
        Some(&binary_file),
        Some("v2.2.2"),
        None,
        "auto",
    )
    .unwrap();

    assert_eq!(version, binary2.get_version().unwrap());
}

#[test]
fn testCustomBinaryUsed() {
    let client = Arc::new(MockHttpClient::with_factory(ResponseFactory::None));

    let binary = TailwindBinary::new(
        "",
        &tests_dir(),
        Some("custom-binary"),
        None,
        Some(client),
        "auto",
    )
    .unwrap();
    let process = binary
        .create_process(&["-i".to_owned(), "fake.css".to_owned()], None)
        .unwrap();
    // on windows, arguments are not wrapped in quotes
    let expected = if cfg!(windows) {
        "custom-binary -i fake.css"
    } else {
        "'custom-binary' '-i' 'fake.css'"
    };
    assert_eq!(expected, process.get_command_line());
}
