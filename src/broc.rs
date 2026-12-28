//! Utilities for (spawning) processes

use crate::{StringError, bait::ResultExt, bog::BogOkExt, define_collection_wrapper, ebog};
use cfg_if::cfg_if;
use log::{debug, trace};
use std::{
    env,
    ffi::{OsStr, OsString},
    fmt,
    io,
    path::Path,
    process::{Child, ChildStdout, Command, ExitStatus, Stdio, exit},
    str::FromStr,
    sync::LazyLock,
    thread,
    time::{Duration, Instant},
};

/// Exit status helpers on `Child`.
#[easy_ext::ext(ChildExt)]
impl Child {
    /// Wait for exit and return the code, `1` if killed by a signal or wait failed.
    pub fn wait_for_code(&mut self) -> i32 {
        if let Some(status) = self.wait()._elog() {
            status.code().unwrap_or(1)
        } else {
            1
        }
    }

    /// Wait up to `timeout` for the child to exit. If it is still running after
    /// `timeout`, kill and reap it and return [`io::ErrorKind::TimedOut`].
    pub fn wait_with_timeout(&mut self, timeout: Duration) -> io::Result<ExitStatus> {
        let deadline = Instant::now() + timeout;
        loop {
            match self.try_wait()? {
                Some(status) => return Ok(status),
                None if Instant::now() >= deadline => {
                    let _ = self.kill();
                    let _ = self.wait();
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "child process timed out",
                    ));
                }
                None => thread::sleep(Duration::from_millis(10)),
            }
        }
    }
}

/// Builder helpers on `Command`.
#[easy_ext::ext(CommandExt)]
impl Command {
    /// Use [`SHELL`] to create a command from a shell script
    /// On unix, the empty string is given to $0 so that subsequent args are fed to the script directly.
    pub fn from_script(script: &str, shell: &[OsString]) -> Self {
        let mut cmd = if shell.is_empty() {
            let mut cmd = Command::new(&SHELL[0]);
            cmd.args(&SHELL[1..]);
            cmd
        } else {
            let mut cmd = Command::new(&shell[0]);
            cmd.args(&shell[1..]);
            cmd
        };

        cmd.arg(script);

        #[cfg(unix)]
        if shell.is_empty() {
            cmd.arg("");
        }

        cmd
    }

    /// Parse a command-line string (such as `$PAGER` or `$EDITOR`) into a [`Command`].
    ///
    /// If `cmdline` resolves directly as an executable path or `PATH` entry, it is
    /// used whole without splitting (preserving unquoted paths containing spaces);
    /// otherwise it is split using platform-native quoting rules ([`parse_cmdline`]).
    pub fn from_cmdline(cmdline: impl AsRef<OsStr>) -> Option<Command> {
        let (prog, args) = parse_cmdline(cmdline)?;
        let mut cmd = Command::new(prog);
        cmd.args(args);
        Some(cmd)
    }

    /// [`arg`](Command::arg), returning the command.
    pub fn with_arg<S: AsRef<OsStr>>(mut self, arg: S) -> Self {
        self.arg(arg);
        self
    }

