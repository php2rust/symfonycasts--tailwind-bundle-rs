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

use php2rs_compatibility_tools::hash;
use php2rs_compatibility_tools::hash::Output;
use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_process::Process;
use php2rs_symfonycasts_tailwind_bundle::tailwind_binary::SharedHttpClient;
use php2rs_symfonycasts_tailwind_bundle::{Class, TailwindBinary};
use rstest::rstest;
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};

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

/// `new MockHttpClient($responses)`.
fn client(responses: [Arc<MockResponse>; 2]) -> SharedHttpClient {
    Arc::new(MockHttpClient::with_factory(ResponseFactory::sequence(
        responses.map(Into::into),
    )))
}

/// The `sha256sums.txt` of a release with one binary.
fn checksums(binary_contents: &str, binary_name: &str) -> Arc<MockResponse> {
    let hash = hash::hash(b"sha256", binary_contents.as_bytes(), Output::Hex).unwrap();
    MockResponse::new(
        format!("{}  {binary_name}\n", hash.to_string_lossy()),
        PhpArray::new(),
    )
}

/// The 404 response of a release without `sha256sums.txt`.
fn no_checksums() -> Arc<MockResponse> {
    MockResponse::new("", php_array!["http_code" => 404])
}

/// `$binary->createProcess(['-i', 'fake.css'])` of a `linux-x64` binary
/// that `client` downloads.
fn create_process(
    binary_download_dir: &str,
    version: &str,
    client: SharedHttpClient,
) -> php2rs_symfonycasts_tailwind_bundle::Result<Process> {
    TailwindBinary::new(
        binary_download_dir,
        &tests_dir(),
        None,
        Some(version),
        Some(client),
        "linux-x64",
    )
    .unwrap()
    .create_process(&["-i".to_owned(), "fake.css".to_owned()], None)
}

/// A binary without a path or a version.
fn unconfigured_binary() -> TailwindBinary {
    TailwindBinary::new(
        &format!("{}/download", fixtures()),
        &tests_dir(),
        None,
        None,
        Some(Arc::new(MockHttpClient::with_factory(
            ResponseFactory::None,
        ))),
        "auto",
    )
    .unwrap()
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
    #[case] version: &str,
    #[case] platform: &str,
    #[case] expected_binary_name: &str,
) {
    let _serial = serial();
    let binary_download_dir = download_dir();

    let binary_contents = "fake binary contents";
    let client = client([
        checksums(binary_contents, expected_binary_name),
        MockResponse::new(binary_contents, PhpArray::new()),
    ]);

    let binary = TailwindBinary::new(
        &binary_download_dir,
        &tests_dir(),
        None,
        Some(version),
        Some(client),
        platform,
    )
    .unwrap();
    let process = binary
        .create_process(&["-i".to_owned(), "fake.css".to_owned()], None)
        .unwrap();
    let binary_file = format!("{binary_download_dir}/{version}/{expected_binary_name}");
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

#[test]
fn testCanBeConstructedWithoutBinaryOrVersion() {
    // the bundle must be usable before "tailwind:init" is run, so
    // construction must not require a binary or version
    let _binary = unconfigured_binary();
}

#[rstest]
#[case::createProcess(|binary: &TailwindBinary| binary.create_process(&[], None).map(drop))]
#[case::getVersion(|binary: &TailwindBinary| binary.get_version().map(drop))]
#[case::getRawVersion(|binary: &TailwindBinary| binary.get_raw_version().map(drop))]
#[case::isV4(|binary: &TailwindBinary| binary.is_v4().map(drop))]
fn testThrowsWhenUsedWithoutBinaryOrVersion(
    #[case] call: fn(&TailwindBinary) -> php2rs_symfonycasts_tailwind_bundle::Result<()>,
) {
    let error = call(&unconfigured_binary()).unwrap_err();

    assert_eq!(Class::Logic, error.class);
    assert!(
        error
            .message
            .contains("You must specify a \"binary\" or \"binary_version\"")
    );
}

#[test]
fn testZeroByteFileIsReplacedOnRedownload() {
    let _serial = serial();
    let binary_download_dir = download_dir();
    fs::create_dir_all(format!("{binary_download_dir}/v4.1.16")).unwrap();

    // place a 0-byte file to simulate a corrupted/interrupted download
    let binary_name = "tailwindcss-linux-x64";
    let corrupt_file = format!("{binary_download_dir}/v4.1.16/{binary_name}");
    fs::write(&corrupt_file, "").unwrap();

    let binary_contents = "fake binary contents";
    let client = client([
        checksums(binary_contents, binary_name),
        MockResponse::new(binary_contents, PhpArray::new()),
    ]);

    create_process(&binary_download_dir, "v4.1.16", client).unwrap();

    assert!(fs::metadata(&corrupt_file).unwrap().len() > 0);
}

#[test]
fn testMissingChecksumsSkipsIntegrityCheck() {
    let _serial = serial();
    let binary_download_dir = download_dir();

    // older releases have no "sha256sums.txt": the fetch 404s and the
    // integrity check is skipped, so the download still succeeds
    let client = client([
        no_checksums(),
        MockResponse::new("fake binary contents", PhpArray::new()),
    ]);

    create_process(&binary_download_dir, "v3.0.0", client).unwrap();

    let binary_file = format!("{binary_download_dir}/v3.0.0/tailwindcss-linux-x64");
    assert!(fs::metadata(&binary_file).unwrap().len() > 0);
}

#[test]
fn testEmptyDownloadThrowsDescriptiveException() {
    let _serial = serial();
    let binary_download_dir = download_dir();

    // no checksums (404) + an empty binary body, as antivirus quarantine leaves it
    let client = client([no_checksums(), MockResponse::new("", PhpArray::new())]);

    let error = create_process(&binary_download_dir, "v4.1.16", client).unwrap_err();
    assert_eq!(Class::Runtime, error.class);
    assert!(error.message.contains("antivirus"), "{error}");

    // the empty file must have been removed
    let binary_file = format!("{binary_download_dir}/v4.1.16/tailwindcss-linux-x64");
    assert!(!Path::new(&binary_file).exists());
}

#[test]
fn testIntegrityFailureDeletesFileAndThrows() {
    let _serial = serial();
    let binary_download_dir = download_dir();
    let binary_name = "tailwindcss-linux-x64";

    // advertise the hash of one payload but serve a different one so the hashes won't match
    let client = client([
        checksums("the real binary", binary_name),
        MockResponse::new(
            "this content does not match the advertised hash",
            PhpArray::new(),
        ),
    ]);

    let error = create_process(&binary_download_dir, "v4.1.16", client).unwrap_err();
    assert_eq!(Class::Runtime, error.class);
    assert!(error.message.contains("integrity check"), "{error}");

    // the corrupt file must have been removed
    let binary_file = format!("{binary_download_dir}/v4.1.16/{binary_name}");
    assert!(!Path::new(&binary_file).exists());
}
