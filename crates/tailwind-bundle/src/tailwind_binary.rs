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

use std::io::{self, Read as _, Write as _};
use std::sync::{Arc, Mutex, MutexGuard};
use std::{fmt, fs};

use php2rs_compatibility_tools::hash::{Hasher, Output, hash_equals};
use php2rs_compatibility_tools::value::string::trim;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::helper::progress_bar::ProgressBar;
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;
use php2rs_rustfony_process::Process;
use symfony_http_client::HttpClient;
use symfony_http_client::callback::Callback;
use symfony_http_client::contracts::HttpClientInterface;

use crate::exception::{Class, Error, Result, lock};
use crate::php;

/// `TailwindBinary::class`.
pub const CLASS: &str = "Symfonycasts\\TailwindBundle\\TailwindBinary";

/// A shared HTTP client.
pub type SharedHttpClient = Arc<dyn HttpClientInterface>;

/// The properties that change after construction.
#[derive(Debug, Clone, Default)]
struct State {
    binary_path: Option<String>,
    binary_version: Option<String>,
}

/// `final class TailwindBinary` (`@internal`).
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
    /// default platform is `'auto'`. A version is not used when there is a
    /// binary path.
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
        let binary_path = binary_path.map(str::to_owned);
        let mut binary_version = binary_version.map(str::to_owned);
        if php::truthy(binary_version.as_deref()) && php::truthy(binary_path.as_deref()) {
            binary_version = None;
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
    /// A `RuntimeException` when the binary fails or prints no version, and
    /// a `LogicException` without a binary path or a version.
    pub fn get_version(&self) -> Result<String> {
        let version = self.state()?.binary_version.clone();
        if let Some(version) = version.filter(|version| php::truthy(Some(version))) {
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
        let State {
            binary_path,
            binary_version,
        } = self.state()?.clone();
        if let Some(path) = binary_path.filter(|path| php::truthy(Some(path))) {
            return Ok(path);
        }

        if !php::truthy(binary_version.as_deref()) {
            return Err(Error::new(
                Class::Logic,
                "You must specify a \"binary\" or \"binary_version\" in your symfonycasts_tailwind config (or run \"tailwind:init\").",
            ));
        }

        let path = format!(
            "{}/{}/{}",
            self.binary_download_dir,
            self.get_version()?,
            Self::get_binary_name(&self.get_raw_version()?, &self.binary_platform)?
        );
        self.state()?.binary_path = Some(path.clone());
        if !php::is_file(&path) || file_is_empty(&path) {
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

        // fetch the expected SHA256 hash upfront so a corrupt download can be
        // detected and removed (see https://github.com/SymfonyCasts/tailwind-bundle/issues/115)
        let expected_hash = self.fetch_expected_hash(&version, &binary_name);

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

        if file_is_empty(&target_path) {
            unlink(&target_path)?;

            return Err(Error::runtime(format!(
                "The downloaded TailwindCSS binary at \"{target_path}\" is empty (0 bytes). On Windows this is usually antivirus software blocking or quarantining the download; add an exclusion for the binary and try again. The empty file has been removed."
            )));
        }

        if let Some(expected_hash) = expected_hash {
            let actual_hash = sha256_file(&target_path)?;
            if !hash_equals(&expected_hash, actual_hash.as_bytes()) {
                unlink(&target_path)?;

                return Err(Error::runtime(format!(
                    "Downloaded binary failed integrity check (expected hash: {}, actual hash: {actual_hash}). The corrupt file has been removed. Please try again.",
                    String::from_utf8_lossy(&expected_hash)
                )));
            }
        }

        Ok(())
    }

    /// `fetchExpectedHash($binaryName)`: the SHA256 hash of the binary in
    /// the release's `sha256sums.txt`, from the same (not rate-limited)
    /// download host as the binary.
    ///
    /// `None` when the file or the binary's entry is not there (older
    /// releases): the integrity check is then skipped.
    fn fetch_expected_hash(&self, version: &str, binary_name: &str) -> Option<Vec<u8>> {
        let url = format!(
            "https://github.com/tailwindlabs/tailwindcss/releases/download/{version}/sha256sums.txt"
        );
        let response = self
            .http_client
            .request("GET", url.as_bytes(), PhpArray::new())
            .ok()?;
        if response.get_status_code().ok()? != 200 {
            return None;
        }
        let content = response.get_content(true).ok()?;

        find_hash(content.as_bytes(), binary_name)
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

/// The hash of `binary_name` in the lines of a `sha256sums.txt`, in lower
/// case.
fn find_hash(content: &[u8], binary_name: &str) -> Option<Vec<u8>> {
    content.split(|&b| b == b'\n').find_map(|line| {
        // each line is "<sha256>  <filename>" (filename may be prefixed with "*" or "./")
        let line = trim(line);
        let (hash, file) = line.split_at(line.iter().position(|&b| is_space(b))?);
        let file = &file[file.iter().take_while(|&&b| is_space(b)).count()..];
        let prefix = file
            .iter()
            .take_while(|b| matches!(b, b'*' | b'.' | b'/'))
            .count();
        (&file[prefix..] == binary_name.as_bytes()).then(|| hash.to_ascii_lowercase())
    })
}

/// `\s` of a regular expression.
const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t'..=b'\r')
}

/// `0 === filesize($path)`.
fn file_is_empty(path: &str) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.len() == 0)
}

/// `hash_file('sha256', $path)`.
fn sha256_file(path: &str) -> Result<String> {
    let failed = |e: &io::Error| {
        warning(&format!(
            "hash_file({path}): Failed to open stream: {}",
            php::io_message(e)
        ))
    };
    let mut file = fs::File::open(path).map_err(|e| failed(&e))?;
    let mut hasher = Hasher::new(b"sha256")
        .map_err(|e| Error::runtime(String::from_utf8_lossy(e.message.as_bytes())))?;
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|e| failed(&e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize(Output::Hex).to_string_lossy().into_owned())
}

/// `unlink($path)`.
fn unlink(path: &str) -> Result<()> {
    fs::remove_file(path).map_err(|e| warning(&format!("unlink({path}): {}", php::io_message(&e))))
}

/// A PHP warning of a file function.
fn warning(message: &str) -> Error {
    Error::new(Class::Warning, message)
}

/// An exception of symfony/console (writing to the output).
fn console_error(error: &php2rs_rustfony_console::ConsoleError) -> Error {
    Error::runtime(error.to_string())
}
