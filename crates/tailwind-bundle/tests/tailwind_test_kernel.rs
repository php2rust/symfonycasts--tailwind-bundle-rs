//! Port of tests/fixtures/TailwindTestKernel.php: the bundle's services in
//! a container, loaded by the bundle's own extension from the kernel's
//! `symfonycasts_tailwind` configuration.
//!
//! Upstream: symfonycasts/tailwind-bundle tests/fixtures/TailwindTestKernel.php

#![expect(
    clippy::disallowed_types,
    reason = "the container shares its class registry (Arc)"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_symfonycasts_tailwind_bundle::dependency_injection::service_objects::{
    TailwindVersionFinderObject, register_classes,
};
use php2rs_symfonycasts_tailwind_bundle::tailwind_version_finder::CLASS as TAILWIND_VERSION_FINDER;
use php2rs_symfonycasts_tailwind_bundle::{SymfonycastsTailwindBundle, TailwindVersionFinder};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};

use crate::support::fixtures;

/// `new TailwindTestKernel($environment, $debug, $tailwindConfig,
/// $projectDir, $versionFinderReleases)`.
pub struct TailwindTestKernel<'a> {
    /// `$environment`.
    pub environment: &'a str,
    /// `$projectDir`.
    pub project_dir: &'a str,
    /// `$tailwindConfig`; `None` is the default one.
    pub tailwind_config: Option<PhpArray>,
    /// `$versionFinderReleases`: the tags the mocked finder returns (newest
    /// first), or `None` to use the real (network) finder.
    pub version_finder_releases: Option<&'a [&'a str]>,
}

impl TailwindTestKernel<'_> {
    /// `boot()`, then `$container->get($id)`.
    pub fn get(self, id: &str) -> Value {
        let mut registry = ClassRegistry::new();
        register_classes(&mut registry);
        let mut container = ContainerBuilder::new();
        container.set_class_registry(Arc::new(registry));
        container
            .set_parameter("kernel.project_dir", self.project_dir)
            .unwrap();
        container
            .set_parameter("kernel.environment", self.environment)
            .unwrap();
        container.set_parameter("kernel.debug", false).unwrap();
        let config = self.tailwind_config.unwrap_or_else(|| {
            php_array![
                "input_css" => php_array![format!("{}/assets/styles/app.css", fixtures())],
                "binary_version" => "v3.4.17",
            ]
        });
        SymfonycastsTailwindBundle::new()
            .get_container_extension()
            .unwrap()
            .unwrap()
            .load(&[config], &mut container)
            .unwrap();

        if let Some(releases) = self.version_finder_releases {
            // synthetic, so that the real instance (with a mock client) can be set
            container
                .get_definition(".tailwind.version_finder")
                .unwrap()
                .set_synthetic(true)
                .set_public(true);
            let finder = TailwindVersionFinder::with_client(mock_http_client(releases)).unwrap();
            container
                .set(
                    ".tailwind.version_finder",
                    Some(TailwindVersionFinderObject::value(
                        TAILWIND_VERSION_FINDER,
                        finder,
                    )),
                )
                .unwrap();
        }

        container
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap()
    }
}

/// `mockHttpClient()`: a client that mimics the GitHub releases API without
/// hitting the network.
fn mock_http_client(releases: &[&str]) -> MockHttpClient {
    let releases = releases_json(releases);

    MockHttpClient::with_factory(ResponseFactory::callback(move |_method, url, _options| {
        // first page lists the releases, later pages are empty to stop pagination
        let first_page = url.ends_with(b"?page=1");
        let body = if first_page { releases.as_str() } else { "[]" };
        Ok(MockResponse::new(
            body,
            php_array!["response_headers" => php_array!["Content-Type" => "application/json"]],
        )
        .into())
    }))
}

/// `json_encode()` of the releases, `['tag_name' => $tag]` each.
pub fn releases_json(tags: &[&str]) -> String {
    let releases: Vec<_> = tags
        .iter()
        .map(|tag| format!(r#"{{"tag_name":"{tag}"}}"#))
        .collect();
    format!("[{}]", releases.join(","))
}
