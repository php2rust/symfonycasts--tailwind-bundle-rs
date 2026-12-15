//! Port of tests/TailwindBuilderTest.php.
//!
//! Each test downloads the Tailwind CLI it runs from the Tailwind CSS
//! releases, into `fixtures/var/tailwind`, as upstream's do.
//!
//! Upstream: symfonycasts/tailwind-bundle tests/TailwindBuilderTest.php

use std::fs;
use std::path::Path;
use std::sync::MutexGuard;

use tailwind_bundle::{BuildOptions, TailwindBuilder, TailwindBuilderArgs};

use crate::support::{fixtures, serial};

/// `setUp()` and `tearDown()`: `fixtures/var/tailwind`, made for the test
/// and removed after it.
struct VarDir {
    _serial: MutexGuard<'static, ()>,
}

impl VarDir {
    fn set_up() -> Self {
        let serial = serial();
        fs::create_dir_all(format!("{}/var/tailwind", fixtures())).unwrap();
        Self { _serial: serial }
    }
}

impl Drop for VarDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(format!("{}/var/tailwind", fixtures()));
    }
}

/// A builder on the fixtures, with `fixtures/var/tailwind` as its var
/// directory.
fn builder(
    input_paths: &[&str],
    binary_version: Option<&str>,
    config_path: Option<&str>,
    post_css_config_path: Option<&str>,
) -> TailwindBuilder {
    let dir = fixtures();
    let mut args = TailwindBuilderArgs::new(
        dir.clone(),
        input_paths
            .iter()
            .map(|path| format!("{dir}/{path}"))
            .collect(),
        format!("{dir}/var/tailwind"),
    );
    args.binary_version = binary_version.map(str::to_owned);
    if let Some(config_path) = config_path {
        args.config_path = format!("{dir}/{config_path}");
    }
    args.post_css_config_path = post_css_config_path.map(|path| format!("{dir}/{path}"));
    TailwindBuilder::new(args).unwrap()
}

/// Runs the build to its end and returns the built file's contents.
fn build(builder: &TailwindBuilder, options: BuildOptions, built_file: &str) -> String {
    let process = builder.run_build(options, None).unwrap();
    process.wait().unwrap();

    assert!(
        process.is_successful(),
        "{}",
        process.get_error_output().unwrap()
    );
    let path = format!("{}/var/tailwind/{built_file}", fixtures());
    assert!(Path::new(&path).is_file());

    fs::read_to_string(path).unwrap()
}

#[test]
fn testIntegrationWithDefaultOptions() {
    let _dir = VarDir::set_up();
    let builder = builder(
        &["assets/styles/app.css"],
        None,
        Some("tailwind.config.js"),
        None,
    );
    let output_file_contents = build(&builder, BuildOptions::default(), "app.built.css");
    assert!(
        output_file_contents.contains("body {\n  background-color: red;\n}"),
        "The output file should contain non-minified CSS."
    );
}

#[test]
fn testIntegrationWithV4() {
    let _dir = VarDir::set_up();
    let builder = builder(&["assets/styles/v4.css"], Some("v4.0.7"), None, None);
    let output_file_contents = build(&builder, BuildOptions::default(), "v4.built.css");
    assert!(
        output_file_contents.contains("body {\n  background-color: black;\n}"),
        "The output file should contain non-minified CSS."
    );
}

#[test]
fn testIntegrationWithMinify() {
    let _dir = VarDir::set_up();
    let builder = builder(
        &["assets/styles/app.css"],
        Some("v3.4.17"),
        Some("tailwind.config.js"),
        None,
    );
    let options = BuildOptions {
        minify: true,
        ..BuildOptions::default()
    };
    let output_file_contents = build(&builder, options, "app.built.css");
    assert!(
        output_file_contents.contains("body{background-color:red}"),
        "The output file should contain minified CSS."
    );
}

#[test]
fn testBuildProvidedInputFile() {
    let _dir = VarDir::set_up();
    let builder = builder(
        &["assets/styles/app.css", "assets/styles/second.css"],
        Some("v3.4.17"),
        Some("tailwind.config.js"),
        None,
    );
    let options = BuildOptions {
        minify: true,
        input_file: Some("assets/styles/second.css".to_owned()),
        ..BuildOptions::default()
    };
    let output_file_contents = build(&builder, options, "second.built.css");
    assert!(
        output_file_contents.contains("body{background-color:blue}"),
        "The output file should contain minified CSS."
    );
}

#[test]
fn testIntegrationWithPostcss() {
    let _dir = VarDir::set_up();
    let builder = builder(
        &["assets/styles/app.css"],
        Some("v3.4.17"),
        Some("tailwind.config.js"),
        Some("postcss.config.js"),
    );
    let output_file_contents = build(&builder, BuildOptions::default(), "app.built.css");
    assert!(
        output_file_contents.contains(".dummy {}"),
        "The output file should contain the dummy CSS added by the dummy plugin."
    );
}
