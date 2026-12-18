use crate::entry::EntryMetadata;
use crate::git::GitStatus;
use std::sync::atomic::{AtomicBool, Ordering};

static NO_COLOR: AtomicBool = AtomicBool::new(false);

pub fn set_no_color(value: bool) {
    NO_COLOR.store(value, Ordering::Relaxed);
}

pub fn is_no_color() -> bool {
    NO_COLOR.load(Ordering::Relaxed)
}

/// SGR parameters for each use; the text around them is what `colored` used to emit.
pub(crate) struct Palette {
    pub(crate) border: &'static str,
    pub(crate) header: &'static str,
    pub(crate) directory: &'static str,
    pub(crate) symlink: &'static str,
    pub(crate) symlink_icon: &'static str,
    pub(crate) executable: &'static str,
    pub(crate) size: &'static str,
    pub(crate) date: &'static str,
    pub(crate) user: &'static str,
    pub(crate) group: &'static str,
    pub(crate) permission_dir: &'static str,
    pub(crate) permission_read: &'static str,
    pub(crate) permission_write: &'static str,
    pub(crate) permission_exec: &'static str,
    pub(crate) permission_none: &'static str,
    pub(crate) git_modified: &'static str,
    pub(crate) git_added: &'static str,
    pub(crate) git_deleted: &'static str,
    pub(crate) git_renamed: &'static str,
    pub(crate) git_untracked: &'static str,
    pub(crate) git_conflicted: &'static str,
}

pub(crate) const PALETTE: Palette = Palette {
    border: "90",
    header: "1;34",
    directory: "34;1",
    symlink: "36;3;4",
    symlink_icon: "36",
    executable: "32;1",
    size: "32",
    date: "34",
    user: "36",
    group: "90",
    permission_dir: "34",
    permission_read: "36",
    permission_write: "33",
    permission_exec: "31",
    permission_none: "90",
    git_modified: "33",
    git_added: "32",
    git_deleted: "31",
    git_renamed: "36",
    git_untracked: "35",
    git_conflicted: "31;1",
};

pub(crate) const RESET: &str = "\u{1b}[0m";

/// Starts a style; returns whether a matching `RESET` must follow.
pub(crate) fn push_style(out: &mut String, codes: Option<&'static str>) -> bool {
    let Some(codes) = codes.filter(|_| !is_no_color()) else {
        return false;
    };
    out.push_str("\u{1b}[");
    out.push_str(codes);
    out.push('m');
    true
}

pub(crate) fn push_painted(out: &mut String, codes: Option<&'static str>, text: &str) {
    if push_style(out, codes) {
        out.push_str(text);
        out.push_str(RESET);
    } else {
        out.push_str(text);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Directory,
    Symlink,
    Executable,
    File,
}

impl FileKind {
    pub fn of_entry(metadata: &EntryMetadata) -> Self {
        if metadata.is_symlink {
            FileKind::Symlink
        } else if metadata.is_dir {
            FileKind::Directory
        } else if is_executable_mode(metadata.permissions) {
            FileKind::Executable
        } else {
            FileKind::File
        }
    }

    /// SGR parameters for the entry name; plain files have none.
    pub(crate) fn style(self) -> Option<&'static str> {
        match self {
            FileKind::Directory => Some(PALETTE.directory),
            FileKind::Symlink => Some(PALETTE.symlink),
            FileKind::Executable => Some(PALETTE.executable),
            FileKind::File => None,
        }
    }
}

impl GitStatus {
    pub(crate) fn style(self) -> &'static str {
        match self {
            GitStatus::Modified => PALETTE.git_modified,
            GitStatus::Added => PALETTE.git_added,
            GitStatus::Deleted => PALETTE.git_deleted,
            GitStatus::Renamed => PALETTE.git_renamed,
            GitStatus::Untracked => PALETTE.git_untracked,
            GitStatus::Conflicted => PALETTE.git_conflicted,
        }
    }
}

