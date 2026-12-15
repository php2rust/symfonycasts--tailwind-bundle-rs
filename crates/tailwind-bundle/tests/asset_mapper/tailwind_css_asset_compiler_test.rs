//! Port of tests/AssetMapper/TailwindCssAssetCompilerTest.php.
//!
//! Upstream's `TailwindBuilder` mock is [`MockBuilder`]: it answers as
//! the mock is configured, and counts the calls the mock expects once.
//!
//! Upstream: symfonycasts/tailwind-bundle tests/AssetMapper/TailwindCssAssetCompilerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the compiler takes its builder as Arc, as a shared service"
)]

use std::iter;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset, MappedAssetArgs};
use tailwind_bundle::asset_mapper::tailwind_css_asset_compiler::{
    TailwindBuilderInterface, TailwindCssAssetCompiler,
};
use tailwind_bundle::php;

use crate::support::tests_dir;

/// `$this->createMock(TailwindBuilder::class)` as the test configures it.
#[derive(Default)]
struct MockBuilder {
    internal_output_css_path_calls: AtomicUsize,
    output_css_content_calls: AtomicUsize,
}

impl TailwindBuilderInterface for MockBuilder {
    fn get_input_css_paths(&self) -> Vec<String> {
        vec![php::realpath(&format!("{}/fixtures/assets/styles/app.css", tests_dir())).unwrap()]
    }

    fn get_internal_output_css_path(&self, _input_path: &str) -> String {
        self.internal_output_css_path_calls
            .fetch_add(1, Ordering::SeqCst);
        String::new()
    }

    fn get_output_css_content(&self, _input_file: &str) -> tailwind_bundle::Result<Vec<u8>> {
        self.output_css_content_calls.fetch_add(1, Ordering::SeqCst);
        Ok(b"output content from Tailwind".to_vec())
    }
}

/// `$this->createMock(AssetMapperInterface::class)`.
struct MockAssetMapper;

impl AssetMapperInterface for MockAssetMapper {
    fn get_asset(
        &self,
        _logical_path: &[u8],
    ) -> symfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn all_assets(&self) -> Assets<'_> {
        Box::new(iter::empty())
    }

    fn get_asset_from_source_path(
        &self,
        _source_path: &[u8],
    ) -> symfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn get_public_path(
        &self,
        _logical_path: &[u8],
    ) -> symfony_asset_mapper::Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

/// `new MappedAsset($logicalPath, $sourcePath)`.
fn asset(logical_path: &str, source_path: &str) -> MappedAsset {
    MappedAsset::with(
        logical_path,
        MappedAssetArgs {
            source_path: Some(source_path.as_bytes().to_vec()),
            ..MappedAssetArgs::default()
        },
    )
}

#[test]
fn testCompile() {
    let builder = Arc::new(MockBuilder::default());

    let compiler = TailwindCssAssetCompiler::new(builder.clone(), true);
    let dir = format!("{}/asset_mapper", tests_dir());
    let asset1 = asset(
        "styles/other.css",
        &format!("{dir}/../fixtures/assets/styles/other.css"),
    );
    // extra ../ added so the path doesn't exactly match the string used above
    let asset2 = asset(
        "styles/app.css",
        &format!("{dir}/../../tests/fixtures/assets/styles/app.css"),
    );

    assert!(!compiler.supports(&asset1));
    assert!(compiler.supports(&asset2));
    assert_eq!(
        b"output content from Tailwind".to_vec(),
        compiler
            .compile(b"input content", &asset2, &MockAssetMapper)
            .unwrap()
    );
    assert_eq!(
        1,
        builder
            .internal_output_css_path_calls
            .load(Ordering::SeqCst)
    );
    assert_eq!(1, builder.output_css_content_calls.load(Ordering::SeqCst));
}
