//! Port of `Symfonycasts\TailwindBundle\TailwindBinary`: the Tailwind
//! CLI, downloaded from the Tailwind CSS releases on first use.
//!
//! The version and the binary path are cached as PHP's properties are,
//! behind a lock, so one binary can be shared. A `SymfonyStyle` for the
//! download notes and progress bar is an argument of the methods that may
//! download ([`create_process`](TailwindBinary::create_process)), not a
//! property: a style borrows its command's output.
//!
//! Upstream: symfonycasts/tailwind-bundle src/TailwindBinary.php

#![expect(
    clippy::disallowed_types,
    reason = "the HTTP client is shared (Arc), as a service is"
)]

use std::io::Write as _;
use std::sync::{Arc, Mutex, MutexGuard};
use std::{fmt, fs};

use php_value::{PhpArray, Value};
use symfony_console::helper::progress_bar::ProgressBar;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_http_client::HttpClient;
use symfony_http_client::callback::Callback;
use symfony_http_client::contracts::HttpClientInterface;
use symfony_process::Process;

use crate::exception::{Class, Error, Result, lock};
use crate::php;

/// `TailwindBinary::class`.
pub const CLASS: &str = "Symfonycasts\\TailwindBundle\\TailwindBinary";

/// `TailwindBinary::DEFAULT_VERSION`.
const DEFAULT_VERSION: &str = "v3.4.17";

/// A shared HTTP client.
pub type SharedHttpClient = Arc<dyn HttpClientInterface>;

/// The properties that change after construction.
#[derive(Debug, Default)]
struct State {
    binary_path: Option<String>,
    binary_version: Option<String>,
}

/// `class TailwindBinary`.
pub struct TailwindBinary {
    binary_download_dir: String,
    cwd: String,
    http_client: SharedHttpClient,
    binary_platform: String,
    state: Mutex<State>,
}

