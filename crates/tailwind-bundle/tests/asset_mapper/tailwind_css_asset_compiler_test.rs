//! Port of tests/AssetMapper/TailwindCssAssetCompilerTest.php.
//!
//! Upstream: symfonycasts/tailwind-bundle tests/AssetMapper/TailwindCssAssetCompilerTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the compiler takes its builder as Arc, as a shared service"
)]

use std::sync::{Arc, MutexGuard};
use std::{fs, iter};

use php2rs_symfonycasts_tailwind_bundle::asset_mapper::tailwind_css_asset_compiler::TailwindCssAssetCompiler;
use php2rs_symfonycasts_tailwind_bundle::{TailwindBuilder, TailwindBuilderArgs, php};
use symfony_asset_mapper::compiler::AssetCompilerInterface;
use symfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset, MappedAssetArgs};

use crate::support::{fixtures, serial, tests_dir};

/// `$this->varDir`, with the built file: made by `setUp()`, removed by
/// `tearDown()`.
struct VarDir {
    path: String,
    _serial: MutexGuard<'static, ()>,
}

impl VarDir {
    fn set_up() -> Self {
        let serial = serial();
        let path = format!("{}/var/tailwind", fixtures());
        fs::create_dir_all(&path).unwrap();
        fs::write(
            format!("{path}/app.built.css"),
            "output content from Tailwind",
        )
        .unwrap();
        Self {
            path,
            _serial: serial,
        }
    }
}

impl Drop for VarDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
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
    let var_dir = VarDir::set_up();
    let project_dir = php::realpath(&fixtures()).unwrap();
    let mut args = TailwindBuilderArgs::new(
        project_dir.as_str(),
        vec![format!("{project_dir}/assets/styles/app.css")],
        var_dir.path.as_str(),
    );
    args.binary_version = Some("v3.4.17".to_owned());
    let builder = TailwindBuilder::new(args).unwrap();

    let compiler = TailwindCssAssetCompiler::new(Arc::new(builder), true);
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
}
