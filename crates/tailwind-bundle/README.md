<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-symfonycasts-tailwind-bundle

A port of
[symfonycasts/tailwind-bundle](https://github.com/SymfonyCasts/tailwind-bundle)
1.0.0 (`9b0afba9`), the Symfony bundle that builds Tailwind CSS with the
standalone Tailwind CLI and gives the built file to AssetMapper. It runs on
php2rust's Symfony (php2rust/symfony--symfony-rs). This port is MIT; the
upstream notice (MIT, SymfonyCasts) is in `LICENSE-UPSTREAM`. Unofficial,
not affiliated with or endorsed by SymfonyCasts or Tailwind Labs.

Each PHP file ported adds a row here; nothing outside this table is
claimed. The per-test status is in
`parity/symfonycasts/tailwind-bundle.tsv` (34 of 34 ported).

| Contract | Source | Evidence |
|---|---|---|
| `TailwindBinary`: the binary name per version and platform (musl from v4.0.0), the download from the Tailwind CSS releases into `<dir>/<version>/` with its SHA256 check, an empty file downloaded again, the process with its arguments and working directory, the version from the configuration or from `--help`, the exception without a binary or version | `src/TailwindBinary.php` | TailwindBinaryTest (all; the real download for v3.4.17 and v4.0.7) |
| `TailwindBuilder`: the input files' validation, `runBuild()` arguments (`-c` before v4, `--watch`, `--poll`, `--minify`, `--postcss`), timeout and errors, `runInit()`, the built file path and content | `src/TailwindBuilder.php` | TailwindBuilderTest (all; real Tailwind v3.4.17 and v4.0.7 builds) |
| `TailwindVersionFinder`: the latest release of a major version from the GitHub API, with the token of `GITHUB_TOKEN`, `GH_TOKEN` or Composer's authentication | `src/TailwindVersionFinder.php` | TailwindVersionFinderTest (all; the real GitHub API in testGetLatestVersion, skipped at its rate limit) |
| `TailwindCssAssetCompiler`: supports the configured input files (with their built file in non-strict mode), gives the built CSS | `src/AssetMapper/TailwindCssAssetCompiler.php` | TailwindCssAssetCompilerTest::testCompile |
| `tailwind:build`, `tailwind:init` and `tailwind:update` | `src/Command/*.php` | TailwindBuildCommandTest, TailwindInitCommandTest, TailwindUpdateCommandTest (all) |
| `SymfonycastsTailwindBundle` (the `symfonycasts_tailwind` tree, `strict_mode` from `kernel.environment`), `config/services.php`; run-time constructors of its services and commands (`dependency_injection::service_objects::register_classes`) | `src/SymfonycastsTailwindBundle.php`, `config/services.php` | The command tests and FunctionalTest load the services through the bundle's extension |
| `FunctionalTest`'s kernel: the input CSS file served by AssetMapper with the built file in it (its `url()` compiled), the error when the file is not built outside the `test` environment, none in it | `tests/fixtures/TailwindTestKernel.php` | FunctionalTest (4; the AssetMapper services wired by hand: symfony-rs builds no run-time AssetMapper services, see `tests/functional_test.rs`) |

## Differences from PHP

They are listed in [docs/differences.md](https://github.com/php2rust/symfonycasts--tailwind-bundle-rs/blob/main/docs/differences.md).