    /// [`args`](Command::args), returning the command.
    pub fn with_args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.args(args);
        self
    }

    /// Display the command.
    /// Does not escape arguments.
    pub fn display(&self) -> String {
        std::iter::once(self.get_program())
            .chain(self.get_args())
            .map(|s| s.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Detach the command.
    /// Does nothing on unsupported platforms (not windows or unix)
    pub fn detach(&mut self) -> &mut Self {
        cfg_if! {
            if #[cfg(unix)] {
                use std::os::unix::process::CommandExt;

                unsafe {
                    self.pre_exec(|| {
                        // POSIX.1-2017 describes `fork` as async-signal-safe with the following note:
                        //
                        // > While the fork() function is async-signal-safe, there is no way for
                        // > an implementation to determine whether the fork handlers established by
                        // > pthread_atfork() are async-signal-safe. [...] It is therefore undefined for the
                        // > fork handlers to execute functions that are not async-signal-safe when fork()
                        // > is called from a signal handler.
                        //
                        // POSIX.1-2024 removes this guarantee and introduces an async-signal-safe
                        // replacement `_Fork`, which we'd like to use, but macOS doesn't support it yet.
                        //
                        // Since we aren't registering any fork handlers, and hopefully the OS doesn't
                        // either, we're fine on systems compatible with POSIX.1-2017, which should be
                        // enough for a long while. If this ever becomes a problem in the future, we should
                        // be able to switch to `_Fork`.
                        match libc::fork() {
                            -1 => return Err(io::Error::last_os_error()),
                            0 => (),
                            _ => libc::_exit(0),
                        }

                        if libc::setsid() == -1 {
                            // continue even if setsid fails
                        }
                        Ok(())
                    });
                }
            } else if #[cfg(windows)] {
                use std::os::windows::process::CommandExt;

                const DETACHED_PROCESS: u32 = 0x00000008;
                const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;

                self.creation_flags(
                    DETACHED_PROCESS // detaches console like CREATE_NO_WINDOW, but also eliminates io
                    | CREATE_NEW_PROCESS_GROUP
                );
            } else {
                log::info!("Failed to detach: unsupported platform")
            }
        }

        self
    }

    /// One-off detached spawn of an executable.
    ///
    /// On Unix, reaps the short-lived intermediate double-fork child so it does
    /// not linger as a zombie. Logs the command in debug builds and prints
    /// errors.
    pub fn spawn_detached(&mut self) -> bool {
        debug!("Spawning detached: {self:?}");

        self.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .detach();

        let Some(mut child) = self
            .spawn()
            .prefix(format_args!("Failed to spawn: {}", self.display()))
            ._ebog()
        else {
            return false;
        };

        #[cfg(unix)]
        {
            let _ = child.wait();
        }
        #[cfg(not(unix))]
        let _ = &mut child;

        true
    }

    /// Spawn command with piped stdout and null stderr.
    /// Debug logs the command.
    pub fn spawn_piped(&mut self) -> Result<(Child, ChildStdout), StringError> {
        trace!("Spawning piped: {self:?}");

        let mut child = self
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .prefix(format_args!("Failed to spawn: {}", self.display()))?;

        match child.stdout.take() {
            Some(stdout) => Ok((child, stdout)),

            None => Err(format!("No stdout for {}.", self.display()).into()),
        }
    }

    /// Run command and return full stdout as a String.
    /// If the command exits non-zero, returns an error including exit code and stderr.
    pub fn read_to_string(&mut self) -> Result<String, StringError> {
        trace!("Collecting output: {self:?}");

        let output = self
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .prefix(format_args!("Failed to spawn: {}", self.display()))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);

            let code = output
                .status
                .code()
                .map_or("None".to_string(), |c| c.to_string());

            return Err(format!(
                "{} exited with code {}: {}",
                self.display(),
                code,
                stderr.trim()
            )
            .into());
        }

        let stdout = String::from_utf8(output.stdout)
            .map_err(|_| format!("{} produced non-UTF8 stdout", self.display()))?;

        Ok(stdout)
    }

    /// Naive check of whether a command succeeds. (i.e. health check).
    pub fn success(&mut self) -> bool {
        self.stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }

    /// Spawn with null stdio and wait up to `timeout`. Kills and reaps the
    /// child on timeout, returning [`io::ErrorKind::TimedOut`].
    pub fn status_with_timeout(&mut self, timeout: Duration) -> io::Result<ExitStatus> {
        let mut child = self
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        child.wait_with_timeout(timeout)
    }

    /// Platform-agnostic exec the command.
    ///
    /// Logs and displays errors.
    pub fn _exec(&mut self) -> ! {
        debug!("Becoming: {self:?}");

        #[cfg(not(windows))]
        {
            // replace current process
            use std::os::unix::process::CommandExt;
            let err = self.exec();

            ebog!("Could not exec {}: {err}", self.display());
            exit(1)
        }

        #[cfg(windows)]
        {
            match self.status() {
                Ok(status) => exit(
                    status
                        .code()
                        .unwrap_or(if status.success() { 0 } else { 1 }),
                ),
                Err(err) => {
                    ebog!("Could not exec {}: {err}", self.display());
                    exit(1)
                }
            }
        }
    }

    /// Spawn the command, with trace and error logging.
    pub fn _spawn(&mut self) -> Option<Child> {
        trace!("Spawning: {self:?}");
        self.spawn()
            .prefix(format_args!("Could not spawn: {}", self.display()))
            ._elog()
    }
}

/// Quotes a argument for placement inside a string submitted to a shell.
/// Returns None if and only if not valid UTF-8.
/// Supports POSIX, pwsh, and cmd.exe.
///
/// ```rust,ignore
/// use std::process::Command;
/// use cba::broc::shell_quote;
///
/// let dangerous_input = "Tom & Jerry %PATH%";
/// let escaped_cmd_str = shell_quote(dangerous_input).unwrap();
/// let output = Command::new("cmd")
///    .arg("/c")
///    .arg(format!("echo {}", escaped_cmd_str))
///    .output()
///    .expect("failed to execute process");
/// ```
pub fn shell_quote(s: impl AsRef<OsStr>) -> Option<String> {
    s.as_ref().to_str().map(shell_quote_impl)
}

