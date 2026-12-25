//! The tests, built as one binary: each upstream test file is a module;
//! the shared helpers are here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code; a panic is a test failure"
)]

mod asset_mapper;
mod command;
mod functional_test;
mod support;
mod tailwind_binary_test;
mod tailwind_builder_test;
mod tailwind_test_kernel;
mod tailwind_version_finder_test;
