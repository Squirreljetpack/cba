## [0.10.0] - 2026-12-28

### 🚀 Features

- *(broc)* Use `Vec<String>` for `SHELL` and pass `-NoProfile` on Windows PowerShell

### 🐛 Bug Fixes

- *(bath)* Simplify Windows verbatim paths, uppercase drive letters, and fix absolute paths on root/drive-relative paths

## [0.9.2] - 2026-12-22

### 🚀 Features

- *(bog)* Add `BOGGER::bog_args` and format log macros lazily, skipping formatting for filtered levels
- *(bait)* Add `ResultExt::prefix_with` for lazily formatted error prefixes

### 🐛 Bug Fixes

- *(broc)* Propagate `fork()` failure from `detach` instead of running un-detached and blocking in `spawn_detached`
- *(broc)* Reap the intermediate double-fork child in `spawn_detached`
- Format error prefixes lazily across `broc`, `bo`, `bs`, and `bath`

## [0.9.1] - 2026-12-19

### 🚀 Features

- *(broc)* Add cross-platform parse_cmdline and Command::from_cmdline
- *(broc)* [**breaking**] Resolve $NAME candidates in has_any
- *(broc)* Add ShellFlavor and shell_quote_with
- Display/FromStr for ShellFlavor
- *(bo)* Take Option error callback in load_type_or_default
- Add collapse_tilde path display helper

## [0.9.0] - 2026-12-06

### 🚀 Features

- *(broc)* `has_any` resolves `$NAME` candidates from the environment — a non-empty value wins without a `PATH` check, arguments included — so callers can hand the result straight to `Command::from_cmdline`. Unprefixed candidates are still looked up on `PATH`, returning their own name. Candidates are `&'static str` and the result is `Option<&'static str>`; an environment value is leaked to keep it lifetime-free, and one that is not valid UTF-8 is skipped.

## [0.8.5] - 2026-12-06

### 🚀 Features

- *(broc)* `parse_cmdline` and `Command::from_cmdline` split a command line into a program and its arguments, following each platform's quoting rules
- *(broc)* `has_any` returns the first of several program names that is present on `PATH`

## [0.8.4] - 2026-12-05

### 🚀 Features

- *(broc)* `Child::wait_with_timeout` and `Command::status_with_timeout` bound a child's runtime and kill it on timeout

### 💼 Other

- Revert the BrowserPod `pre_exec` gate

## [0.8.3] - 2026-11-20

### 🐛 Bug Fixes

- *(broc)* Skip `pre_exec` detachment on BrowserPod, where the hooks hang the spawning process
- *(broc)* Stop caret-escaping `& | < > ^` inside quoted `cmd.exe` arguments

## [0.8.2] - 2026-11-19

### 🚀 Features

- *(birs)* Platform config, cache and state directories with environment overrides
- *(bath)* `PathExt::ends_in_separator`
- Rename the `claim` module and feature to `blaim`

### 🐛 Bug Fixes

- *(io)* Keep symlinked destinations when writing atomically
- *(blaim)* Compile on Windows
- *(blaim)* Treat a taken directory name as claimed
- More specific deserialization error messages

## [0.8.1] - 2026-10-30

### 📚 Documentation

- Document the public API

### ⚙️ Miscellaneous Tasks

- Drop unused dirs/anyhow deps, relax version floors, clear clippy lints

## [0.8.0] - 2026-10-29

### 🚀 Features

- Color update
- EnvVars: as_strs method
- Claim
- *(io)* Add atomic typed writes
- *(vecmap)* Add serde impls and unbounded Default

## [0.7.0] - 2026-08-16

### 🚀 Features

- VecMap — const-constructible insertion-ordered map
- Fixes to symlink and serde helpers (compile time error if infinitely recursive types were present!)

## [0.6.0] - 2026-08-02

### 🚀 Features

- Support additional fields in collection wrapper
- Doubled escape splitting
- _trace! macro
- Command::from_script now accepts shell override

## [0.5.0] - 2026-07-03

### 🚀 Features

- Singleton tty
- empty string -> None

## [0.4.0] - 2026-06-04

### 🚀 Features

- Spawn_piped returns Child with Stdout
- change generic bool for parameter in map_reader functions

## [0.3.0] - 2026-05-25

### 🚀 Features

- Middle truncation for ellipsize

## [0.2.0] - 2026-05-21

### 🚀 Features

- Add get, set methods to envvars

## [0.1.2] - 2026-05-20

### 🐛 Bug Fixes

- Load_type no longer autoappends .toml ext

## [0.1.1] - 2026-05-17

### 🚀 Features

- Load_type_or_default_log, spawn_piped no longer silences stdin
- Improved shell quoting and detection on windows

## [0.1.0] - 2026-03-18

### 🚀 Features

- Proper color code handling in bogger

## [0.0.23] - 2026-03-13
- renamed _filename -> filename and removed filename in PathExt

## [0.0.22] - 2026-03-11
- Command::read_to_string

## [0.0.21] - 2026-03-11
- split_on_unescaped_delimiter

## [0.0.20] - 2026-03-09
- rename lib

## [0.0.19] - 2026-03-09

- shell_quote_impl

## [0.0.18] - 2026-03-07

### 🚀 Features

- add an option for creating relative symlinks in symlink fn

### 💼 Other

- fix _dbg! displaying the wrong variable

## [0.0.17] - 2026-02-24
- refactor splitting module

## [0.0.16] - 2026-02-21
- types module now provides definitions by macro
- define_restricted/transparent defaults are now optional
- add a define_const_default macro
- increase `b` count by renaming text -> bring, macros -> baccarat, serde -> bird
- auto_impl macro for wrappers around field 0

## [0.0.11] - 2026-02-18
- update split_parsing function
- doc fixes

## [0.0.10] - 2026-02-16
- See commit log

## [0.0.9] - 2026-02-09

### 🚀 Features

- new modules: bum, text
- Use StringError over plain String for errors
- revised unwrap macro
- container_impl macro

## [0.0.8] - 2026-01-17

Add to_shell_string on PathExt
Wrapper struct macros support meta

## [0.0.7] - 2026-01-16
Protect against windows bugs using ci check