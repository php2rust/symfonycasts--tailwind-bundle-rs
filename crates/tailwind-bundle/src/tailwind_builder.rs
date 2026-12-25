//! Port of `Symfonycasts\TailwindBundle\TailwindBuilder`: runs Tailwind on
//! the input files.
//!
//! The constructor's optional arguments are the public fields of
//! [`TailwindBuilderArgs`]; `runBuild()`'s named arguments are
//! [`BuildOptions`]. `setOutput($output)` is an argument here: the
//! `SymfonyStyle` that `runBuild()`, `runInit()` and the binary download
//! write to (a style borrows its command's output).
//!
//! Upstream: symfonycasts/tailwind-bundle src/TailwindBuilder.php

#![expect(
    clippy::disallowed_types,
    reason = "the binary is shared (Arc), as the builder caches it"
)]

use std::sync::{Arc, Mutex};
use std::{fmt, fs};

use php2rs_rustfony_console::output::output::OutputInterface as _;
use php2rs_rustfony_console::style::symfony_style::SymfonyStyle;
use php2rs_rustfony_process::{Input, InputStream, Process};

use crate::exception::{Class, Error, Result, lock};
use crate::php;
use crate::tailwind_binary::{SharedHttpClient, TailwindBinary};

/// `TailwindBuilder::class`.
pub const CLASS: &str = "Symfonycasts\\TailwindBundle\\TailwindBuilder";

/// The arguments of `new TailwindBuilder(...)`: the required ones in
/// [`new`](Self::new), the optional ones as fields with PHP's defaults.
#[derive(Clone)]
pub struct TailwindBuilderArgs {
    /// `$projectRootDir`.
    pub project_root_dir: String,
    /// `$inputPaths`.
    pub input_paths: Vec<String>,
    /// `$tailwindVarDir`.
    pub tailwind_var_dir: String,
    /// `$binaryPath` (default `null`).
    pub binary_path: Option<String>,
    /// `$binaryVersion` (default `null`).
    pub binary_version: Option<String>,
    /// `$configPath` (default `'tailwind.config.js'`).
    pub config_path: String,
    /// `$postCssConfigPath` (default `null`).
    pub post_css_config_path: Option<String>,
    /// `$binaryPlatform` (default `'auto'`).
    pub binary_platform: String,
    /// `$processTimeout`, in seconds (default 60); 0 disables it.
    pub process_timeout: i64,
    /// The HTTP client of the binary download; `null`, as the builder
    /// passes it, makes `HttpClient::create()`.
    pub http_client: Option<SharedHttpClient>,
}

impl TailwindBuilderArgs {
    /// The required arguments, with the defaults for the others.
    #[must_use]
    pub fn new(
        project_root_dir: impl Into<String>,
        input_paths: Vec<String>,
        tailwind_var_dir: impl Into<String>,
    ) -> Self {
        Self {
            project_root_dir: project_root_dir.into(),
            input_paths,
            tailwind_var_dir: tailwind_var_dir.into(),
            binary_path: None,
            binary_version: None,
            config_path: "tailwind.config.js".to_owned(),
            post_css_config_path: None,
            binary_platform: "auto".to_owned(),
            process_timeout: 60,
            http_client: None,
        }
    }
}

/// The named arguments of `runBuild()`.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "runBuild()'s named arguments $watch, $poll and $minify"
)]
pub struct BuildOptions {
    /// `$watch`.
    pub watch: bool,
    /// `$poll`.
    pub poll: bool,
    /// `$minify`.
    pub minify: bool,
    /// `$inputFile` (default `null`: the first input file).
    pub input_file: Option<String>,
    /// `$postCssConfigFile` (default `null`: the configured one).
    pub post_css_config_file: Option<String>,
}

/// `final class TailwindBuilder` (`@internal`).
pub struct TailwindBuilder {
    project_root_dir: String,
    input_paths: Vec<String>,
    tailwind_var_dir: String,
    binary_path: Option<String>,
    binary_version: Option<String>,
    config_path: String,
    post_css_config_path: Option<String>,
    binary_platform: String,
    process_timeout: i64,
    http_client: Option<SharedHttpClient>,
    binary: Mutex<Option<Arc<TailwindBinary>>>,
}

