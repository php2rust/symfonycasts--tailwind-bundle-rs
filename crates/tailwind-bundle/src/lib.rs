//! Port of symfonycasts/tailwind-bundle: Tailwind CSS builds with the
//! standalone Tailwind CLI, served through `AssetMapper`.
//!
//! Upstream: none

pub mod asset_mapper;
pub mod command;
pub mod config;
pub mod dependency_injection;
pub mod exception;
pub mod php;
pub mod symfonycasts_tailwind_bundle;
pub mod tailwind_binary;
pub mod tailwind_builder;
pub mod tailwind_version_finder;

pub use exception::{Class, Error, Result};
pub use symfonycasts_tailwind_bundle::SymfonycastsTailwindBundle;
pub use tailwind_binary::TailwindBinary;
pub use tailwind_builder::{BuildOptions, TailwindBuilder, TailwindBuilderArgs};
pub use tailwind_version_finder::TailwindVersionFinder;
