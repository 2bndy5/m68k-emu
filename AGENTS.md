# Instructions for agents

## Constraints and guidelines

- Our primary sources of truth are
  1. reference manuals [in truths/docs/](/truths/docs).
     includes a helpful link to a repo of MD docs in
     [truths/docs/README](truths/docs/README.md).
  2. The [Musashi](https://github.com/kstenerud/Musashi) emulator written in C.
  3. [WinUAE](https://github.com/tonioni/WinUAE), an updated fork of UAE. It is
     under the GPL, so learn from it but do not copy code.
- This crate will not use the `std` lib (`#![no_std]`) to support
  deployment in embedded-software. Use the `core` library instead.
- We don't care about regressions in the rust code until the m68k-emu crate hits
  v1.0 (true stability).
- run tests with `cargo test` to validate existing functionality.
<!-- - new functionality should be verified using new or existing tests.
  - new tests should be isolated to the module that the test is focused on.
  - code used to setup/teardown/mock for tests should not be duplicated in
    multiple modules. Duplicated code can be avoided by added it to a suitable
    module (guarded by `#[cfg(test)])`), and then importing it in other test
    modules as needed. -->
- code coverage can be measured with `cargo llvm-cov --json`. The JSON results
  are printed to stdout. This requires
  [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) installed.
- use `cargo clippy` to lint the project.
- use `cargo fmt` to format the project.
- add documentation comments for all publicly exposed API (structs, enums,
  functions, traits).
- use `cargo doc` to generate documentation for the project.
- adhere to the DRY (Don't Repeat Yourself) convention. If similar code is
  needed, then it should be abstracted into reusable parts.
- write commits and pull request titles as
  [Conventional Commits](https://www.conventionalcommits.org). A pull request is
  squashed into one commit that has its title, and the changelog is made from it.
- do not edit `CHANGELOG.md` or the version by hand, since `release-plz` does.
- The snapshot versioning shall only support version 1. Any changes to snapshot
  implementation shall be considered a milestone towards snapshot version 1
  (stability). We will not be concerned with migrating from older iterations of
  snapshot implementations until the m68k-emu crate hits v1.0.

## Inspecting integration tests assets

The integration tests use the git submodule located
[tests/single-step-assets](tests/single-step-assets).
The assets (tests/single-step-assets/v1/*.json.bin) are used
directly in the integration tests.
They define the known-good states before and after a single step.

### Using `decode.py`

If you need to inspect the \*.json.bin files as \*.json files, then
the [decode.py] script can be run in the folder it resides.
The \*.json files will be generated (and gitignored)
alongside the \*.json.bin files.

> [!CAUTION]
> The [decode.py] script does not accept/use any CLI args.
> It is only designed to decode all \*.json.bin files at once.

[decode.py]: tests/single-step-assets/decode.py

## Using shell commands

This project uses [nur](https://nur-taskrunner.github.io/docs) for
simplifying common dev workflow commands. This means that you can run
[nu shell commands](https://www.nushell.sh/commands)
with the prefix `nur -c`; just be sure to navigate to the desired working
directory because `nur` automatically runs from the directory where the [nurfile](/nurfile) resides.

```shell
nur -c 'cd dir-here; open "file.json" | print'
```
