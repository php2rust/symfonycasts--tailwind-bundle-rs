//! The PHP functions the bundle calls, for its own use.
//!
//! They are the truthiness of a string, `preg_match('#(v\d+\.\d+\.\d+)#')`, `version_compare()`, file
//! checks, `realpath()`, `pathinfo(PATHINFO_FILENAME)`, `chmod()`, and what
//! `PHP_OS`, `php_uname('m')` and a musl build of PHP tell about the
//! platform.
//!
//! Upstream: none

use std::env::consts;
use std::path::Path;
use std::{fs, io};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::path::basename_str;
use php2rs_rustfony_console::php::version_compare as console_version_compare;
use php2rs_rustfony_finder::fs as finder_fs;

use crate::exception::{Class, Error, Result};

/// A `?string` in a boolean context: `null`, `''` and `'0'` are false.
#[must_use]
pub fn truthy(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.is_empty() && value != "0")
}

/// `preg_match('#(v\d+\.\d+\.\d+)#', $subject, $matches)`: `$matches[1]`.
#[must_use]
pub fn find_version(subject: &str) -> Option<String> {
    let bytes = subject.as_bytes();
    (0..bytes.len())
        .filter(|&start| bytes[start] == b'v')
        .find_map(|start| {
            let mut end = start + 1;
            for part in 0..3 {
                if part > 0 {
                    if bytes.get(end) != Some(&b'.') {
                        return None;
                    }
                    end += 1;
                }
                let digits = bytes[end..]
                    .iter()
                    .take_while(|b| b.is_ascii_digit())
                    .count();
                if digits == 0 {
                    return None;
                }
                end += digits;
            }
            Some(subject[start..end].to_owned())
        })
}

/// `version_compare($version1, $version2)`: -1, 0 or 1.
#[must_use]
pub fn version_compare(version1: &str, version2: &str) -> i32 {
    console_version_compare(version1.as_bytes(), version2.as_bytes())
}

/// `is_file($path)`.
#[must_use]
pub fn is_file(path: &str) -> bool {
    !path.is_empty() && Path::new(path).is_file()
}

/// `is_dir($path)`.
#[must_use]
pub fn is_dir(path: &str) -> bool {
    !path.is_empty() && Path::new(path).is_dir()
}

/// `file_exists($path)`.
#[must_use]
pub fn file_exists(path: &str) -> bool {
    !path.is_empty() && Path::new(path).exists()
}

/// `realpath($path)`; `None` where PHP returns `false`.
#[must_use]
pub fn realpath(path: &str) -> Option<String> {
    finder_fs::realpath(path.as_bytes()).map(|real| String::from_utf8_lossy(&real).into_owned())
}

/// `pathinfo($path, PATHINFO_FILENAME)`: the base name without its last
/// extension.
#[must_use]
pub fn pathinfo_filename(path: &str) -> String {
    let basename = basename_str(path);
    basename
        .rfind('.')
        .map_or(basename, |dot| &basename[..dot])
        .to_owned()
}

/// The text PHP's warnings give for an I/O error (`strerror()`).
#[must_use]
pub fn io_message(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "No such file or directory".to_owned(),
        io::ErrorKind::PermissionDenied => "Permission denied".to_owned(),
        io::ErrorKind::AlreadyExists => "File exists".to_owned(),
        _ => {
            let text = error.to_string();
            text.find(" (os error ")
                .map_or_else(|| text.clone(), |i| text[..i].to_owned())
        }
    }
}

/// `file_put_contents($path, $contents)`.
///
/// # Errors
///
/// PHP's warning, when the file cannot be written.
pub fn file_put_contents(path: &str, contents: &[u8]) -> Result<()> {
    fs::write(path, contents).map_err(|e| {
        Error::new(
            Class::Warning,
            format!(
                "file_put_contents({path}): Failed to open stream: {}",
                io_message(&e)
            ),
        )
    })
}

/// `chmod($path, 0777)`, ignoring a failure as PHP does (with a warning);
/// nothing on Windows, where PHP only changes the read-only flag.
#[cfg_attr(
    not(unix),
    expect(clippy::missing_const_for_fn, reason = "it changes the file on Unix")
)]
pub fn chmod_executable(path: &str) {
    #[cfg(unix)]
    {
        use std::fs::{Permissions, set_permissions};
        use std::os::unix::fs::PermissionsExt as _;
        let _ = set_permissions(path, Permissions::from_mode(0o777));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// `PHP_OS`: the system PHP was built for.
#[must_use]
pub const fn php_os() -> &'static str {
    match consts::OS.as_bytes() {
        b"linux" => "Linux",
        b"macos" => "Darwin",
        b"windows" => "WINNT",
        b"freebsd" => "FreeBSD",
        b"openbsd" => "OpenBSD",
        b"netbsd" => "NetBSD",
        _ => consts::OS,
    }
}

/// `php_uname('m')`: the machine type as `uname -m` names it (`AMD64` on
/// Windows, `arm64` on macOS), from the architecture this build targets.
#[must_use]
pub const fn uname_machine() -> &'static str {
    match (consts::ARCH.as_bytes(), consts::OS.as_bytes()) {
        (b"x86_64", b"windows") => "AMD64",
        (b"aarch64", b"windows") => "ARM64",
        (b"aarch64", b"macos") => "arm64",
        (b"arm", _) => "armv7l",
        (b"x86", _) => "i686",
        _ => consts::ARCH,
    }
}

/// Whether PHP was built against musl (`--build=...-linux-musl` in
/// `phpinfo()`): here, whether this program is.
#[must_use]
pub const fn is_musl() -> bool {
    cfg!(target_env = "musl")
}

/// `(string) $value`, lossily as UTF-8; `''` for a value that has no
/// string form.
#[must_use]
pub fn string_of(value: &Value) -> String {
    value.to_php_string().map_or_else(String::new, |s| {
        String::from_utf8_lossy(s.as_bytes()).into_owned()
    })
}