fn shell_quote_impl(s: &str) -> String {
    if cfg!(windows) {
        if current_shell() == "cmd.exe" {
            shell_quote_with(s, ShellFlavor::Cmd)
        } else {
            shell_quote_with(s, ShellFlavor::PowerShell)
        }
    } else if cfg!(unix) {
        shell_quote_with(s, ShellFlavor::Posix)
    } else {
        s.into()
    }
}

/// The quoting rules of a shell family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellFlavor {
    /// POSIX-family shells (sh, bash, zsh, …): `'…'` with `'` escaped as `'\''`.
    Posix,
    /// Fish: `'…'` with `\` escaped as `\\` and `'` escaped as `\'`.
    Fish,
    /// PowerShell: `'…'` with `'` escaped by doubling it.
    PowerShell,
    /// cmd.exe: `"…"` with `"` and `%` escaped by doubling them.
    Cmd,
}

impl ShellFlavor {
    /// The name this flavor is declared by in configuration and conditions.
    pub fn as_str(self) -> &'static str {
        match self {
            ShellFlavor::Posix => "posix",
            ShellFlavor::Fish => "fish",
            ShellFlavor::PowerShell => "powershell",
            ShellFlavor::Cmd => "cmd",
        }
    }
}

impl fmt::Display for ShellFlavor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A shell flavor name that matches no known shell family.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown shell flavor '{0}'")]
pub struct ParseShellFlavorError(pub String);

impl FromStr for ShellFlavor {
    type Err = ParseShellFlavorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "posix" => ShellFlavor::Posix,
            "fish" => ShellFlavor::Fish,
            "powershell" => ShellFlavor::PowerShell,
            "cmd" => ShellFlavor::Cmd,
            _ => return Err(ParseShellFlavorError(s.to_string())),
        })
    }
}

/// Quote `s` for placement inside a string submitted to a shell of `flavor`.
///
/// ```
/// use cba::broc::{ShellFlavor, shell_quote_with};
///
/// assert_eq!(shell_quote_with("it's", ShellFlavor::Posix), r#"'it'\''s'"#);
/// assert_eq!(shell_quote_with("it's", ShellFlavor::Fish), r#"'it\'s'"#);
/// ```
pub fn shell_quote_with(s: &str, flavor: ShellFlavor) -> String {
    match flavor {
        ShellFlavor::Posix => format!("'{}'", s.replace('\'', r"'\''")),
        ShellFlavor::Fish => format!("'{}'", s.replace('\\', r"\\").replace('\'', r"\'")),
        ShellFlavor::PowerShell => format!("'{}'", s.replace('\'', "''")),
        ShellFlavor::Cmd => {
            let mut quoted = String::with_capacity(s.len() + 2);
            quoted.push('"');
            for c in s.chars() {
                match c {
                    '"' => quoted.push_str(r#""""#),
                    '%' => quoted.push_str("%%"),
                    _ => quoted.push(c),
                }
            }
            quoted.push('"');
            quoted
        }
    }
}

/// Join arguments into a single string
/// Non-UTF-8 arguments are not escaped
/// cmd.exe is not supported
pub fn format_sh_command(inputs: &[impl AsRef<OsStr>], double: bool) -> OsString {
    let mut cmd = OsString::new();
    let mut first = true;

    for arg in inputs {
        if !first {
            cmd.push(" ");
        }
        first = false;

        let os = arg.as_ref();

        match os.to_str() {
            #[cfg(not(target_os = "windows"))]
            Some(s) => {
                if double {
                    let escaped = s
                        .replace("\\", "\\\\")
                        .replace('\"', "\\\"")
                        .replace("$", "\\$");
                    cmd.push("\"");
                    cmd.push(escaped);
                    cmd.push("\"");
                } else {
                    let escaped = s.replace('\'', "'\\''");
                    cmd.push("'");
                    cmd.push(escaped);
                    cmd.push("'");
                }
            }
            #[cfg(not(target_os = "windows"))]
            None => {
                // no shell-escape if not valid UTF-8 since there is no safe way to do it.
                cmd.push(os);
            }
            #[cfg(target_os = "windows")]
            Some(s) if current_shell() != "cmd.exe" => {
                let escaped = s.replace('\'', "''");
                cmd.push("'");
                cmd.push(escaped);
                cmd.push("'");
            }
            #[cfg(target_os = "windows")]
            _ => {
                cmd.push(os);
            }
        }
    }

    cmd
}

/// Shell-quoted display of a program and its arguments.
pub fn display_sh_prog_and_args(prog: impl AsRef<OsStr>, args: &[impl AsRef<OsStr>]) -> String {
    format_sh_command(
        &{
            let mut i = vec![prog.as_ref()];
            i.extend(args.iter().map(|x| x.as_ref()));
            i
        },
        false,
    )
    .to_string_lossy()
    .to_string()
}

/// Default shell program and arguments for non-interactive script execution
/// (e.g. `["pwsh.exe", "-NoProfile", "-Command"]`, `["cmd.exe", "/C"]`, or `["$SHELL", "-c"]`).
pub static SHELL: LazyLock<Vec<String>> = LazyLock::new(|| {
    #[cfg(windows)]
    {
        // PSModulePath is the most reliable indicator that we are in a PowerShell-configured environment
        if env::var("PSModulePath").is_ok() {
            // 1. Distribution channel is the official marker
            // 2. pwsh usually sets execution policy env vars or specific versioning
            let is_core = env::var("POWERSHELL_DISTRIBUTION_CHANNEL").is_ok()
                || env::var("PSExecutionPolicyPreference").is_ok();

            let exe = if is_core {
                "pwsh.exe"
            } else {
                "powershell.exe"
            };
            vec![exe.to_string(), "-NoProfile".to_string(), "-Command".to_string()]
        } else {
            // Fallback to COMSPEC for CMD
            let path = env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string());
            vec![path, "/C".to_string()]
        }
    }
    #[cfg(unix)]
    {
        let path = env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
        vec![path, "-c".to_string()]
    }
});

