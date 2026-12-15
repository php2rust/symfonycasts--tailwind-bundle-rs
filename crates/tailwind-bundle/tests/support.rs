//! Shared test helpers: the fixtures directory, and a lock per directory
//! that the tests create and remove (PHPUnit runs one test at a time).
//!
//! Upstream: none

use std::sync::{Mutex, MutexGuard};

/// `__DIR__.'/fixtures'`.
pub fn fixtures() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures").to_owned()
}

/// `__DIR__`: the tests directory.
pub fn tests_dir() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests").to_owned()
}

static FIXTURE_DIRS: Mutex<()> = Mutex::new(());

/// Holds the fixture directories (`fixtures/var`, `fixtures/download`)
/// for one test.
pub fn serial() -> MutexGuard<'static, ()> {
    FIXTURE_DIRS.lock().unwrap()
}