impl fmt::Debug for TailwindBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TailwindBuilder")
            .field("project_root_dir", &self.project_root_dir)
            .field("input_paths", &self.input_paths)
            .field("tailwind_var_dir", &self.tailwind_var_dir)
            .field("binary_path", &self.binary_path)
            .field("binary_version", &self.binary_version)
            .field("config_path", &self.config_path)
            .field("post_css_config_path", &self.post_css_config_path)
            .field("binary_platform", &self.binary_platform)
            .field("process_timeout", &self.process_timeout)
            .finish_non_exhaustive()
    }
}

impl TailwindBuilder {
    /// `new TailwindBuilder(...)`: each input path must be a file, as
    /// given or below the project directory.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an input file that does not
    /// exist.
    pub fn new(args: TailwindBuilderArgs) -> Result<Self> {
        let mut builder = Self {
            project_root_dir: args.project_root_dir,
            input_paths: Vec::new(),
            tailwind_var_dir: args.tailwind_var_dir,
            binary_path: args.binary_path,
            binary_version: args.binary_version,
            config_path: args.config_path,
            post_css_config_path: args.post_css_config_path,
            binary_platform: args.binary_platform,
            process_timeout: args.process_timeout,
            http_client: args.http_client,
            binary: Mutex::new(None),
        };
        let paths = args
            .input_paths
            .iter()
            .map(|input_path| builder.validate_input_file(input_path))
            .collect::<Result<Vec<_>>>()?;
        builder.input_paths = paths;
        Ok(builder)
    }

    /// `runBuild(...)`: starts Tailwind on one input file and returns the
    /// running process.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an input file that is missing or
    /// not configured, `--poll` or a `PostCSS` configuration with Tailwind
    /// v4, or a missing `PostCSS` configuration file; what the binary and
    /// the process throw.
    pub fn run_build(
        &self,
        options: BuildOptions,
        mut output: Option<&mut SymfonyStyle<'_>>,
    ) -> Result<Process> {
        let binary = self.create_binary()?;
        let input_path = self.validate_input_file(
            options
                .input_file
                .as_deref()
                .unwrap_or_else(|| self.input_paths.first().map_or("", String::as_str)),
        )?;
        if !self.input_paths.contains(&input_path) {
            return Err(Error::invalid_argument(format!(
                "The input CSS file \"{input_path}\" is not one of the configured input files."
            )));
        }

        if options.poll && binary.is_v4()? {
            return Err(Error::invalid_argument(
                "The --poll option is not supported in Tailwind CSS v4.0.0 and later.",
            ));
        }

        let mut arguments = vec![
            "-i".to_owned(),
            input_path.clone(),
            "-o".to_owned(),
            self.get_internal_output_css_path(&input_path),
        ];
        if !binary.is_v4()? {
            arguments.splice(0..0, ["-c".to_owned(), self.config_path.clone()]);
        }

        if options.watch {
            arguments.push("--watch".to_owned());
            if options.poll {
                arguments.push("--poll".to_owned());
            }
        }

        if options.minify {
            arguments.push("--minify".to_owned());
        }

        let post_css_config_file = options
            .post_css_config_file
            .or_else(|| self.post_css_config_path.clone());
        if php::truthy(post_css_config_file.as_deref()) && binary.is_v4()? {
            return Err(Error::invalid_argument(
                "Custom PostCSS configuration is not supported in Tailwind CSS v4.0.0 and later.",
            ));
        }

        let post_css_config_path =
            self.validate_post_css_config_file(post_css_config_file.as_deref())?;
        if let Some(path) = post_css_config_path.filter(|path| !path.is_empty()) {
            arguments.push("--postcss".to_owned());
            arguments.push(path);
        }

        let process = binary.create_process(&arguments, output.as_deref_mut())?;
        if options.watch {
            process.set_timeout(None)?;
            // setting an input stream causes the command to "wait" for the watch
            let input_stream = InputStream::default();
            process.set_input(Some(Input::from(input_stream)))?;
        } else {
            process.set_timeout(timeout(self.process_timeout))?;
        }

        if let Some(io) = output {
            io.note(&["Executing Tailwind (pass -v to see more details)."])
                .map_err(|e| console_error(&e))?;
            if io.is_verbose() {
                write_command(io, &process)?;
            }
        }

        process.start()?;

        Ok(process)
    }

    /// `runInit()`: starts `tailwindcss init`.
    ///
    /// # Errors
    ///
    /// What the binary and the process throw.
    pub fn run_init(&self, mut output: Option<&mut SymfonyStyle<'_>>) -> Result<Process> {
        let binary = self.create_binary()?;
        let process = binary.create_process(&["init".to_owned()], output.as_deref_mut())?;
        if let Some(io) = output
            && io.is_verbose()
        {
            write_command(io, &process)?;
        }

        process.start()?;

        Ok(process)
    }