/// One stretch of cell text and the SGR parameters styling it, if any.
pub(crate) struct Run<'a> {
    pub(crate) codes: Option<&'static str>,
    pub(crate) text: &'a str,
}

const DIGITS: [&str; 8] = ["0", "1", "2", "3", "4", "5", "6", "7"];

pub(crate) fn permission_runs(mode: u32) -> [Run<'static>; 4] {
    let kind = if mode & 0o170000 == 0o120000 {
        "l"
    } else if mode & 0o170000 == 0o040000 {
        "d"
    } else {
        "-"
    };
    let kind_codes = if kind == "-" {
        PALETTE.permission_none
    } else {
        PALETTE.permission_dir
    };
    let perms = mode & 0o777;
    [
        Run {
            codes: Some(kind_codes),
            text: kind,
        },
        Run {
            codes: Some(PALETTE.permission_read),
            text: DIGITS[(perms >> 6) as usize & 7],
        },
        Run {
            codes: Some(PALETTE.permission_write),
            text: DIGITS[(perms >> 3) as usize & 7],
        },
        Run {
            codes: Some(PALETTE.permission_exec),
            text: DIGITS[perms as usize & 7],
        },
    ]
}

pub fn push_size_text(out: &mut String, size: u64) {
    use std::fmt::Write;

    let scale = match size {
        0..=1023 => {
            let _ = write!(out, "{size}B");
            return;
        }
        1024..=1_048_575 => 1024.0,
        1_048_576..=1_073_741_823 => 1024.0 * 1024.0,
        _ => 1024.0 * 1024.0 * 1024.0,
    };
    let unit = match scale as u64 {
        1024 => 'K',
        1_048_576 => 'M',
        _ => 'G',
    };
    let _ = write!(out, "{:.1}{unit}", size as f64 / scale);
}

// `localtime_r` takes a `time_t` and the libc crate offers no other name for it; the alias is only deprecated for 32-bit musl.
#[allow(deprecated)]
pub fn format_date(date: &std::time::SystemTime, format: &str) -> String {
    let secs = date
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as libc::time_t;

    // SAFETY: `tm` is fully initialized and `localtime_r` writes into it; `strftime` reads it and writes at most `buf.len()` bytes.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut tm).is_null() {
            return String::new();
        }

        let mut buf = [0u8; 64];
        let n = if format.len() < 127 {
            let mut fmt = [0u8; 128];
            fmt[..format.len()].copy_from_slice(format.as_bytes());
            libc::strftime(buf.as_mut_ptr().cast(), buf.len(), fmt.as_ptr().cast(), &tm)
        } else {
            let Ok(fmt) = std::ffi::CString::new(format) else {
                return String::new();
            };
            libc::strftime(buf.as_mut_ptr().cast(), buf.len(), fmt.as_ptr().cast(), &tm)
        };

        if n == 0 {
            String::new()
        } else {
            String::from_utf8_lossy(&buf[..n]).into_owned()
        }
    }
}

pub fn date_text(date: &std::time::SystemTime) -> String {
    format_date(date, "%b %d %H:%M")
}

fn is_executable_mode(mode: u32) -> bool {
    mode & 0o111 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_text_uses_one_decimal_per_unit() {
        let mut out = String::new();
        for (size, expected) in [
            (0, "0B"),
            (1023, "1023B"),
            (1024, "1.0K"),
            (1536, "1.5K"),
            (2304, "2.2K"),
            (1 << 20, "1.0M"),
            (1 << 30, "1.0G"),
        ] {
            out.clear();
            push_size_text(&mut out, size);
            assert_eq!(out, expected);
        }
    }
    #[test]
    fn date_formats_to_three_parts() {
        let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        let formatted = format_date(&date, "%b %d %H:%M");
        assert_eq!(formatted.split(' ').count(), 3);
        assert!(formatted.contains(':'));
    }
}
