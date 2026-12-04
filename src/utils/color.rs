use crate::entry::EntryMetadata;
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

pub fn size_text(size: u64) -> String {
    if size < 1024 {
        format!("{}B", size)
    } else if size < 1024 * 1024 {
        format!("{:.1}K", size as f64 / 1024.0)
    } else if size < 1024 * 1024 * 1024 {
        format!("{:.1}M", size as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1}G", size as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn colorize_permissions(mode: u32) -> String {
    if is_no_color() {
        return format_permissions_no_color(mode);
    }
    let mut out = String::with_capacity(40);
    let kind = octal_file_type(mode);
    let kind_code = if kind == "-" {
        PALETTE.permission_none
    } else {
        PALETTE.permission_dir
    };
    push_painted(&mut out, Some(kind_code), kind);
    let perms = mode & 0o777;
    for (code, digit) in [
        (PALETTE.permission_read, perms >> 6),
        (PALETTE.permission_write, perms >> 3),
        (PALETTE.permission_exec, perms),
    ] {
        push_painted(&mut out, Some(code), &(digit & 7).to_string());
    }
    out
}

fn octal_file_type(mode: u32) -> &'static str {
    if mode & 0o170000 == 0o120000 {
        "l"
    } else if mode & 0o170000 == 0o040000 {
        "d"
    } else {
        "-"
    }
}

fn format_permissions_no_color(mode: u32) -> String {
    format!("{}{:03o}", octal_file_type(mode), mode & 0o777)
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
    fn permissions_include_file_type() {
        set_no_color(true);
        assert_eq!(colorize_permissions(0o040755), "d755");
        assert_eq!(colorize_permissions(0o120777), "l777");
        assert_eq!(colorize_permissions(0o100644), "-644");
        set_no_color(false);
        assert_eq!(
            colorize_permissions(0o100754),
            "\u{1b}[90m-\u{1b}[0m\u{1b}[36m7\u{1b}[0m\u{1b}[33m5\u{1b}[0m\u{1b}[31m4\u{1b}[0m"
        );
        assert_eq!(
            colorize_permissions(0o040755),
            "\u{1b}[34md\u{1b}[0m\u{1b}[36m7\u{1b}[0m\u{1b}[33m5\u{1b}[0m\u{1b}[31m5\u{1b}[0m"
        );
    }

    #[test]
    fn date_formats_to_three_parts() {
        let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        let formatted = format_date(&date, "%b %d %H:%M");
        assert_eq!(formatted.split(' ').count(), 3);
        assert!(formatted.contains(':'));
    }
}
