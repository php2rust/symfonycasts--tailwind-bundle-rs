//! Port of `Symfonycasts\TailwindBundle\TailwindVersionFinder`: finds the
//! latest Tailwind CSS version by major version.
//!
//! `$_SERVER`, `$_ENV` and `getenv()` are read through
//! [`php2rs_rustfony_console::env`].
//!
//! Upstream: symfonycasts/tailwind-bundle src/TailwindVersionFinder.php

#![expect(
    clippy::disallowed_types,
    reason = "the HTTP client is shared (Arc), as a service is"
)]

use std::sync::Arc;
use std::{fmt, fs};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json, php_array};
use php2rs_rustfony_console::env;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_http_client::{HttpClient, ScopingHttpClient};

use crate::exception::{Error, Result};
use crate::php;
use crate::tailwind_binary::SharedHttpClient;

/// `TailwindVersionFinder::class`.
pub const CLASS: &str = "Symfonycasts\\TailwindBundle\\TailwindVersionFinder";

/// The releases, newest first, by page.
const RELEASES_URL: &[u8] = b"https://api.github.com/repos/tailwindlabs/tailwindcss/releases";

/// `final class TailwindVersionFinder` (`@internal`).
pub struct TailwindVersionFinder {
    http_client: SharedHttpClient,
}

impl fmt::Debug for TailwindVersionFinder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TailwindVersionFinder")
            .finish_non_exhaustive()
    }
}

impl TailwindVersionFinder {
    /// `new TailwindVersionFinder()`: with `HttpClient::create()`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new() -> Result<Self> {
        Self::with_client(HttpClient::create(PhpArray::new(), 6, 50)?)
    }

    /// `new TailwindVersionFinder($httpClient)`.
    ///
    /// # Errors
    ///
    /// What `ScopingHttpClient::forBaseUri()` throws.
    pub fn with_client<C: HttpClientInterface + 'static>(http_client: C) -> Result<Self> {
        // authenticate calls when a GitHub token is available to avoid the low
        // rate limit applied to anonymous requests (60 requests per hour,
        // shared by IP address)
        let http_client: SharedHttpClient = match github_token() {
            Some(token) => Arc::new(ScopingHttpClient::for_base_uri(
                http_client,
                "https://api.github.com/",
                php_array!["auth_bearer" => token],
                None,
            )?),
            None => Arc::new(http_client),
        };

        Ok(Self { http_client })
    }

    /// `latestVersionFor($version)`: the latest release sharing the major
    /// version of the given version string (e.g. "4", "v4.2.0", "3.3" all
    /// resolve their major).
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a version without a major version,
    /// a `RuntimeException` when no release has it, and what the HTTP
    /// client throws.
    pub fn latest_version_for(&self, version: &str) -> Result<String> {
        let major_version = major_version(version).ok_or_else(|| {
            Error::invalid_argument(format!("Cannot parse major version from \"{version}\"."))
        })?;
        let prefix = format!("v{major_version}.");

        // tags(): one page after the other, until an empty one
        for page in 1_i64.. {
            let releases = self
                .http_client
                .request(
                    "GET",
                    RELEASES_URL,
                    php_array!["query" => php_array!["page" => page]],
                )?
                .to_array(true)?;
            if releases.is_empty() {
                break;
            }

            let tag = releases
                .values()
                .map(|release| php::string_of(&get(release, "tag_name")))
                .find(|tag| tag.starts_with(&prefix));
            if let Some(tag) = tag {
                return Ok(tag);
            }
        }

        Err(Error::runtime(format!(
            "Could not find a Tailwind CSS {major_version}.x release."
        )))
    }
}

/// `(int) $matches[1]` of `preg_match('/^v?(\d+)/', $version, $matches)`.
fn major_version(version: &str) -> Option<i64> {
    let version = version.strip_prefix('v').unwrap_or(version);
    let end = version
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(version.len());
    // digits only: a number that does not parse is too large
    (end > 0).then(|| version[..end].parse().unwrap_or(i64::MAX))
}

/// `$array[$key] ?? null`.
fn get(array: &Value, key: &str) -> Value {
    array
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .cloned()
        .unwrap_or_default()
}

/// `githubToken()`: a GitHub token, first from the usual environment
/// variables, then from Composer's authentication config (the
/// "github-oauth" token developers commonly already have set up).
fn github_token() -> Option<String> {
    read_env("GITHUB_TOKEN")
        .or_else(|| read_env("GH_TOKEN"))
        .or_else(composer_github_token)
}

/// `composerGithubToken()`.
fn composer_github_token() -> Option<String> {
    let files = composer_auth_files()
        .into_iter()
        .filter(|file| php::is_file(file))
        .filter_map(|file| fs::read(file).ok());

    read_env("COMPOSER_AUTH")
        .map(String::into_bytes)
        .into_iter()
        .chain(files)
        .find_map(|json| {
            let data = json::decode_assoc(&json, 512, false).ok()?;
            match get(&get(&data, "github-oauth"), "github.com") {
                Value::String(token) if !token.as_bytes().is_empty() => {
                    Some(token.to_string_lossy().into_owned())
                }
                _ => None,
            }
        })
}

/// `composerAuthFiles()`.
fn composer_auth_files() -> Vec<String> {
    if let Some(composer_home) = read_env("COMPOSER_HOME") {
        return vec![format!("{composer_home}/auth.json")];
    }

    read_env("HOME").map_or_else(Vec::new, |home| {
        vec![
            format!("{home}/.composer/auth.json"),
            format!("{home}/.config/composer/auth.json"),
        ]
    })
}

/// `readEnv($name)`.
fn read_env(name: &str) -> Option<String> {
    env::server(name)
        .or_else(|| env::env(name))
        .or_else(|| env::getenv(name))
        .filter(|value| !value.is_empty())
}
