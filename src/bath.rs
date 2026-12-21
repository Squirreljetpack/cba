//! Path manipulation

use crate::StringError;
use std::path::{Component, Path, PathBuf};

/// Split path around last '.'
pub fn split_ext(p: &str) -> [&str; 2] {
    match p.rfind('.') {
        Some(0) | None => [p, ""],
        Some(idx) if idx + 1 < p.len() => [&p[..idx], &p[idx + 1..]],
        Some(idx) => [&p[..idx], ""], // dot is last character
    }
}

/// Path helpers on anything that is `AsRef<Path>`.
#[easy_ext::ext(PathExt)]
pub impl<T: AsRef<Path>> T {
    /// Convert to str, or provide useful error.
    fn filename(&self) -> Result<&str, StringError> {
        let path = self.as_ref();

        path.file_name()
            .ok_or_else(|| StringError(format!("Failed to determine basename of {path:?}")))?
            .to_str()
            .ok_or_else(|| StringError(format!("Failed to determine basename of {path:?}")))
    }

    /// Get the owned (lossy) basename of a valid path (for display purposes).
    /// Returns the original if path has no filename.
    fn basename(&self) -> String {
        let path = self.as_ref();
        match path.file_name() {
            Some(s) => s.to_string_lossy(),
            None => path.to_string_lossy(),
        }
        .to_string()
    }

    /// Render the path with `home_dir` abbreviated to `~`.
    fn display_short(&self, home_dir: &Path) -> String {
        let path = self.as_ref();
        if let Ok(stripped) = path.strip_prefix(home_dir) {
            PathBuf::from("~").join(stripped).to_string_lossy().into()
        } else {
            path.to_string_lossy().into()
        }
    }

    /// Number of components after [`normalize`](PathExt::normalize).
    fn len(&self) -> usize {
        self.as_ref().normalize().iter().count()
    }

    /// Robustly determine whether a file is hidden
    fn is_hidden(&self) -> bool {
        let mut skip = 0;

        for c in self.as_ref().components().rev() {
            match c {
                Component::ParentDir => {
                    skip += 1;
                }
                Component::CurDir => {}
                Component::Normal(name) => {
                    if skip > 0 {
                        skip -= 1;
                        continue;
                    }
                    return name.as_encoded_bytes().first() == Some(&b'.');
                }
                _ => {}
            }
        }

        false
    }

    /// Whether the path's textual form ends with a directory separator.
    ///
    /// [`Path::components`] drops a trailing separator, so [`abs`](Self::abs)
    /// and [`normalize`](Self::normalize) erase the "write into this
    /// directory" signal carried by user input. Read the intent with this
    /// before normalizing.
    fn ends_in_separator(&self) -> bool {
        self.as_ref()
            .to_string_lossy()
            .chars()
            .next_back()
            .is_some_and(std::path::is_separator)
    }

    /// Prepend base to current path then normalize.
    ///
    /// # Example
    /// ```rust
    /// use std::path::Path;
    /// use cba::{bog::{BogOkExt, BogUnwrapExt}, bath::PathExt, bait::OptionExt};
    ///
    /// let path = Path::new("");
    /// path.abs(std::env::current_dir()._ebog().or_exit());
    /// ```
    fn abs(&self, base: impl AsRef<Path>) -> PathBuf {
        let path = self.as_ref();
        let base = base.as_ref();

        base.join(path).normalize()
    }

    /// Whether the path has no components, i.e. it is `""`.
    fn is_empty(&self) -> bool {
        let path = self.as_ref();
        path.components().next().is_none()
    }

