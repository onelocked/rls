use crate::entry::EntryMetadata;
use colored::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

static NO_COLOR: AtomicBool = AtomicBool::new(false);

pub fn set_no_color(value: bool) {
    NO_COLOR.store(value, Ordering::Relaxed);
}

pub fn is_no_color() -> bool {
    NO_COLOR.load(Ordering::Relaxed)
}

struct Palette {
    directory: Color,
    symlink: Color,
    executable: Color,
    size: Color,
    date: Color,
    user: Color,
    group: Color,
    permission_dir: Color,
    permission_read: Color,
    permission_write: Color,
    permission_exec: Color,
    permission_none: Color,
}

const PALETTE: Palette = Palette {
    directory: Color::Blue,
    symlink: Color::Cyan,
    executable: Color::Green,
    size: Color::Green,
    date: Color::Blue,
    user: Color::Cyan,
    group: Color::BrightBlack,
    permission_dir: Color::Blue,
    permission_read: Color::Cyan,
    permission_write: Color::Yellow,
    permission_exec: Color::Red,
    permission_none: Color::BrightBlack,
};

pub fn directory_color() -> Color {
    PALETTE.directory
}

fn format_with_color(text: String, color: Color) -> String {
    text.color(color).to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Directory,
    Symlink,
    Executable,
    File,
}

impl FileKind {
    pub fn of_entry(path: &Path, metadata: &EntryMetadata) -> Self {
        if metadata.is_symlink {
            FileKind::Symlink
        } else if metadata.is_dir {
            FileKind::Directory
        } else if is_executable_mode(path, metadata.permissions) {
            FileKind::Executable
        } else {
            FileKind::File
        }
    }
}

fn display_name(path: &Path) -> std::borrow::Cow<'_, str> {
    path.file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_else(|| path.to_string_lossy())
}

fn style_as(text: String, kind: FileKind) -> ColoredString {
    if is_no_color() {
        return text.normal();
    }
    match kind {
        FileKind::Directory => text.color(PALETTE.directory).bold(),
        FileKind::Symlink => text.color(PALETTE.symlink).italic().underline(),
        FileKind::Executable => text.color(PALETTE.executable).bold(),
        FileKind::File => text.normal(),
    }
}

pub fn colorize_file_name_as(path: &Path, kind: FileKind) -> ColoredString {
    let name = display_name(path);
    let text = if kind == FileKind::Directory && path.file_name().is_some() {
        format!("{}/", name)
    } else {
        name.into_owned()
    };
    style_as(text, kind)
}

pub fn colorize_icon_as(icon: &str, kind: FileKind) -> ColoredString {
    if is_no_color() {
        return icon.normal();
    }
    match kind {
        FileKind::Symlink => icon.color(PALETTE.symlink),
        _ => style_as(icon.to_string(), kind),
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

pub fn colorize_size(size: u64) -> ColoredString {
    let formatted = size_text(size);

    if is_no_color() {
        formatted.normal()
    } else {
        formatted.color(PALETTE.size)
    }
}

pub fn colorize_group(group: &str) -> ColoredString {
    if is_no_color() {
        group.normal()
    } else {
        group.color(PALETTE.group)
    }
}

pub fn colorize_user(user: &str) -> ColoredString {
    if is_no_color() {
        user.normal()
    } else {
        user.color(PALETTE.user)
    }
}

static PERMISSION_CACHE: LazyLock<Mutex<HashMap<u32, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn colorize_permissions(mode: u32) -> String {
    if is_no_color() {
        return format_permissions_no_color(mode);
    }

    let Ok(mut cache) = PERMISSION_CACHE.lock() else {
        return format_octal_permissions(mode);
    };
    if let Some(cached) = cache.get(&mode) {
        return cached.clone();
    }
    let rendered = format_octal_permissions(mode);
    cache.insert(mode, rendered.clone());
    rendered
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

fn format_octal_permissions(mode: u32) -> String {
    let kind = octal_file_type(mode);
    let file_type = match kind {
        "l" | "d" => format_with_color(kind.to_string(), PALETTE.permission_dir),
        _ => format_with_color(kind.to_string(), PALETTE.permission_none),
    };

    let perms = mode & 0o777;
    let user = format_with_color(((perms >> 6) & 0o7).to_string(), PALETTE.permission_read);
    let group = format_with_color(((perms >> 3) & 0o7).to_string(), PALETTE.permission_write);
    let other = format_with_color((perms & 0o7).to_string(), PALETTE.permission_exec);

    format!("{}{}{}{}", file_type, user, group, other)
}

fn format_permissions_no_color(mode: u32) -> String {
    format!("{}{:03o}", octal_file_type(mode), mode & 0o777)
}

pub fn colorize_date(date: &std::time::SystemTime) -> ColoredString {
    colorize_date_with_format(date, "%b %d %H:%M")
}

pub fn colorize_date_with_format(date: &std::time::SystemTime, format: &str) -> ColoredString {
    colorize_date_text(format_date(date, format))
}

fn format_date(date: &std::time::SystemTime, format: &str) -> String {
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
            libc::strftime(buf.as_mut_ptr().cast(), buf.len(), fmt.as_ptr(), &tm)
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

pub fn colorize_date_text(formatted: String) -> ColoredString {
    if is_no_color() {
        formatted.normal()
    } else {
        formatted.color(PALETTE.date)
    }
}

fn is_executable_mode(_path: &Path, mode: u32) -> bool {
    mode & 0o111 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_color_octal_permissions_include_file_type() {
        assert_eq!(format_permissions_no_color(0o040755), "d755");
        assert_eq!(format_permissions_no_color(0o100644), "-644");
        assert_eq!(format_permissions_no_color(0o120777), "l777");
    }

    #[test]
    fn date_formats_to_three_parts() {
        let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        let formatted = format_date(&date, "%b %d %H:%M");
        assert_eq!(formatted.split(' ').count(), 3);
        assert!(formatted.contains(':'));
    }
}
