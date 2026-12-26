# Differences from PHP

This is the complete list of the known differences between `php2rs-symfonycasts-tailwind-bundle`
and `symfonycasts/tailwind-bundle` 1.0.0. Each one has its reason, and the test that fixes the
behaviour of the port. "Types" in the last column means that the compiler enforces it. "None"
means that no test covers the difference.

Review: the list was made from the crate README and compared with the source on 2026-12-25. Approved by
the owner on 2026-12-26.

| No. | In PHP | In this port | Reason | Test |
|---|---|---|---|---|
| 1 | `setOutput($output)` gives the output to `TailwindBuilder` and `TailwindBinary` | There is no `setOutput()`. `run_build()`, `run_init()` and `TailwindBinary::create_process()` take the `SymfonyStyle` as an argument | A style borrows the output of its command, so an object cannot keep it | Types |
| 2 | The commands write the output of the Tailwind process in the callback of `Process::wait()` | They ask the process for new output in a loop and write it | The callback must be `Send`, and a style is not | `tailwind_builder_test.rs`, `command.rs` |
| 3 | The progress bar of the download moves each time that the HTTP client reports progress | It moves after each part of the file, to the last reported value | The callback cannot borrow the output while the download uses it | None |
| 4 | `PHP_OS`, `php_uname('m')` and the build options of PHP select the Tailwind binary | The system, the processor and the C library that the Rust program was compiled for select it | There is no PHP. The configuration option `binary_platform` can still select another binary | `tailwind_binary_test.rs` |
| 5 | A warning of `mkdir()`, `fopen()`, `fwrite()` or `file_get_contents()` stops the command only when the error handler of Symfony throws it (debug mode) | It is always an error (`ErrorException`) | A Rust function returns its error, and to continue would hide the failure | None |
| 6 | Without `symfony/yaml`, `tailwind:init` and `tailwind:update` stop with "You are using a non-standard Symfony setup. …" | `symfony/yaml` is always there, so this message does not occur | The dependency is not optional in the crate | None |
