use crate::entry::EntryMetadata;
use crate::theme::{color_value_to_color, get_file_color_as, is_no_color, Theme};
use colored::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex, OnceLock};

static CURRENT_THEME: OnceLock<Theme> = OnceLock::new();

pub fn set_theme(theme: Theme) {
    let _ = CURRENT_THEME.set(theme);
}

pub fn get_theme() -> &'static Theme {
    CURRENT_THEME.get_or_init(Theme::default)
}

// Theme colors resolved once on first render, after `set_no_color` has run.
#[allow(dead_code)] // `file`/`directory` are resolved here but selected in theme.
struct ResolvedColors {
    file: Color,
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

static RESOLVED: LazyLock<ResolvedColors> = LazyLock::new(|| {
    let t = &get_theme().colors;
    ResolvedColors {
        file: color_value_to_color(&t.file),
        directory: color_value_to_color(&t.directory),
        symlink: color_value_to_color(&t.symlink),
        executable: color_value_to_color(&t.executable),
        size: color_value_to_color(&t.size),
        date: color_value_to_color(&t.date),
        user: color_value_to_color(&t.user),
        group: color_value_to_color(&t.group),
        permission_dir: color_value_to_color(&t.permission_dir),
        permission_read: color_value_to_color(&t.permission_read),
        permission_write: color_value_to_color(&t.permission_write),
        permission_exec: color_value_to_color(&t.permission_exec),
        permission_none: color_value_to_color(&t.permission_none),
    }
});

/// What kind of entry a name is rendered for. Formatters that already hold
/// entry metadata pass it in so rendering a name never touches the filesystem.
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

/// Applies the theme style for `kind` to arbitrary text (a name or an icon).
fn style_as(text: String, path: &Path, kind: FileKind) -> ColoredString {
    if is_no_color() {
        return text.normal();
    }
    match kind {
        FileKind::Directory => text.color(get_file_color_as(path, true)).bold(),
        FileKind::Symlink => text
            .color(RESOLVED.symlink)
            .italic()
            .underline(),
        FileKind::Executable => text.color(RESOLVED.executable).bold(),
        FileKind::File => text.color(get_file_color_as(path, false)),
    }
}

pub fn colorize_file_name_as(path: &Path, kind: FileKind) -> ColoredString {
    let name = display_name(path);
    // "." and "/" have no file name; don't decorate them as "./" or "//".
    let text = if kind == FileKind::Directory && path.file_name().is_some() {
        format!("{}/", name)
    } else {
        name.into_owned()
    };
    style_as(text, path, kind)
}

/// Colors an icon to match the entry it decorates.
pub fn colorize_icon_as(icon: &str, path: &Path, kind: FileKind) -> ColoredString {
    if is_no_color() {
        return icon.normal();
    }
    match kind {
        // Underlining the icon of a symlink looks like a rendering glitch.
        FileKind::Symlink => icon.color(RESOLVED.symlink),
        _ => style_as(icon.to_string(), path, kind).bold(),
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
        formatted.color(RESOLVED.size)
    }
}

pub fn colorize_group(group: &str) -> ColoredString {
    if is_no_color() {
        group.normal()
    } else {
        group.color(RESOLVED.group)
    }
}

pub fn colorize_user(user: &str) -> ColoredString {
    if is_no_color() {
        user.normal()
    } else {
        user.color(RESOLVED.user)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum PermFormat {
    Symbolic,
    Octal,
    Binary,
    Verbose,
    Compact,
}

impl PermFormat {
    fn from_option(format: Option<&str>) -> Self {
        match format.unwrap_or("symbolic") {
            "octal" => Self::Octal,
            "binary" => Self::Binary,
            "verbose" => Self::Verbose,
            "compact" => Self::Compact,
            _ => Self::Symbolic,
        }
    }
}

static PERMISSION_CACHE: LazyLock<Mutex<HashMap<(u32, PermFormat), String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn colorize_permissions(mode: u32, format: Option<&str>) -> String {
    if is_no_color() {
        return format_permissions_no_color(mode, format);
    }

    let format = PermFormat::from_option(format);
    let Ok(mut cache) = PERMISSION_CACHE.lock() else {
        return render_permissions(mode, format);
    };
    if let Some(cached) = cache.get(&(mode, format)) {
        return cached.clone();
    }
    let rendered = render_permissions(mode, format);
    cache.insert((mode, format), rendered.clone());
    rendered
}

fn render_permissions(mode: u32, format: PermFormat) -> String {
    match format {
        PermFormat::Symbolic => format_symbolic_permissions(mode),
        PermFormat::Octal => format_octal_permissions(mode),
        PermFormat::Binary => format_binary_permissions(mode),
        PermFormat::Verbose => format_verbose_permissions(mode),
        PermFormat::Compact => format_compact_permissions(mode),
    }
}

fn format_symbolic_permissions(mode: u32) -> String {
    let file_type = if mode & 0o170000 == 0o120000 {
        "l".color(RESOLVED.permission_dir)
    } else if mode & 0o170000 == 0o040000 {
        "d".color(RESOLVED.permission_dir)
    } else {
        "-".color(RESOLVED.permission_none)
    };
    let user = triplet(mode, 6);
    let group = triplet(mode, 3);
    let other = triplet(mode, 0);
    format!("{}{}{}{}", file_type, user, group, other)
}

fn format_octal_permissions(mode: u32) -> String {
    let file_type = if mode & 0o170000 == 0o120000 {
        "l".color(RESOLVED.permission_dir)
    } else if mode & 0o170000 == 0o040000 {
        "d".color(RESOLVED.permission_dir)
    } else {
        "-".color(RESOLVED.permission_none)
    };

    let perms = mode & 0o777;
    let user = ((perms >> 6) & 0o7)
        .to_string()
        .color(RESOLVED.permission_read);
    let group = ((perms >> 3) & 0o7)
        .to_string()
        .color(RESOLVED.permission_write);
    let other = (perms & 0o7)
        .to_string()
        .color(RESOLVED.permission_exec);

    format!("{}{}{}{}", file_type, user, group, other)
}

fn format_binary_permissions(mode: u32) -> String {
    let file_type = if mode & 0o170000 == 0o120000 {
        "l".color(RESOLVED.permission_dir)
    } else if mode & 0o170000 == 0o040000 {
        "d".color(RESOLVED.permission_dir)
    } else {
        "-".color(RESOLVED.permission_none)
    };

    let perms = mode & 0o777;
    let binary = format!("{:09b}", perms);

    let mut colored_binary = Vec::new();

    for c in binary[0..3].chars() {
        colored_binary.push(if c == '1' {
            "1".color(RESOLVED.permission_read)
                .to_string()
        } else {
            "0".color(RESOLVED.permission_none)
                .to_string()
        });
    }

    for c in binary[3..6].chars() {
        colored_binary.push(if c == '1' {
            "1".color(RESOLVED.permission_write)
                .to_string()
        } else {
            "0".color(RESOLVED.permission_none)
                .to_string()
        });
    }

    for c in binary[6..9].chars() {
        colored_binary.push(if c == '1' {
            "1".color(RESOLVED.permission_exec)
                .to_string()
        } else {
            "0".color(RESOLVED.permission_none)
                .to_string()
        });
    }

    format!("{}{}", file_type, colored_binary.join(""))
}

fn format_verbose_permissions(mode: u32) -> String {
    let file_type = if mode & 0o170000 == 0o120000 {
        "type:link".color(RESOLVED.permission_dir)
    } else if mode & 0o170000 == 0o040000 {
        "type:dir ".color(RESOLVED.permission_dir)
    } else {
        "type:file".color(RESOLVED.permission_none)
    };

    let user = format!(
        "owner:{}{}{}",
        if mode & 0o400 != 0 { "r" } else { "-" },
        if mode & 0o200 != 0 { "w" } else { "-" },
        if mode & 0o100 != 0 { "x" } else { "-" }
    )
    .color(RESOLVED.permission_read);

    let group = format!(
        "group:{}{}{}",
        if mode & 0o40 != 0 { "r" } else { "-" },
        if mode & 0o20 != 0 { "w" } else { "-" },
        if mode & 0o10 != 0 { "x" } else { "-" }
    )
    .color(RESOLVED.permission_write);

    let other = format!(
        "others:{}{}{}",
        if mode & 0o4 != 0 { "r" } else { "-" },
        if mode & 0o2 != 0 { "w" } else { "-" },
        if mode & 0o1 != 0 { "x" } else { "-" }
    )
    .color(RESOLVED.permission_exec);

    format!("{} {} {} {}", file_type, user, group, other)
}

fn format_compact_permissions(mode: u32) -> String {
    let perms = mode & 0o777;
    format!("{:03o}", perms)
        .color(RESOLVED.permission_read)
        .to_string()
}

fn format_permissions_no_color(mode: u32, format: Option<&str>) -> String {
    match format.unwrap_or("symbolic") {
        "octal" => {
            let file_type = if mode & 0o170000 == 0o120000 {
                "l"
            } else if mode & 0o170000 == 0o040000 {
                "d"
            } else {
                "-"
            };
            let perms = mode & 0o777;
            format!("{}{:03o}", file_type, perms)
        }
        "binary" => {
            let file_type = if mode & 0o170000 == 0o120000 {
                "l"
            } else if mode & 0o170000 == 0o040000 {
                "d"
            } else {
                "-"
            };
            let perms = mode & 0o777;
            format!("{}{:09b}", file_type, perms)
        }
        "extended" => {
            let file_type = if mode & 0o170000 == 0o120000 {
                "l"
            } else if mode & 0o170000 == 0o040000 {
                "d"
            } else {
                "-"
            };
            let user_x = if mode & 0o100 != 0 {
                if mode & 0o4000 != 0 {
                    "s"
                } else {
                    "x"
                }
            } else {
                if mode & 0o4000 != 0 {
                    "S"
                } else {
                    "-"
                }
            };
            let group_x = if mode & 0o10 != 0 {
                if mode & 0o2000 != 0 {
                    "s"
                } else {
                    "x"
                }
            } else {
                if mode & 0o2000 != 0 {
                    "S"
                } else {
                    "-"
                }
            };
            let other_x = if mode & 0o1 != 0 {
                if mode & 0o1000 != 0 {
                    "t"
                } else {
                    "x"
                }
            } else {
                if mode & 0o1000 != 0 {
                    "T"
                } else {
                    "-"
                }
            };
            format!(
                "{}{}{}{}{}{}{}{}{}{}",
                file_type,
                if mode & 0o400 != 0 { "r" } else { "-" },
                if mode & 0o200 != 0 { "w" } else { "-" },
                user_x,
                if mode & 0o40 != 0 { "r" } else { "-" },
                if mode & 0o20 != 0 { "w" } else { "-" },
                group_x,
                if mode & 0o4 != 0 { "r" } else { "-" },
                if mode & 0o2 != 0 { "w" } else { "-" },
                other_x
            )
        }
        "verbose" => {
            let file_type = if mode & 0o170000 == 0o120000 {
                "type:link"
            } else if mode & 0o170000 == 0o040000 {
                "type:dir"
            } else {
                "type:file"
            };
            format!(
                "{} owner:{}{}{} group:{}{}{} others:{}{}{}",
                file_type,
                if mode & 0o400 != 0 { "r" } else { "-" },
                if mode & 0o200 != 0 { "w" } else { "-" },
                if mode & 0o100 != 0 { "x" } else { "-" },
                if mode & 0o40 != 0 { "r" } else { "-" },
                if mode & 0o20 != 0 { "w" } else { "-" },
                if mode & 0o10 != 0 { "x" } else { "-" },
                if mode & 0o4 != 0 { "r" } else { "-" },
                if mode & 0o2 != 0 { "w" } else { "-" },
                if mode & 0o1 != 0 { "x" } else { "-" }
            )
        }
        "compact" => {
            let perms = mode & 0o777;
            format!("{:03o}", perms)
        }
        "descriptive" => {
            let file_type = if mode & 0o170000 == 0o120000 {
                "symbolic link"
            } else if mode & 0o170000 == 0o040000 {
                "directory"
            } else {
                "regular file"
            };
            format!(
                "{}\n{}\n{}\n{}",
                file_type,
                if mode & 0o400 != 0 {
                    "read"
                } else {
                    "not read"
                },
                if mode & 0o200 != 0 { " & write" } else { "" },
                if mode & 0o100 != 0 { " & execute" } else { "" }
            )
        }
        _ => {
            let file_type = if mode & 0o170000 == 0o120000 {
                'l'
            } else if mode & 0o170000 == 0o040000 {
                'd'
            } else {
                '-'
            };
            let mut out = String::with_capacity(10);
            out.push(file_type);
            push_triplet_no_color(&mut out, mode, 6);
            push_triplet_no_color(&mut out, mode, 3);
            push_triplet_no_color(&mut out, mode, 0);
            out
        }
    }
}

fn triplet(mode: u32, shift: u32) -> String {
    let r = if mode >> (shift + 2) & 1u32 != 0 {
        "r".color(RESOLVED.permission_read)
            .to_string()
    } else {
        "-".color(RESOLVED.permission_none)
            .to_string()
    };
    let w = if mode >> (shift + 1) & 1u32 != 0 {
        "w".color(RESOLVED.permission_write)
            .to_string()
    } else {
        "-".color(RESOLVED.permission_none)
            .to_string()
    };
    let x = if mode >> shift & 1u32 != 0 {
        "x".color(RESOLVED.permission_exec)
            .to_string()
    } else {
        "-".color(RESOLVED.permission_none)
            .to_string()
    };
    format!("{}{}{}", r, w, x)
}

fn push_triplet_no_color(out: &mut String, mode: u32, shift: u32) {
    out.push(if mode >> (shift + 2) & 1u32 != 0 { 'r' } else { '-' });
    out.push(if mode >> (shift + 1) & 1u32 != 0 { 'w' } else { '-' });
    out.push(if mode >> shift & 1u32 != 0 { 'x' } else { '-' });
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

    // SAFETY: `tm` is fully initialized and `localtime_r` writes into it;
    // `strftime` reads it and writes at most `buf.len()` bytes.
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
        formatted.color(RESOLVED.date)
    }
}

fn is_executable_mode(_path: &Path, mode: u32) -> bool {
    mode & 0o111 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_color_symbolic_permissions_for_directory_are_not_duplicated() {
        assert_eq!(
            format_permissions_no_color(0o040755, Some("symbolic")),
            "drwxr-xr-x"
        );
    }

    #[test]
    fn no_color_symbolic_permissions_for_regular_file_are_not_duplicated() {
        assert_eq!(
            format_permissions_no_color(0o100644, Some("symbolic")),
            "-rw-r--r--"
        );
    }

    #[test]
    fn no_color_non_symbolic_permission_formats_are_unchanged() {
        assert_eq!(format_permissions_no_color(0o100644, Some("octal")), "-644");
        assert_eq!(
            format_permissions_no_color(0o100644, Some("binary")),
            "-110100100"
        );
        assert_eq!(
            format_permissions_no_color(0o100644, Some("compact")),
            "644"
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
