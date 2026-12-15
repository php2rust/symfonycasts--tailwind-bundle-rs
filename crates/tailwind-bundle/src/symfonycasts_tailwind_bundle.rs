//! Port of `Symfonycasts\TailwindBundle\SymfonycastsTailwindBundle`.
//!
//! It is a [`Bundle`] whose extension is [`TailwindExtension`]. Its path is
//! `Bundle::getPath()`, the directory of the class file (`src`), in the
//! embedded vendor directory (see [`symfony_finder::embedded`]).
//!
//! Upstream: symfonycasts/tailwind-bundle src/SymfonycastsTailwindBundle.php

#![expect(
    clippy::disallowed_types,
    reason = "the bundle's extension is shared (Arc), as the kernel and container hold it"
)]

use std::sync::Arc;

use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::tailwind_extension::TailwindExtension;

/// The package's directory, relative to the embedded vendor directory.
pub const PACKAGE_DIR: &str = "symfonycasts/tailwind-bundle";

/// `class SymfonycastsTailwindBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SymfonycastsTailwindBundle;

impl SymfonycastsTailwindBundle {
    /// `SymfonycastsTailwindBundle::class`.
    pub const CLASS: &'static str = "Symfonycasts\\TailwindBundle\\SymfonycastsTailwindBundle";

    /// `new SymfonycastsTailwindBundle()`.
    #[must_use]
    pub fn new() -> Bundle<Self> {
        Bundle::new(Self::CLASS, Self).with_path(format!("vendor://{PACKAGE_DIR}/src"))
    }
}

impl BundleSubclass for SymfonycastsTailwindBundle {
    fn file_name(&self) -> String {
        format!("vendor://{PACKAGE_DIR}/src/SymfonycastsTailwindBundle.php")
    }

    /// `createContainerExtension()`.
    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(TailwindExtension::new())))
    }
}
