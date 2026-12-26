//! Port of tests/TailwindVersionFinderTest.php.
//!
//! `testGetLatestVersion` reads the real releases from the GitHub API, as
//! upstream's does; it is skipped when the API refuses the request because
//! of its rate limit (60 anonymous requests per hour). The environment that the tests change is the current
//! thread's (see [`php2rs_rustfony_console::env`]), and each test has its thread,
//! so nothing is restored.
//!
//! Upstream: symfonycasts/tailwind-bundle tests/TailwindVersionFinderTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the client's callback gives the header to the test"
)]

use std::fs;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_console::env;
use php2rs_symfonycasts_tailwind_bundle::{Class, TailwindVersionFinder};
use rstest::{fixture, rstest};
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};

use crate::tailwind_test_kernel::releases_json;

const TOKEN_ENV_VARS: [&str; 5] = [
    "GITHUB_TOKEN",
    "GH_TOKEN",
    "COMPOSER_AUTH",
    "COMPOSER_HOME",
    "HOME",
];

#[rstest]
#[case::major_only("2", 2)]
#[case::v_prefixed_major("v3", 3)]
#[case::full_version("v4.2.0", 4)]
#[case::partial_version("3.3", 3)]
fn testGetLatestVersion(#[case] version: &str, #[case] expected_major: i64) {
    let latest_version = match TailwindVersionFinder::new()
        .unwrap()
        .latest_version_for(version)
    {
        Err(e) if e.class == Class::HttpClient && e.message.contains("rate limit exceeded") => {
            eprintln!("skipped: {e}");
            return;
        }
        latest_version => latest_version.unwrap(),
    };

    assert!(
        latest_version.starts_with(&format!("v{expected_major}.")),
        "{latest_version}"
    );
}

#[test]
fn testThrowsOnUnparsableVersion() {
    let error = TailwindVersionFinder::new()
        .unwrap()
        .latest_version_for("nope")
        .unwrap_err();

    assert_eq!(Class::InvalidArgument, error.class);
    assert!(
        error
            .message
            .contains("Cannot parse major version from \"nope\".")
    );
}

#[rstest]
fn testNoAuthorizationHeaderWithoutToken(#[from(clear_token_env)] _env: ()) {
    assert_eq!(None, capture_authorization_header());
}

#[rstest]
fn testUsesGitHubTokenEnvVar(#[from(clear_token_env)] _env: ()) {
    env::set_server("GITHUB_TOKEN", Some("secret-token"));

    assert_eq!(
        Some("Bearer secret-token"),
        capture_authorization_header().as_deref()
    );
}

#[rstest]
fn testUsesGhTokenEnvVar(#[from(clear_token_env)] _env: ()) {
    env::set_server("GH_TOKEN", Some("gh-secret"));

    assert_eq!(
        Some("Bearer gh-secret"),
        capture_authorization_header().as_deref()
    );
}

#[rstest]
fn testUsesComposerAuthEnvVar(#[from(clear_token_env)] _env: ()) {
    env::set_server(
        "COMPOSER_AUTH",
        Some(r#"{"github-oauth":{"github.com":"composer-env-token"}}"#),
    );

    assert_eq!(
        Some("Bearer composer-env-token"),
        capture_authorization_header().as_deref()
    );
}

#[rstest]
fn testUsesComposerAuthJsonFile(#[from(clear_token_env)] _env: ()) {
    let composer_home = tempfile::tempdir().unwrap();
    fs::write(
        composer_home.path().join("auth.json"),
        r#"{"github-oauth":{"github.com":"composer-file-token"}}"#,
    )
    .unwrap();
    env::set_server("COMPOSER_HOME", composer_home.path().to_str());

    assert_eq!(
        Some("Bearer composer-file-token"),
        capture_authorization_header().as_deref()
    );
}

/// `clearTokenEnv()`: removes every token source from the environment so a
/// test starts from a known, token-less state.
#[fixture]
fn clear_token_env() {
    for name in TOKEN_ENV_VARS {
        env::set_server(name, None);
        env::set_env(name, None);
        env::putenv(name, None);
    }
}

/// `captureAuthorizationHeader()`: the `Authorization` header that
/// `latestVersionFor()` sends to a mocked GitHub API, if any.
fn capture_authorization_header() -> Option<String> {
    let sent_authorization = Arc::new(Mutex::new(None));

    let sent = Arc::clone(&sent_authorization);
    let client =
        MockHttpClient::with_factory(ResponseFactory::callback(move |_method, _url, options| {
            if let Some(Value::Array(headers)) = options.get(&Key::from("headers")) {
                for header in headers.values().filter_map(Value::to_php_string) {
                    if let Some(value) = header.to_string_lossy().strip_prefix("Authorization: ") {
                        *sent.lock().unwrap() = Some(value.to_owned());
                    }
                }
            }

            Ok(MockResponse::new(releases_json(&["v4.0.0"]), PhpArray::new()).into())
        }));

    TailwindVersionFinder::with_client(client)
        .unwrap()
        .latest_version_for("4")
        .unwrap();

    sent_authorization.lock().unwrap().clone()
}