    /// clean path logically (so that all components are [`Component::Normal`])
    fn normalize(&self) -> PathBuf {
        let path = self.as_ref();
        let mut components = path.components().peekable();
        // keep the prefix
        let mut ret = if let Some(c @ Component::Prefix(..)) = components.peek().cloned() {
            components.next();
            PathBuf::from(c.as_os_str())
        } else {
            PathBuf::new()
        };

        for component in components {
            match component {
                Component::Prefix(..) => unreachable!(),
                Component::RootDir => {
                    ret.push(component.as_os_str());
                }
                Component::CurDir => {}
                Component::ParentDir => {
                    ret.pop();
                }
                Component::Normal(c) => {
                    ret.push(c);
                }
            }
        }

        ret
    }
}

/// Render `path` with the user's home directory abbreviated to `~`.
#[cfg(feature = "dirs")]
pub fn collapse_tilde(path: impl AsRef<Path>) -> String {
    let path = path.as_ref();
    match crate::birs::home_dir() {
        Some(home) => path.display_short(&home),
        None => path.to_string_lossy().into(),
    }
}

/// Expands `~` at the start of a path or glob pattern to the user's home directory.
#[cfg(feature = "dirs")]
pub fn expand_tilde(pattern: &str) -> String {
    let Some(rest) = pattern.strip_prefix('~') else {
        return pattern.to_string();
    };

    if !rest.is_empty() && !rest.starts_with(['/', '\\']) {
        return pattern.to_string();
    }

    let Some(home) = dirs::home_dir() else {
        return pattern.to_string();
    };

    format!("{}{}", home.display(), rest)
}

/// Find the root the current directory resides on
/// ```
/// use std::path::PathBuf;
/// use cba::bath::find_root;
///
/// let root: PathBuf = find_root().unwrap_or(PathBuf::from(std::path::MAIN_SEPARATOR_STR));
/// ```
pub fn find_root() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;

    let mut root = PathBuf::new();

    for c in cwd.components() {
        match c {
            Component::Prefix(p) => root.push(p.as_os_str()),
            Component::RootDir => {
                root.push(c.as_os_str());
                return Some(root);
            }
            _ => break,
        }
    }

    if root.as_os_str().is_empty() {
        None
    } else {
        Some(root)
    }
}

// ----------------------

/// Cache the expression into a fn() -> &'static Path
#[macro_export]
macro_rules! expr_as_path_fn {
    ($fn_name:ident, $expr:expr) => {
        pub fn $fn_name() -> &'static std::path::Path {
            static VALUE: std::sync::LazyLock<std::path::PathBuf> =
                std::sync::LazyLock::new(|| $expr.into());
            &VALUE
        }
    };
}

// ----------------------

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};

/// justification: as_encoded_bytes is not reliable for serialization
#[cfg(unix)]
pub fn os_str_to_bytes(string: &OsStr) -> Cow<'_, [u8]> {
    use std::os::unix::ffi::OsStrExt;
    Cow::Borrowed(string.as_bytes())
}

/// justification: as_encoded_bytes is not reliable for serialization
#[cfg(windows)]
pub fn os_str_to_bytes(string: &OsStr) -> Cow<'_, [u8]> {
    use std::os::windows::ffi::OsStrExt;
    let bytes = string.encode_wide().flat_map(u16::to_le_bytes).collect();
    Cow::Owned(bytes)
}

#[cfg(unix)]
/// Rebuild an `OsString` from the bytes produced by [`os_str_to_bytes`].
pub fn bytes_to_os_string(bytes: Vec<u8>) -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(bytes)
}

#[cfg(windows)]
/// Rebuild an `OsString` from little-endian UTF-16 bytes.
pub fn bytes_to_os_string(bytes: Vec<u8>) -> OsString {
    use std::os::windows::ffi::OsStringExt;

    debug_assert!(bytes.len() % 2 == 0, "invalid UTF-16 byte length");

    let wide: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();

    OsString::from_wide(&wide)
}

/// to_string_lossy for any type AsRef<OsStr>.
/// Note: (Intent is that it's possibly useful for macros).
pub fn to_string_lossy(s: &impl AsRef<std::ffi::OsStr>) -> std::borrow::Cow<'_, str> {
    s.as_ref().to_string_lossy()
}
