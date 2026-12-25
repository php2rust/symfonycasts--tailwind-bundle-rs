//! Port of tests/FunctionalTest.php.
//!
//! symfony-rs builds no run-time `AssetMapper` services in a booted
//! kernel, so [`AssetMapperKernel`] is the kernel's services wired by
//! hand, as symfony-rs's own `AssetMapper` tests wire
//! `AssetMapperTestAppKernel`:
//!
//! - the bundle's services come from the bundle itself (see
//!   [`TailwindTestKernel`]);
//! - the `AssetMapper` services are those of `FrameworkBundle`'s
//!   `asset_mapper.php` for the kernel's `framework.asset_mapper`
//!   configuration (`paths: [fixtures/assets]` and the defaults:
//!   `public_prefix: /assets/`, `missing_import_mode: warn`, dot files
//!   excluded), with the compilers in their tag order: the Tailwind
//!   compiler (priority 10), then the CSS, source map and JavaScript
//!   compilers.
//!
//! The kernel's project directory is `tests/fixtures`, so that
//! `BUILT_CSS_DIR` (`var/tailwind`) is in the ignored
//! `fixtures/var`; upstream's is the package root. `images/penguin.png`,
//! which `app.built.css` refers to, is a binary file: the tests write it
//! (`fixtures/assets/images` is ignored).
//!
//! Upstream: symfonycasts/tailwind-bundle tests/FunctionalTest.php

#![expect(
    clippy::disallowed_types,
    reason = "the services are shared (Arc), as the container shares them"
)]

use std::fs;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_symfonycasts_tailwind_bundle::dependency_injection::service_objects::TailwindCssAssetCompilerObject;
use symfony_asset_mapper::compiler::{
    AssetCompilerInterface, CssAssetUrlCompiler, JavaScriptImportPathCompiler, MissingImportMode,
    SourceMappingUrlsCompiler,
};
use symfony_asset_mapper::factory::{CachedMappedAssetFactory, MappedAssetFactory};
use symfony_asset_mapper::import_map::{ImportMapConfigReader, RemotePackageStorage};
use symfony_asset_mapper::path::PublicAssetsPathResolver;
use symfony_asset_mapper::{
    AssetMapper, AssetMapperCompiler, AssetMapperInterface, AssetMapperRepository,
    CompiledAssetMapperConfigReader, RepositoryOptions,
};

use crate::support::{fixtures, serial};
use crate::tailwind_test_kernel::TailwindTestKernel;

/// `(new Filesystem())->dumpFile(self::BUILT_CSS_DIR.$file, $css)`.
fn dump_built_css(file: &str, css: &str) {
    let built_css_dir = format!("{}/var/tailwind", fixtures());
    fs::create_dir_all(&built_css_dir).unwrap();
    fs::write(format!("{built_css_dir}/{file}"), css).unwrap();
}

/// `setUp()`: `(new Filesystem())->remove(__DIR__.'/../var')`.
fn set_up() {
    let _ = fs::remove_dir_all(format!("{}/var", fixtures()));
    // the image app.built.css refers to: any bytes, as only its digest is read
    let images = format!("{}/assets/images", fixtures());
    fs::create_dir_all(&images).unwrap();
    fs::write(format!("{images}/penguin.png"), b"\x89PNG\r\n\x1a\npenguin").unwrap();
}

/// The `AssetMapper` services of the booted `TailwindTestKernel`.
struct AssetMapperKernel {
    asset_mapper: Arc<AssetMapper>,
}