/// lowercase filename of [`SHELL`]
pub fn current_shell() -> String {
    if let Some(name) = Path::new(&SHELL[0]).file_name().and_then(|n| n.to_str()) {
        return name.to_ascii_lowercase();
    }
    String::new()
}

/// Cached handle to the controlling terminal's input device (`/dev/tty` on
/// Unix, `CONIN$` on Windows), `None` if it could not be opened.
pub static TTY_IN: LazyLock<Option<std::fs::File>> = LazyLock::new(|| {
    #[cfg(unix)]
    {
        TTY_OUT.as_ref().and_then(|tty| tty.try_clone().ok())
    }
    #[cfg(windows)]
    {
        // `CONIN$` is the console input buffer. Requesting both read and write
        // grants `GENERIC_READ | GENERIC_WRITE` so `GetConsoleMode` /
        // `SetConsoleMode` succeed on the handle.
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("CONIN$")
            .map_err(|e| {
                log::error!("Failed to open global CONIN$: {e}");
                e
            })
            .ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
});

/// Cached handle to the controlling terminal's output device (`/dev/tty` on
/// Unix, `CONOUT$` on Windows), `None` if it could not be opened.
pub static TTY_OUT: LazyLock<Option<std::fs::File>> = LazyLock::new(|| {
    #[cfg(unix)]
    {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/tty")
            .map_err(|e| {
                log::error!("Failed to open global /dev/tty: {e}");
                e
            })
            .ok()
    }
    #[cfg(windows)]
    {
        // `CONOUT$` is the active console screen buffer. `read(true)` grants
        // `GENERIC_READ`, which `GetConsoleMode` (`IsTerminal` / `IsTty`)
        // requires in order to recognize the handle as a terminal.
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("CONOUT$")
            .map_err(|e| {
                log::error!("Failed to open global CONOUT$: {e}");
                e
            })
            .ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
});

/// Returns an interactive input [`Stdio`] handle cloned from [`TTY_IN`].
/// Falls back to [`Stdio::inherit`] if the controlling terminal is unavailable.
pub fn tty_in_or_inherit() -> Stdio {
    if let Some(tty_file) = &*TTY_IN {
        if let Ok(tty_clone) = tty_file.try_clone() {
            return Stdio::from(tty_clone);
        }
        log::error!("Failed to clone cached TTY input handle");
    }

    Stdio::inherit()
}

/// Returns an interactive output [`Stdio`] handle cloned from [`TTY_OUT`].
/// Falls back to [`Stdio::inherit`] if the controlling terminal is unavailable.
pub fn tty_out_or_inherit() -> Stdio {
    if let Some(tty_file) = &*TTY_OUT {
        if let Ok(tty_clone) = tty_file.try_clone() {
            return Stdio::from(tty_clone);
        }
        log::error!("Failed to clone cached TTY output handle");
    }

    Stdio::inherit()
}

use std::{cell::RefCell, collections::HashMap};
thread_local! {
    static HAS_CACHE: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
}

/// Whether `name` resolves on `PATH`. Results are cached per thread.
pub fn has(name: &str) -> bool {
    HAS_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(&found) = cache.get(name) {
            found
        } else {
            let found = which::which(name).is_ok();
            cache.insert(name.to_owned(), found);
            found
        }
    })
}

