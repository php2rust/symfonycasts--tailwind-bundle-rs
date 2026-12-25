//! Port of `Symfonycasts\TailwindBundle\AssetMapper\TailwindCssAssetCompiler`:
//! intercepts the "input" Tailwind CSS file and changes its contents to
//! the built version.
//!
//! Upstream: symfonycasts/tailwind-bundle src/AssetMapper/TailwindCssAssetCompiler.php

#![expect(
    clippy::disallowed_types,
    reason = "the builder is a shared service (Arc)"
)]

use std::sync::Arc;

use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::exception::{Class as AssetMapperClass, Error as AssetMapperError};
use symfony_asset_mapper::{AssetMapperInterface, MappedAsset};

use crate::exception::{Class, Error};
use crate::php;
use crate::tailwind_builder::TailwindBuilder;

/// `TailwindCssAssetCompiler::class`.
pub const CLASS: &str = "Symfonycasts\\TailwindBundle\\AssetMapper\\TailwindCssAssetCompiler";

/// `final class TailwindCssAssetCompiler implements AssetCompilerInterface`
/// (`@internal`).
#[derive(Debug)]
pub struct TailwindCssAssetCompiler {
    tailwind_builder: Arc<TailwindBuilder>,
    strict_mode: bool,
}

impl TailwindCssAssetCompiler {
    /// `new TailwindCssAssetCompiler($tailwindBuilder, $strictMode)`;
    /// PHP's default strict mode is `true`.
    #[must_use]
    pub const fn new(tailwind_builder: Arc<TailwindBuilder>, strict_mode: bool) -> Self {
        Self {
            tailwind_builder,
            strict_mode,
        }
    }
}

/// The asset's source path, as a string.
fn source_path(asset: &MappedAsset) -> String {
    asset.source_path().map_or_else(
        |_| String::new(),
        |path| String::from_utf8_lossy(path).into_owned(),
    )
}

impl AssetCompilerInterface for TailwindCssAssetCompiler {
    fn supports(&self, asset: &MappedAsset) -> bool {
        let source_path = source_path(asset);
        let Some(real) = php::realpath(&source_path) else {
            return false;
        };
        if !self.tailwind_builder.get_input_css_paths().contains(&real) {
            return false;
        }

        if !self.strict_mode
            && !php::file_exists(
                &self
                    .tailwind_builder
                    .get_internal_output_css_path(&source_path),
            )
        {
            return false;
        }

        true
    }

    fn compile(
        &self,
        _content: &[u8],
        asset: &MappedAsset,
        _asset_mapper: &dyn AssetMapperInterface,
    ) -> symfony_asset_mapper::Result<Vec<u8>> {
        let source_path = source_path(asset);
        asset.add_file_dependency(
            self.tailwind_builder
                .get_internal_output_css_path(&source_path),
        );

        self.tailwind_builder
            .get_output_css_content(&source_path)
            .map_err(asset_mapper_error)
    }
}

/// The builder's exception as it passes through `AssetMapper`.
fn asset_mapper_error(error: Error) -> AssetMapperError {
    let class = match error.class {
        Class::InvalidArgument => AssetMapperClass::InvalidArgument,
        _ => AssetMapperClass::PhpRuntime,
    };
    AssetMapperError::new(class, error.message)
}