impl AssetMapperKernel {
    /// `self::bootKernel(['environment' => $environment, 'tailwind_config'
    /// => $tailwindConfig])`.
    fn boot(environment: &str, tailwind_config: Option<PhpArray>) -> Self {
        let project_dir = fixtures();
        let cache_dir = format!("{project_dir}/var/cache/{environment}");

        let tailwind_compiler = TailwindTestKernel {
            environment,
            project_dir: &project_dir,
            tailwind_config,
            version_finder_releases: None,
        }
        .get(".tailwind.css_asset_compiler");
        let tailwind_compiler = TailwindCssAssetCompilerObject::of(&tailwind_compiler).unwrap();

        // FrameworkBundle's asset_mapper.php
        let missing_import_mode = MissingImportMode::Warn;
        let vendor_dir = format!("{project_dir}/assets/vendor").into_bytes();
        let repository = Arc::new(AssetMapperRepository::with_options(
            vec![(format!("{project_dir}/assets").into_bytes(), Vec::new())],
            project_dir.as_str(),
            RepositoryOptions {
                excluded_path_patterns: Vec::new(),
                exclude_dot_files: true,
                debug: true,
            },
        ));
        let path_resolver = Arc::new(PublicAssetsPathResolver::new(b"/assets/"));
        let compiled_config_reader = Arc::new(CompiledAssetMapperConfigReader::new(
            format!("{project_dir}/public/assets").into_bytes(),
        ));
        let config_reader = Arc::new(ImportMapConfigReader::new(
            format!("{project_dir}/importmap.php").into_bytes(),
            Arc::new(RemotePackageStorage::new(vendor_dir.clone())),
        ));
        // asset_mapper_compiler's service locator: the asset_mapper service
        let mapper_slot: Arc<OnceLock<Arc<AssetMapper>>> = Arc::new(OnceLock::new());
        let slot = Arc::clone(&mapper_slot);
        let compilers: Vec<Arc<dyn AssetCompilerInterface>> = vec![
            tailwind_compiler,
            Arc::new(CssAssetUrlCompiler::new(missing_import_mode, None)),
            Arc::new(SourceMappingUrlsCompiler::new()),
            Arc::new(JavaScriptImportPathCompiler::new(
                config_reader,
                missing_import_mode,
                None,
            )),
        ];
        let compiler = Arc::new(AssetMapperCompiler::new(
            compilers,
            Box::new(move || -> Arc<dyn AssetMapperInterface> {
                slot.get().expect("the asset mapper is built").clone()
            }),
        ));
        let factory = Arc::new(CachedMappedAssetFactory::new(
            Arc::new(MappedAssetFactory::new(path_resolver, compiler, vendor_dir)),
            format!("{cache_dir}/asset_mapper").into_bytes(),
            true,
        ));
        let asset_mapper = Arc::new(AssetMapper::new(
            repository,
            factory,
            compiled_config_reader,
        ));
        let _ = mapper_slot.set(Arc::clone(&asset_mapper));

        Self { asset_mapper }
    }
}

#[test]
fn testExceptionThrownIfFileNotBuiltInNonTestEnv() {
    let _serial = serial();
    set_up();
    let kernel = AssetMapperKernel::boot("dev", None);
    let asset_mapper = &kernel.asset_mapper;

    // expectException(\RuntimeException::class): AssetMapper's own
    // RuntimeException extends it
    let error = asset_mapper.get_asset(b"styles/app.css").unwrap_err();
    assert!(
        [
            "RuntimeException",
            "Symfony\\Component\\AssetMapper\\Exception\\RuntimeException"
        ]
        .contains(&error.class().name()),
        "{}: {}",
        error.class().name(),
        String::from_utf8_lossy(error.message())
    );
    // the builder's exception: the file is not built
    assert!(
        String::from_utf8_lossy(error.message())
            .starts_with("Built Tailwind CSS file does not exist")
    );
}

#[test]
fn testExceptionNotThrownIfFileNotBuiltInTestEnv() {
    let _serial = serial();
    set_up();
    let kernel = AssetMapperKernel::boot("test", None);
    let asset_mapper = &kernel.asset_mapper;

    asset_mapper.get_asset(b"styles/app.css").unwrap();
}

#[test]
fn testBuiltCSSFileIsUsedWithV3() {
    let _serial = serial();
    set_up();
    dump_built_css(
        "app.built.css",
        "body {\n    padding: 17px;\n    background-image: url('../images/penguin.png');\n}",
    );

    let kernel = AssetMapperKernel::boot("test", None);
    let asset_mapper = &kernel.asset_mapper;

    let asset = asset_mapper.get_asset(b"styles/app.css").unwrap().unwrap();
    let content = String::from_utf8(asset.content.clone().unwrap()).unwrap();
    assert!(content.contains("padding: 17px"), "{content}");
    // verify the core CSS compiler that handles url() was executed
    assert!(has_digested_penguin(&content), "{content}");
}

#[test]
fn testBuiltCSSFileIsUsedWithV4() {
    let _serial = serial();
    set_up();
    dump_built_css("v4.built.css", "body {\n    background-color: black;\n}");

    let kernel = AssetMapperKernel::boot(
        "test",
        Some(php_array![
            "input_css" => php_array![format!("{}/assets/styles/v4.css", fixtures())],
            "binary_version" => "v4.0.7",
        ]),
    );
    let asset_mapper = &kernel.asset_mapper;

    let asset = asset_mapper.get_asset(b"styles/v4.css").unwrap().unwrap();
    let content = String::from_utf8(asset.content.clone().unwrap()).unwrap();
    assert!(content.contains("background-color: black"), "{content}");
}

/// `/penguin-[a-f0-9]{32}|[\w\d-]{7}\.png/`.
fn has_digested_penguin(content: &str) -> bool {
    let long = content.match_indices("penguin-").any(|(at, needle)| {
        let digest = &content.as_bytes()[at + needle.len()..];
        digest.len() >= 32
            && digest[..32]
                .iter()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    });
    let short = content.match_indices(".png").any(|(at, _)| {
        at >= 7
            && content.as_bytes()[at - 7..at]
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    });
    long || short
}