/// The first of `candidates` that resolves: a `$NAME` candidate resolves to the
/// value of the non-empty environment variable it names (arguments included),
/// any other to its own name if it is on `PATH`.
///
/// The environment value is leaked so the result carries no lifetime; a
/// candidate whose value is not valid UTF-8 is skipped.
pub fn has_any(candidates: &[&'static str]) -> Option<&'static str> {
    candidates.iter().find_map(|candidate| match candidate.strip_prefix('$') {
        Some(var) => env::var(var)
            .ok()
            .filter(|value| !value.is_empty())
            .map(|value| &*Box::leak(value.into_boxed_str())),
        None => has(candidate).then_some(*candidate),
    })
}

// ENV VARS
define_collection_wrapper!(
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[derive(Default, Debug, Clone, PartialEq)]
    EnvVars: Vec<(String, String)>
);

#[macro_export]
/// Build [`EnvVars`] from `key => value` pairs, converting values with `to_string`.
macro_rules! env_vars {
    ($( $name:expr => $value:expr ),* $(,)?) => {
        $crate::broc::EnvVars::from(vec![
            $( ($name.into(), $value.to_string()) ),*
        ])
    };

}
impl EnvVars {
    /// Insert `key`, or overwrite its value if already set.
    pub fn set(&mut self, key: impl Into<String>, value: impl ToString) {
        let key = key.into();
        if let Some((_, v)) = self.iter_mut().find(|(k, _)| k == &key) {
            *v = value.to_string();
        } else {
            self.push((key, value.to_string()));
        }
    }

    /// Value of `key`, if set.
    pub fn get(&self, key: impl AsRef<str>) -> Option<&str> {
        let key = key.as_ref();

        self.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Returns an iterator of borrowed `(&str, &str)` pairs suitable for passing directly into `Command::envs`.
    pub fn as_strs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

/// Parse an environment-style command line (e.g. `$PAGER`, `$EDITOR`) into `(program, args)`.
///
/// Whole-path fast path: if `cmdline` (trimmed when UTF-8) resolves directly via
/// [`which::which`], it is returned intact with empty `args` so unquoted paths
/// containing spaces (such as `C:\Program Files\Git\usr\bin\less.exe`) are preserved.
/// Otherwise UTF-8 input is tokenized with POSIX quoting on Unix and
/// `CommandLineToArgvW` backslash/quote rules on Windows.
pub fn parse_cmdline(cmdline: impl AsRef<OsStr>) -> Option<(OsString, Vec<OsString>)> {
    let raw = cmdline.as_ref();
    if raw.is_empty() {
        return None;
    }
    let probe: &OsStr = match raw.to_str() {
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return None;
            }
            OsStr::new(trimmed)
        }
        None => raw,
    };
    if which::which(probe).is_ok() {
        return Some((probe.to_os_string(), Vec::new()));
    }

    let s = raw.to_str()?;
    let words = split_cmdline(s)?;
    let mut it = words.into_iter().map(OsString::from);
    let prog = it.next()?;
    Some((prog, it.collect()))
}

/// Split a command-line string into words using platform-native quoting rules
/// (POSIX shell quoting on Unix, `CommandLineToArgvW` rules on Windows).
/// Returns `None` if empty or if quotes/escapes are unterminated.
pub fn split_cmdline(s: &str) -> Option<Vec<String>> {
    #[cfg(windows)]
    {
        split_windows_cmdline(s)
    }
    #[cfg(not(windows))]
    {
        split_posix_cmdline(s)
    }
}

fn split_posix_cmdline(s: &str) -> Option<Vec<String>> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Mode {
        Unquoted,
        Single,
        Double,
    }

    let mut mode = Mode::Unquoted;
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut has_token = false;
    let mut chars = s.chars();

    while let Some(c) = chars.next() {
        match mode {
            Mode::Unquoted => match c {
                c if c.is_ascii_whitespace() => {
                    if has_token {
                        words.push(std::mem::take(&mut cur));
                        has_token = false;
                    }
                }
                '\'' => {
                    has_token = true;
                    mode = Mode::Single;
                }
                '"' => {
                    has_token = true;
                    mode = Mode::Double;
                }
                '\\' => {
                    has_token = true;
                    match chars.next() {
                        Some('\n') => {}
                        Some(next) => cur.push(next),
                        None => return None,
                    }
                }
                other => {
                    has_token = true;
                    cur.push(other);
                }
            },
            Mode::Single => {
                if c == '\'' {
                    mode = Mode::Unquoted;
                } else {
                    cur.push(c);
                }
            }
            Mode::Double => match c {
                '"' => mode = Mode::Unquoted,
                '\\' => match chars.next() {
                    Some('\n') => {}
                    Some(next @ ('$' | '`' | '"' | '\\')) => cur.push(next),
                    Some(next) => {
                        cur.push('\\');
                        cur.push(next);
                    }
                    None => return None,
                },
                other => cur.push(other),
            },
        }
    }

    if mode != Mode::Unquoted {
        return None;
    }
    if has_token {
        words.push(cur);
    }
    (!words.is_empty()).then_some(words)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn split_windows_cmdline(s: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut has_token = false;
    let mut in_quotes = false;
    let mut chars = s.chars().peekable();

    while chars.peek().is_some() {
        let mut bs = 0usize;
        while chars.peek() == Some(&'\\') {
            chars.next();
            bs += 1;
        }
        if bs > 0 {
            has_token = true;
            if chars.peek() == Some(&'"') {
                chars.next();
                cur.extend(std::iter::repeat_n('\\', bs / 2));
                if bs.is_multiple_of(2) {
                    if in_quotes && chars.peek() == Some(&'"') {
                        chars.next();
                        cur.push('"');
                    } else {
                        in_quotes = !in_quotes;
                    }
                } else {
                    cur.push('"');
                }
            } else {
                cur.extend(std::iter::repeat_n('\\', bs));
            }
            continue;
        }

        let Some(c) = chars.next() else { break };
        match c {
            '"' => {
                has_token = true;
                if in_quotes && chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = !in_quotes;
                }
            }
            c if !in_quotes && c.is_ascii_whitespace() => {
                if has_token {
                    words.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            other => {
                has_token = true;
                cur.push(other);
            }
        }
    }

    if in_quotes {
        return None;
    }
    if has_token {
        words.push(cur);
    }
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod cmdline_tests {
    use super::*;

    #[test]
    fn posix_and_windows_cmdline_splitting() {
        assert_eq!(
            split_posix_cmdline("mm pager --wrap"),
            Some(vec!["mm".into(), "pager".into(), "--wrap".into()])
        );
        assert_eq!(
            split_posix_cmdline("'/opt/my app/mm' \"pager\" ''"),
            Some(vec!["/opt/my app/mm".into(), "pager".into(), "".into()])
        );
        assert_eq!(split_posix_cmdline("mm 'unclosed"), None);

        assert_eq!(
            split_windows_cmdline(r#"C:\Users\me\bin\mm.exe pager"#),
            Some(vec![r#"C:\Users\me\bin\mm.exe"#.into(), "pager".into()])
        );
        assert_eq!(
            split_windows_cmdline(r#""C:\Program Files\mm\mm.exe" pager --arg="a\"b""#),
            Some(vec![
                r#"C:\Program Files\mm\mm.exe"#.into(),
                "pager".into(),
                r#"--arg=a"b"#.into(),
            ])
        );
        assert_eq!(split_windows_cmdline(r#""C:\unclosed"#), None);
    }

    #[test]
    fn from_script_uses_default_shell_args() {
        let cmd = Command::from_script("echo hi", &[]);
        assert_eq!(cmd.get_program(), OsStr::new(&SHELL[0]));
        let args: Vec<&OsStr> = cmd.get_args().collect();

        #[cfg(windows)]
        {
            if current_shell() == "cmd.exe" {
                assert_eq!(args, [OsStr::new("/C"), OsStr::new("echo hi")]);
            } else {
                assert_eq!(
                    args,
                    [
                        OsStr::new("-NoProfile"),
                        OsStr::new("-Command"),
                        OsStr::new("echo hi"),
                    ]
                );
            }
        }
        #[cfg(unix)]
        assert_eq!(
            args,
            [OsStr::new("-c"), OsStr::new("echo hi"), OsStr::new("")]
        );
    }
}