impl fmt::Debug for TailwindBinary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TailwindBinary")
            .field("binary_download_dir", &self.binary_download_dir)
            .field("cwd", &self.cwd)
            .field("binary_platform", &self.binary_platform)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl TailwindBinary {
    /// `new TailwindBinary($binaryDownloadDir, $cwd, $binaryPath,
    /// $binaryVersion, $output, $httpClient, $binaryPlatform)`; PHP's
    /// default platform is `'auto'`. Without a binary path or a version, it
    /// triggers a deprecation and uses `v3.4.17`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        binary_download_dir: &str,
        cwd: &str,
        binary_path: Option<&str>,
        binary_version: Option<&str>,
        http_client: Option<SharedHttpClient>,
        binary_platform: &str,
    ) -> Result<Self> {
        let http_client = match http_client {
            Some(client) => client,
            None => Arc::new(HttpClient::create(PhpArray::new(), 6, 50)?),
        };
        let mut binary_path = binary_path.map(str::to_owned);
        let mut binary_version = binary_version.map(str::to_owned);
        if !php::truthy(binary_version.as_deref()) && !php::truthy(binary_path.as_deref()) {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfonycasts/tailwind-bundle",
                b"0.8",
                format!(
                    "Not specifying a \"binary\" or \"binary_version\" is deprecated. {DEFAULT_VERSION} is being used."
                )
                .as_bytes(),
            );
            binary_version = Some(DEFAULT_VERSION.to_owned());
        }

        if php::truthy(binary_version.as_deref()) && php::truthy(binary_path.as_deref()) {
            binary_version = None;
        }
        if binary_path.as_deref() == Some("") {
            binary_path = None;
        }

        Ok(Self {
            binary_download_dir: binary_download_dir.to_owned(),
            cwd: cwd.to_owned(),
            http_client,
            binary_platform: binary_platform.to_owned(),
            state: Mutex::new(State {
                binary_path,
                binary_version,
            }),
        })
    }

    fn state(&self) -> Result<MutexGuard<'_, State>> {
        lock(&self.state)
    }

    /// `createProcess($arguments)`: the binary, downloaded first if it is
    /// not there, with the arguments, in the working directory. Download
    /// notes and the progress bar go to `output`.
    ///
    /// # Errors
    ///
    /// What [`get_version`](Self::get_version) and the download throw.
    pub fn create_process(
        &self,
        arguments: &[String],
        output: Option<&mut SymfonyStyle<'_>>,
    ) -> Result<Process> {
        // add binary to the front of the $arguments array
        let mut command = vec![self.get_binary_path(output)?];
        command.extend(arguments.iter().cloned());

        Ok(Process::with(
            command,
            Some(&self.cwd),
            None,
            None,
            Some(60.0),
        )?)
    }

    /// `getVersion()`: the configured version, or the one `--help` prints.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` when the binary fails or prints no version.
    pub fn get_version(&self) -> Result<String> {
        let version = self.state()?.binary_version.clone();
        if let Some(version) = version
            && !version.is_empty()
        {
            return Ok(version);
        }

        let process = self.create_process(&["--help".to_owned()], None)?;
        process.run()?;
        if !process.is_successful() {
            return Err(Error::runtime(
                "Could not determine the tailwindcss version.",
            ));
        }

        let output = process.get_output()?;
        let Some(version) = php::find_version(&output) else {
            return Err(Error::runtime(
                "Could not determine the tailwindcss version.",
            ));
        };

        self.state()?.binary_version = Some(version.clone());
        Ok(version)
    }

    /// `isV4()`.
    ///
    /// # Errors
    ///
    /// What [`get_version`](Self::get_version) throws.
    pub fn is_v4(&self) -> Result<bool> {
        Ok(php::version_compare(&self.get_raw_version()?, "4.0.0") >= 0)
    }

    /// `getRawVersion()`: the version without its leading `v`s.
    ///
    /// # Errors
    ///
    /// What [`get_version`](Self::get_version) throws.
    pub fn get_raw_version(&self) -> Result<String> {
        Ok(self.get_version()?.trim_start_matches('v').to_owned())
    }

    /// `getBinaryPath()`.
    fn get_binary_path(&self, output: Option<&mut SymfonyStyle<'_>>) -> Result<String> {
        let path = self.state()?.binary_path.clone();
        if let Some(path) = path {
            return Ok(path);
        }

        let path = format!(
            "{}/{}/{}",
            self.binary_download_dir,
            self.get_version()?,
            Self::get_binary_name(&self.get_raw_version()?, &self.binary_platform)?
        );
        self.state()?.binary_path = Some(path.clone());
        if !php::is_file(&path) {
            self.download_executable(output)?;
        }

        Ok(path)
    }

    /// `downloadExecutable()`.
    fn download_executable(&self, mut output: Option<&mut SymfonyStyle<'_>>) -> Result<()> {
        let version = self.get_version()?;
        let binary_name = Self::get_binary_name(&self.get_raw_version()?, &self.binary_platform)?;
        let url = format!(
            "https://github.com/tailwindlabs/tailwindcss/releases/download/{version}/{binary_name}"
        );

        if let Some(io) = output.as_deref_mut() {
            io.note(&[&format!("Downloading TailwindCSS binary from {url}")])
                .map_err(|e| console_error(&e))?;
        }

        let version_dir = format!("{}/{version}", self.binary_download_dir);
        if !php::is_dir(&version_dir) {
            fs::create_dir_all(&version_dir)
                .map_err(|e| warning(&format!("mkdir(): {}", php::io_message(&e))))?;
        }

        let target_path = format!("{version_dir}/{binary_name}");
        // The on_progress callback runs while the stream is read; it keeps
        // the last progress, which the loop below gives to the bar.
        let progress = Arc::new(Mutex::new(None::<(i64, i64)>));
        let recorded = Arc::clone(&progress);
        let mut options = PhpArray::new();
        options.insert(
            "on_progress",
            Callback::object(move |arguments: &[Value]| {
                let int = |i: usize| match arguments.get(i) {
                    Some(Value::Int(n)) => *n,
                    _ => 0,
                };
                if let Ok(mut last) = recorded.lock() {
                    *last = Some((int(0), int(1)));
                }
                Ok(Value::Null)
            }),
        );
        let response = self.http_client.request("GET", url.as_bytes(), options)?;

        let mut file = fs::File::create(&target_path).map_err(|e| {
            warning(&format!(
                "fopen({target_path}): Failed to open stream: {}",
                php::io_message(&e)
            ))
        })?;
        let mut progress_bar: Option<ProgressBar> = None;
        for item in self.http_client.stream(vec![response], None) {
            let (_, chunk) = item?;
            file.write_all(chunk.get_content()?.as_bytes())
                .map_err(|e| warning(&format!("fwrite(): {}", php::io_message(&e))))?;
            let last = lock(&progress)?.take();
            if let (Some((dl_now, dl_size)), Some(io)) = (last, output.as_deref_mut()) {
                // dlSize is not known at the start
                if dl_size != 0 {
                    if progress_bar.is_none() {
                        progress_bar = Some(
                            io.create_progress_bar(dl_size, None)
                                .map_err(|e| console_error(&e))?,
                        );
                    }
                    if let Some(bar) = progress_bar.as_mut() {
                        bar.set_progress(dl_now).map_err(|e| console_error(&e))?;
                    }
                }
            }
        }
        drop(file);
        if let Some(bar) = progress_bar.as_mut() {
            bar.finish().map_err(|e| console_error(&e))?;
        }
        if let Some(io) = output {
            io.writeln_all(&[""], 1).map_err(|e| console_error(&e))?;
        }

        // make file executable
        php::chmod_executable(&target_path);

        Ok(())
    }

    /// `getBinaryName($version, $platform)`: `tailwindcss-<system>`, with
    /// `.exe` on Windows (internal upstream).
    ///
    /// # Errors
    ///
    /// An `Exception` when `$platform` is `'auto'` and the platform or the
    /// architecture is not one Tailwind builds for.
    pub fn get_binary_name(version: &str, platform: &str) -> Result<String> {
        let system = Self::get_binary_system(version, platform)?;
        let is_windows = system.contains("windows");

        Ok(format!(
            "tailwindcss-{system}{}",
            if is_windows { ".exe" } else { "" }
        ))
    }

    /// `getBinarySystem($version, $platform)`.
    fn get_binary_system(version: &str, platform: &str) -> Result<String> {
        if platform != "auto" {
            return Ok(platform.to_owned());
        }

        let os = php::php_os().to_lowercase();
        let machine = php::uname_machine().to_lowercase();

        let systems = [("linux", "linux"), ("darwin", "macos"), ("win", "windows")];
        let architectures = [
            ("arm64", "arm64"),
            ("aarch64", "arm64"),
            ("armv7", "armv7"),
            ("x86_64", "x64"),
            ("amd64", "x64"),
        ];

        // Detect the current system
        let system = systems
            .iter()
            .find(|(key, _)| os.contains(key))
            .map(|(_, name)| *name);

        // Detect the current architecture
        let arch = architectures
            .iter()
            .find(|(key, _)| *key == machine)
            .map(|(_, name)| *name);

        let (Some(system), Some(arch)) = (system, arch) else {
            return Err(Error::new(
                Class::Exception,
                format!("Unknown platform or architecture (OS: {os}, Machine: {machine})."),
            ));
        };

        // Detect MUSL only when version >= 4.0.0
        if system == "linux" && php::version_compare(version, "4.0.0") >= 0 {
            return Ok(format!(
                "{system}-{arch}{}",
                if php::is_musl() { "-musl" } else { "" }
            ));
        }

        Ok(format!("{system}-{arch}"))
    }
}

/// A PHP warning of a file function.
fn warning(message: &str) -> Error {
    Error::new(Class::Warning, message)
}

/// An exception of symfony/console (writing to the output).
fn console_error(error: &symfony_console::ConsoleError) -> Error {
    Error::runtime(error.to_string())
}