    /// `getInternalOutputCssPath($inputPath)`:
    /// `<var dir>/<input file name>.built.css`.
    #[must_use]
    pub fn get_internal_output_css_path(&self, input_path: &str) -> String {
        let input_file_name = php::pathinfo_filename(input_path);

        format!("{}/{input_file_name}.built.css", self.tailwind_var_dir)
    }

    /// `getInputCssPaths()`: the real paths of the input files.
    #[must_use]
    pub fn get_input_css_paths(&self) -> &[String] {
        &self.input_paths
    }

    /// `getConfigFilePath()`.
    #[must_use]
    pub fn get_config_file_path(&self) -> &str {
        &self.config_path
    }

    /// `getOutputCssContent($inputFile)`.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` when the built file does not exist.
    pub fn get_output_css_content(&self, input_file: &str) -> Result<Vec<u8>> {
        let path = self.get_internal_output_css_path(input_file);
        if !php::is_file(&path) {
            return Err(Error::runtime(
                "Built Tailwind CSS file does not exist: run \"php bin/console tailwind:build\" to generate it",
            ));
        }

        fs::read(&path).map_err(|e| {
            Error::new(
                Class::Warning,
                format!(
                    "file_get_contents({path}): Failed to open stream: {}",
                    php::io_message(&e)
                ),
            )
        })
    }

    /// `createBinary()`: the binary, made once.
    ///
    /// # Errors
    ///
    /// What `new TailwindBinary()` throws.
    pub fn create_binary(&self) -> Result<Arc<TailwindBinary>> {
        let mut binary = lock(&self.binary)?;
        if let Some(binary) = binary.as_ref() {
            return Ok(Arc::clone(binary));
        }
        let created = Arc::new(TailwindBinary::new(
            &self.tailwind_var_dir,
            &self.project_root_dir,
            self.binary_path.as_deref(),
            self.binary_version.as_deref(),
            self.http_client.clone(),
            &self.binary_platform,
        )?);
        *binary = Some(Arc::clone(&created));
        drop(binary);
        Ok(created)
    }

    /// `validateInputFile($inputPath)`: the real path of the file, as
    /// given or below the project directory.
    fn validate_input_file(&self, input_path: &str) -> Result<String> {
        let below_project = format!("{}/{input_path}", self.project_root_dir);
        [input_path, below_project.as_str()]
            .into_iter()
            .find(|path| php::is_file(path))
            .map(|path| php::realpath(path).unwrap_or_default())
            .ok_or_else(|| {
                Error::invalid_argument(format!(
                    "The input CSS file \"{input_path}\" does not exist."
                ))
            })
    }

    /// `validatePostCssConfigFile($postCssConfigPath)`.
    fn validate_post_css_config_file(
        &self,
        post_css_config_path: Option<&str>,
    ) -> Result<Option<String>> {
        let Some(post_css_config_path) = post_css_config_path else {
            return Ok(None);
        };

        let below_project = format!("{}/{post_css_config_path}", self.project_root_dir);
        [post_css_config_path, below_project.as_str()]
            .into_iter()
            .find(|path| php::is_file(path))
            .map(|path| Some(php::realpath(path).unwrap_or_default()))
            .ok_or_else(|| {
                Error::invalid_argument(format!(
                    "The PostCSS config file \"{post_css_config_path}\" does not exist."
                ))
            })
    }
}

/// `$timeout ?: null`, in seconds.
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP gives the int to a float parameter"
)]
const fn timeout(seconds: i64) -> Option<f64> {
    if seconds == 0 {
        None
    } else {
        Some(seconds as f64)
    }
}

/// `$output->writeln(['  Command:', '    '.$process->getCommandLine()])`.
fn write_command(io: &mut SymfonyStyle<'_>, process: &Process) -> Result<()> {
    io.writeln_all(
        &[
            "  Command:".to_owned(),
            format!("    {}", process.get_command_line()),
        ],
        1,
    )
    .map_err(|e| console_error(&e))
}

/// An exception of symfony/console (writing to the output).
pub(crate) fn console_error(error: &php2rs_rustfony_console::ConsoleError) -> Error {
    Error::runtime(error.to_string())
}
