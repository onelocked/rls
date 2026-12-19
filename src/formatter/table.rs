use super::column_config::ColumnKey;
use crate::color::{self, FileKind, PALETTE, RESET, Run, permission_runs, push_size_text};
use crate::entry::{Entry, EntryMetadata};
use crate::git::GitStatus;
use crate::icons::{get_icon_as, git_change_icon, git_untracked_icon};
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, SystemTime};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// A table cell as styled text runs; building one allocates only for non-UTF-8 names.
enum Cell<'a> {
    Name {
        tree_prefix: Option<&'a str>,
        icon: Option<(Option<&'static str>, &'static str)>,
        name: Cow<'a, str>,
        is_dir: bool,
        codes: Option<&'static str>,
        git: Option<GitStatus>,
        target: Option<Cow<'a, str>>,
    },
    Painted(&'static str, &'a str),
    Permissions(u32),
}

impl Cell<'_> {
    fn runs_array(&self) -> [Option<Run<'_>>; 11] {
        match self {
            Cell::Name {
                tree_prefix,
                icon,
                name,
                is_dir,
                codes,
                git,
                target,
            } => {
                let target = target.as_deref();
                let git_tracked = git.and_then(|status| status.tracked).map(|change| Run {
                    codes: Some(change.style()),
                    text: git_change_icon(change),
                });
                let git_untracked = git
                    .filter(|status| status.untracked)
                    .map(|_| Run {
                        codes: Some(PALETTE.git_untracked),
                        text: git_untracked_icon(),
                    });
                let has_git = git_tracked.is_some() || git_untracked.is_some();
                let has_both = git_tracked.is_some() && git_untracked.is_some();
                [
                    tree_prefix.map(|text| Run {
                        codes: Some(PALETTE.border),
                        text,
                    }),
                    icon.map(|(codes, icon)| Run { codes, text: icon }),
                    icon.is_some().then_some(Run {
                        codes: None,
                        text: " ",
                    }),
                    Some(Run {
                        codes: *codes,
                        text: name,
                    }),
                    is_dir.then_some(Run {
                        codes: *codes,
                        text: "/",
                    }),
                    target.map(|_| Run {
                        codes: None,
                        text: " -> ",
                    }),
                    target.map(|target| Run {
                        codes: None,
                        text: target,
                    }),
                    has_git.then_some(Run {
                        codes: None,
                        text: " ",
                    }),
                    git_tracked,
                    has_both.then_some(Run {
                        codes: None,
                        text: " ",
                    }),
                    git_untracked,
                ]
            }
            Cell::Painted(codes, text) => [
                Some(Run {
                    codes: Some(*codes),
                    text,
                }),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            ],
            Cell::Permissions(mode) => {
                let [kind, user, group, other] = permission_runs(*mode);
                [
                    Some(kind),
                    Some(user),
                    Some(group),
                    Some(other),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                ]
            }
        }
    }

    fn runs(&self) -> impl Iterator<Item = Run<'_>> {
        self.runs_array().into_iter().flatten()
    }

    fn has_escape(&self) -> bool {
        self.runs().any(|run| run.text.contains('\u{1b}'))
    }

    /// The cell as one string, the way it was rendered before runs existed.
    fn text(&self, colour: bool) -> String {
        let mut out = String::new();
        push_runs(&mut out, self.runs(), colour);
        out
    }

    fn width(&self, colour: bool) -> usize {
        if self.has_escape() {
            return TableFormatter::visible_width(&self.text(colour));
        }
        self.runs().map(|run| run.text.width()).sum()
    }
}

fn open_style(out: &mut String, codes: &str) {
    out.push_str("\u{1b}[");
    out.push_str(codes);
    out.push('m');
}

pub(crate) fn escape_display<'a>(text: Cow<'a, str>) -> Cow<'a, str> {
    if !text.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0}'..='\u{1f}' | '\u{7f}' => {
                const HEX: &[u8; 16] = b"0123456789abcdef";
                out.push_str("\\x{");
                out.push(HEX[(c as usize >> 4) & 0xf] as char);
                out.push(HEX[(c as usize) & 0xf] as char);
                out.push('}');
            }
            _ => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// Consumes the characters of an escape sequence after `ESC`, feeding them to `emit`.
fn consume_escape(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    mut emit: impl FnMut(char),
) {
    match chars.peek().copied() {
        Some('[') => {
            emit(chars.next().unwrap());
            for c in chars.by_ref() {
                emit(c);
                if ('\u{40}'..='\u{7e}').contains(&c) {
                    break;
                }
            }
        }
        Some(']') => {
            emit(chars.next().unwrap());
            while let Some(c) = chars.next() {
                emit(c);
                if c == '\u{7}' {
                    break;
                }
                if c == '\u{1b}' {
                    if chars.peek() == Some(&'\\') {
                        emit(chars.next().unwrap());
                    }
                    break;
                }
            }
        }
        _ => {}
    }
}

/// Writes runs, opening a style only when it changes and resetting when one is left open.
fn push_runs<'a>(out: &mut String, runs: impl Iterator<Item = Run<'a>>, colour: bool) {
    let mut open: Option<&'static str> = None;
    for run in runs {
        let codes = run.codes.filter(|_| colour);
        if codes != open {
            if open.is_some() {
                out.push_str(RESET);
            }
            if let Some(codes) = codes {
                open_style(out, codes);
            }
            open = codes;
        }
        out.push_str(run.text);
    }
    if open.is_some() {
        out.push_str(RESET);
    }
}

/// Writes the first `max - 1` columns of the cell followed by `…`, as `truncate_cell` does.
fn push_truncated(out: &mut String, cell: &Cell<'_>, colour: bool, max: usize) -> usize {
    if cell.has_escape() {
        let truncated = TableFormatter::truncate_cell(&cell.text(colour), max);
        let width = TableFormatter::visible_width(&truncated);
        out.push_str(&truncated);
        return width;
    }
    if max == 0 {
        return 0;
    }
    if max == 1 {
        out.push('…');
        return 1;
    }
    let mut open: Option<&'static str> = None;
    let mut kept = 0;
    'runs: for run in cell.runs() {
        let codes = run.codes.filter(|_| colour);
        if codes != open {
            if open.is_some() {
                out.push_str(RESET);
            }
            if let Some(codes) = codes {
                open_style(out, codes);
            }
            open = codes;
        }
        for c in run.text.chars() {
            let char_width = c.width().unwrap_or(0);
            if kept + char_width > max - 1 {
                break 'runs;
            }
            kept += char_width;
            out.push(c);
        }
    }
    out.push('…');
    if colour && cell.runs().any(|run| run.codes.is_some()) {
        out.push_str(RESET);
    }
    kept + 1
}

/// Like `push_right_aligned_git` for a cell too wide for `width`: keeps the git suffix and truncates only the prefix.
fn push_truncated_git(out: &mut String, cell: &Cell<'_>, colour: bool, width: usize) -> bool {
    let Cell::Name {
        tree_prefix,
        icon,
        name,
        is_dir,
        codes,
        git: Some(_),
        target,
    } = cell
    else {
        return false;
    };
    let runs = cell.runs_array();
    let suffix_width: usize = runs[7..]
        .iter()
        .flatten()
        .map(|run| TableFormatter::visible_width(run.text))
        .sum();
    if suffix_width == 0 || suffix_width >= width {
        return false;
    }
    let prefix_cell = Cell::Name {
        tree_prefix: *tree_prefix,
        icon: *icon,
        name: name.clone(),
        is_dir: *is_dir,
        codes: *codes,
        git: None,
        target: target.clone(),
    };
    let prefix_width = prefix_cell.width(colour);
    let available = width - suffix_width;
    let used = if prefix_width <= available {
        push_runs(out, prefix_cell.runs(), colour);
        prefix_width
    } else {
        push_truncated(out, &prefix_cell, colour, available)
    };
    out.extend(std::iter::repeat_n(' ', width - used - suffix_width));
    push_runs(out, runs.into_iter().skip(7).flatten(), colour);
    true
}

/// Pushes a Name cell with its git indicators flush with the right edge of a `width`-wide cell.
fn push_right_aligned_git(out: &mut String, cell: &Cell<'_>, colour: bool, width: usize) -> bool {
    let Cell::Name { git: Some(_), .. } = cell else {
        return false;
    };
    let [
        tree_prefix,
        icon,
        icon_space,
        name,
        slash,
        arrow,
        target,
        git_space,
        tracked,
        tracked_space,
        untracked,
    ] = cell.runs_array();
    let prefix = [tree_prefix, icon, icon_space, name, slash, arrow, target];
    let suffix = [git_space, tracked, tracked_space, untracked];
    let prefix_width: usize = prefix
        .iter()
        .flatten()
        .map(|run| TableFormatter::visible_width(run.text))
        .sum();
    let suffix_width: usize = suffix
        .iter()
        .flatten()
        .map(|run| TableFormatter::visible_width(run.text))
        .sum();
    push_runs(out, prefix.into_iter().flatten(), colour);
    out.extend(std::iter::repeat_n(
        ' ',
        width.saturating_sub(prefix_width + suffix_width),
    ));
    push_runs(out, suffix.into_iter().flatten(), colour);
    true
}

pub struct TableFormatter {
    show_icons: bool,
    last_minute: u64,
    last_text: String,
    size_text: String,
    columns: [ColumnKey; 6],
    column_count: usize,
    users: HashMap<u32, String>,
    groups: HashMap<u32, String>,
}

impl TableFormatter {
    pub fn new(show_icons: bool, columns: [ColumnKey; 6], column_count: usize) -> Self {
        Self {
            show_icons,
            columns,
            last_minute: u64::MAX,
            last_text: String::new(),
            size_text: String::new(),
            column_count,
            users: HashMap::new(),
            groups: HashMap::new(),
        }
    }

    const PADDING: usize = 1;

    fn visible_width(s: &str) -> usize {
        if !s.as_bytes().contains(&0x1b) {
            return s.width();
        }
        let mut width = 0;
        let mut chars = s.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\u{1b}' {
                consume_escape(&mut chars, |_| {});
            } else {
                width += c.width().unwrap_or(0);
            }
        }
        width
    }

    fn push_header(headers: &[String], widths: &[usize], colored_pipe: &str, out: &mut String) {
        out.push_str(colored_pipe);
        for (width, title) in widths.iter().zip(headers.iter()) {
            let title = Self::truncate_cell(title, *width);
            out.push(' ');
            let styled = color::push_style(out, Some(PALETTE.header));
            out.push_str(&title);
            out.extend(std::iter::repeat_n(
                ' ',
                width.saturating_sub(Self::visible_width(&title)),
            ));
            if styled {
                out.push_str(RESET);
            }
            out.push(' ');
            out.push_str(colored_pipe);
        }
        out.push('\n');
    }

    fn push_border(out: &mut String, left: char, join: char, right: char, widths: &[usize]) {
        let styled = color::push_style(out, Some(PALETTE.border));
        out.push(left);
        for (i, &width) in widths.iter().enumerate() {
            out.extend(std::iter::repeat_n('─', width + Self::PADDING * 2));
            if i < widths.len() - 1 {
                out.push(join);
            }
        }
        out.push(right);
        if styled {
            out.push_str(RESET);
        }
    }

    fn truncate_cell(content: &str, max: usize) -> String {
        if Self::visible_width(content) <= max {
            return content.to_string();
        }
        if max == 0 {
            return String::new();
        }
        if max == 1 {
            return "…".to_string();
        }

        let mut out = String::new();
        let mut width = 0;
        let mut chars = content.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\u{1b}' {
                out.push(c);
                consume_escape(&mut chars, |c| out.push(c));
                continue;
            }
            let char_width = c.width().unwrap_or(0);
            if width + char_width > max - 1 {
                break;
            }
            out.push(c);
            width += char_width;
        }
        out.push('…');
        if content.contains('\u{1b}') {
            out.push_str("\u{1b}[0m");
        }
        out
    }

    fn shrink_to_budget(widths: &mut [usize], budget: usize) {
        let mut total: usize = widths.iter().sum();
        while total > budget {
            let Some((idx, _)) = widths.iter().enumerate().max_by_key(|(_, w)| **w) else {
                break;
            };
            if widths[idx] == 0 {
                break;
            }
            widths[idx] -= 1;
            total -= 1;
        }
    }

    fn terminal_width() -> Option<usize> {
        let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) };
        (rc == 0 && ws.ws_col > 0).then_some(ws.ws_col as usize)
    }

    fn render_cell<'a>(
        &'a mut self,
        entry: &'a Entry,
        metadata: &'a EntryMetadata,
        column: &ColumnKey,
    ) -> Cell<'a> {
        match column {
            ColumnKey::Permissions => Cell::Permissions(metadata.permissions),
            ColumnKey::Size => {
                self.size_text.clear();
                push_size_text(&mut self.size_text, metadata.size);
                Cell::Painted(PALETTE.size, &self.size_text)
            }
            ColumnKey::Modified => {
                Cell::Painted(PALETTE.date, self.format_timestamp(metadata.modified))
            }
            ColumnKey::User => Cell::Painted(
                PALETTE.user,
                self.users
                    .entry(metadata.uid)
                    .or_insert_with(|| resolve_user(metadata.uid)),
            ),
            ColumnKey::Group => Cell::Painted(
                PALETTE.group,
                self.groups
                    .entry(metadata.gid)
                    .or_insert_with(|| resolve_group(metadata.gid)),
            ),
            ColumnKey::Name => {
                let name = entry.name.to_string_lossy();
                let kind = FileKind::of_entry(metadata);
                let is_dir = kind == FileKind::Directory;
                let icon = self.show_icons.then(|| {
                    let icon = get_icon_as(Path::new(&*name), is_dir);
                    let codes = if kind == FileKind::Symlink {
                        Some(PALETTE.symlink_icon)
                    } else {
                        kind.style()
                    };
                    (codes, icon)
                });
                let trailing_slash = name.ends_with('/');
                Cell::Name {
                    tree_prefix: entry.tree_prefix.as_deref(),
                    icon,
                    is_dir: is_dir && !trailing_slash,
                    name: escape_display(name),
                    codes: kind.style(),
                    git: entry.git_status.filter(|_| self.show_icons),
                    target: metadata
                        .link_target
                        .as_deref()
                        .map(|target| escape_display(Cow::Borrowed(target))),
                }
            }
        }
    }

    fn format_timestamp(&mut self, seconds: u64) -> &str {
        if seconds == 0 {
            return "-";
        }
        let minute = seconds / 60;
        if self.last_minute != minute {
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
            self.last_text.clear();
            self.last_text.push_str(&color::date_text(&time));
            self.last_minute = minute;
        }
        &self.last_text
    }

    pub fn format(&mut self, files: &[Entry]) -> String {
        if files.is_empty() {
            return String::new();
        }

        let colour = !color::is_no_color();
        let columns = self.columns;
        let columns = &columns[..self.column_count];
        let headers: Vec<String> = columns
            .iter()
            .map(|column| column.header_label().to_string())
            .collect();
        let mut widths: Vec<usize> = headers
            .iter()
            .map(|header| Self::visible_width(header))
            .collect();

        // Pass one measures every cell; pass two renders, once the column widths are final.
        let mut row_widths: Vec<[u16; 6]> = Vec::with_capacity(files.len());
        for entry in files {
            let mut row = [0; 6];
            for (idx, column) in columns.iter().enumerate() {
                let cell = self.render_cell(entry, &entry.metadata, column);
                let width = cell.width(colour);
                row[idx] = width as u16;
                if width > widths[idx] {
                    widths[idx] = width;
                }
            }
            row_widths.push(row);
        }

        if crate::tty::stdout_is_terminal() {
            if let Some(term_width) = Self::terminal_width() {
                let overhead = self.column_count * (Self::PADDING * 2 + 1) + 1;
                Self::shrink_to_budget(&mut widths, term_width.saturating_sub(overhead));
            }
        }

        let alignments: Vec<bool> = columns.iter().map(ColumnKey::align_right).collect();
        let mut colored_pipe = String::new();
        color::push_painted(&mut colored_pipe, Some(PALETTE.border), "│");

        let colour_bytes = if colour { 40 } else { 0 };
        let mut output = String::with_capacity(
            files.len() * (widths.iter().sum::<usize>() + self.column_count * colour_bytes)
                + files.len() * (self.column_count * (colored_pipe.len() + 2) + 1)
                + 64,
        );
        Self::push_border(&mut output, '┌', '┬', '┐', &widths);
        output.push('\n');
        Self::push_header(&headers, &widths, &colored_pipe, &mut output);
        Self::push_border(&mut output, '├', '┼', '┤', &widths);
        output.push('\n');

        for (entry, row) in files.iter().zip(&row_widths) {
            output.push_str(&colored_pipe);
            for (idx, column) in columns.iter().enumerate() {
                let cell = self.render_cell(entry, &entry.metadata, column);
                let width = widths[idx];
                let cell_width = row[idx] as usize;
                output.push(' ');
                let padding = if cell_width > width {
                    if push_truncated_git(&mut output, &cell, colour, width) {
                        0
                    } else {
                        width - push_truncated(&mut output, &cell, colour, width)
                    }
                } else if alignments[idx] {
                    output.extend(std::iter::repeat_n(' ', width - cell_width));
                    push_runs(&mut output, cell.runs(), colour);
                    0
                } else if push_right_aligned_git(&mut output, &cell, colour, width) {
                    0
                } else {
                    push_runs(&mut output, cell.runs(), colour);
                    width - cell_width
                };
                output.extend(std::iter::repeat_n(' ', padding));
                output.push(' ');
                output.push_str(&colored_pipe);
            }
            output.push('\n');
        }

        Self::push_border(&mut output, '└', '┴', '┘', &widths);
        output.push('\n');

        output
    }

    pub fn format_tree(&mut self, files: &[Entry]) -> String {
        let colour = !color::is_no_color();
        let mut output = String::new();
        for entry in files {
            let cell = self.render_cell(entry, &entry.metadata, &ColumnKey::Name);
            push_runs(&mut output, cell.runs(), colour);
            output.push('\n');
        }
        output
    }
}

fn resolve_user(uid: u32) -> String {
    let mut buf: Vec<libc::c_char> = vec![0; 1024];
    loop {
        let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        let rc =
            unsafe { libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr(), buf.len(), &mut result) };
        if rc == libc::ERANGE && buf.len() < 1024 * 1024 {
            let len = (buf.len() * 2).min(1024 * 1024);
            buf.resize(len, 0);
            continue;
        }
        if rc != 0 || result.is_null() {
            return uid.to_string();
        }
        // SAFETY: `result` is non-null, so `pw_name` points into the live `buf`.
        let name = unsafe { std::ffi::CStr::from_ptr(pwd.pw_name) };
        return name.to_string_lossy().into_owned();
    }
}

fn resolve_group(gid: u32) -> String {
    let mut buf: Vec<libc::c_char> = vec![0; 1024];
    loop {
        let mut group: libc::group = unsafe { std::mem::zeroed() };
        let mut result: *mut libc::group = std::ptr::null_mut();
        let rc =
            unsafe { libc::getgrgid_r(gid, &mut group, buf.as_mut_ptr(), buf.len(), &mut result) };
        if rc == libc::ERANGE && buf.len() < 1024 * 1024 {
            let len = (buf.len() * 2).min(1024 * 1024);
            buf.resize(len, 0);
            continue;
        }
        if rc != 0 || result.is_null() {
            return gid.to_string();
        }
        // SAFETY: `result` is non-null, so `gr_name` points into the live `buf`.
        let name = unsafe { std::ffi::CStr::from_ptr(group.gr_name) };
        return name.to_string_lossy().into_owned();
    }
}

#[cfg(test)]
mod tests {
    use super::{Cell, TableFormatter, escape_display, push_truncated, push_truncated_git};
    use std::borrow::Cow;
    use unicode_width::UnicodeWidthStr;

    fn strip_ansi(input: &str) -> String {
        let mut out = String::new();
        let mut chars = input.chars();
        while let Some(c) = chars.next() {
            if c != '\u{1b}' {
                out.push(c);
                continue;
            }
            if chars.next() == Some('[') {
                for c in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            }
        }
        out
    }

    #[test]
    fn visible_width_ignores_ansi() {
        assert_eq!(TableFormatter::visible_width("abc"), 3);
        assert_eq!(TableFormatter::visible_width("\u{1b}[31mabc\u{1b}[0m"), 3);
    }

    #[test]
    fn truncate_cell_clips_and_keeps_short() {
        assert_eq!(TableFormatter::truncate_cell("abcdef", 4), "abc…");
        assert_eq!(
            TableFormatter::visible_width(&TableFormatter::truncate_cell("abcdef", 4)),
            4
        );
        assert_eq!(TableFormatter::truncate_cell("abc", 5), "abc");
    }

    #[test]
    fn shrink_to_budget_trims_widest() {
        let mut widths = [10, 3, 2];
        TableFormatter::shrink_to_budget(&mut widths, 10);
        assert_eq!(widths, [5, 3, 2]);
    }

    #[test]
    fn format_timestamp_reuses_same_minute() {
        let mut formatter =
            TableFormatter::new(false, [super::super::column_config::ColumnKey::Name; 6], 0);
        let first = formatter.format_timestamp(1_700_000_000).to_string();
        assert_eq!(first, formatter.format_timestamp(1_700_000_000));
        assert_eq!(first, formatter.format_timestamp(1_700_000_030));
        assert_eq!(formatter.format_timestamp(0), "-");
    }

    #[test]
    fn permission_cells_are_octal_digits() {
        let cell = Cell::Permissions(0o040755);
        assert_eq!(cell.text(false), "d755");
        assert_eq!(
            cell.text(true),
            "\u{1b}[34md\u{1b}[0m\u{1b}[36m7\u{1b}[0m\u{1b}[33m5\u{1b}[0m\u{1b}[31m5\u{1b}[0m"
        );
        assert_eq!(Cell::Permissions(0o120777).text(false), "l777");
        assert_eq!(Cell::Permissions(0o100644).text(false), "-644");
        assert_eq!(
            Cell::Permissions(0o100754).text(true),
            "\u{1b}[90m-\u{1b}[0m\u{1b}[36m7\u{1b}[0m\u{1b}[33m5\u{1b}[0m\u{1b}[31m4\u{1b}[0m"
        );
    }

    #[test]
    fn git_status_columns_render_right_of_the_name() {
        use crate::git::{GitChange, GitStatus};
        let cell = Cell::Name {
            tree_prefix: None,
            icon: None,
            name: Cow::Borrowed("a"),
            is_dir: false,
            codes: None,
            git: Some(GitStatus {
                untracked: true,
                tracked: Some(GitChange::Modified),
            }),
            target: None,
        };
        let untracked = crate::icons::git_untracked_icon();
        let modified = crate::icons::git_change_icon(GitChange::Modified);
        assert_eq!(cell.text(false), format!("a {modified} {untracked}"));
        assert_eq!(
            cell.text(true),
            format!("a \u{1b}[33m{modified}\u{1b}[0m \u{1b}[35m{untracked}\u{1b}[0m")
        );
    }

    #[test]
    fn git_columns_stay_aligned_and_right_of_items() {
        use crate::entry::{Entry, EntryMetadata};
        use crate::formatter::column_config::ColumnKey;
        use crate::git::GitStatus;

        let entry = |name: &str, git_status| Entry {
            name: name.into(),
            metadata: EntryMetadata::default(),
            git_status,
            tree_prefix: None,
        };
        let mut formatter = TableFormatter::new(true, [ColumnKey::Name; 6], 1);
        let output = formatter.format(&[
            entry(
                "a",
                Some(GitStatus {
                    untracked: true,
                    tracked: None,
                }),
            ),
            entry("longname", Some(GitStatus::default())),
        ]);
        let plain = strip_ansi(&output);
        let file_icon = crate::icons::get_icon_as(std::path::Path::new("a"), false);
        let untracked = crate::icons::git_untracked_icon();
        let lines: Vec<&str> = plain.lines().filter(|l| l.contains(file_icon)).collect();
        assert_eq!(lines.len(), 2);
        let column = |line: &str| line[..line.find(file_icon).unwrap()].chars().count();
        assert_eq!(column(lines[0]), column(lines[1]));
        fn name_cell(line: &str) -> &str {
            line.split(" │").next().unwrap()
        }
        assert!(
            name_cell(lines[0]).starts_with(&format!("│ {file_icon} a")),
            "{plain}"
        );
        assert!(
            name_cell(lines[0]).ends_with(&format!(" {untracked}")),
            "{plain}"
        );
        assert!(
            name_cell(lines[1]).starts_with(&format!("│ {file_icon} longname")),
            "{plain}"
        );
    }

    #[test]
    fn git_icon_alignment_ignores_escapes_in_names() {
        use crate::entry::{Entry, EntryMetadata};
        use crate::formatter::column_config::ColumnKey;
        use crate::git::{GitChange, GitStatus};

        let entry = |name: &str| Entry {
            name: name.into(),
            metadata: EntryMetadata::default(),
            git_status: Some(GitStatus {
                untracked: false,
                tracked: Some(GitChange::Modified),
            }),
            tree_prefix: None,
        };
        let mut formatter = TableFormatter::new(true, [ColumnKey::Name; 6], 1);
        let output = formatter.format(&[entry("longname"), entry("a\u{1b}[31mb")]);
        let widths: Vec<usize> = output.lines().map(TableFormatter::visible_width).collect();
        assert!(
            widths.windows(2).all(|pair| pair[0] == pair[1]),
            "{output:?}"
        );
    }

    #[test]
    fn tree_lines_put_git_columns_after_name() {
        use crate::entry::{Entry, EntryMetadata};
        use crate::formatter::column_config::ColumnKey;
        use crate::git::GitStatus;

        let entry = Entry {
            name: "a".into(),
            metadata: EntryMetadata::default(),
            git_status: Some(GitStatus {
                untracked: true,
                tracked: None,
            }),
            tree_prefix: Some("├── ".into()),
        };
        let mut formatter = TableFormatter::new(true, [ColumnKey::Name; 6], 1);
        let output = formatter.format_tree(&[entry]);
        let untracked = crate::icons::git_untracked_icon();
        let file_icon = crate::icons::get_icon_as(std::path::Path::new("a"), false);
        assert_eq!(
            strip_ansi(&output),
            format!("├── {file_icon} a {untracked}\n")
        );
    }

    #[test]
    fn truncated_cells_match_truncate_cell() {
        let name = Cell::Name {
            tree_prefix: None,
            icon: Some((Some("36"), "\u{f07b}")),
            name: Cow::Borrowed("日本語filename"),
            is_dir: true,
            codes: Some("34;1"),
            git: None,
            target: Some(Cow::Borrowed("somewhere")),
        };
        for cell in [&name, &Cell::Permissions(0o100644)] {
            for colour in [false, true] {
                let text = cell.text(colour);
                let width = cell.width(colour);
                for max in 0..width {
                    let mut out = String::new();
                    let truncated_width = push_truncated(&mut out, cell, colour, max);
                    assert_eq!(out, TableFormatter::truncate_cell(&text, max));
                    assert_eq!(truncated_width, TableFormatter::visible_width(&out));
                }
            }
        }
        assert_eq!(name.width(true), name.text(false).width());
    }

    #[test]
    fn truncated_name_keeps_right_aligned_git_indicators() {
        use crate::git::{GitChange, GitStatus};
        let icon = crate::icons::get_icon_as(std::path::Path::new("x"), false);
        let cell = Cell::Name {
            tree_prefix: None,
            icon: Some((Some("36"), icon)),
            name: Cow::Borrowed("longfilename_modified_0123456789.txt"),
            is_dir: false,
            codes: None,
            git: Some(GitStatus {
                untracked: true,
                tracked: Some(GitChange::Modified),
            }),
            target: None,
        };
        let modified = crate::icons::git_change_icon(GitChange::Modified);
        let untracked = crate::icons::git_untracked_icon();
        let suffix = format!(" {modified} {untracked}");
        let suffix_width = TableFormatter::visible_width(&suffix);
        let width = suffix_width + 8;
        let mut out = String::new();
        assert!(push_truncated_git(&mut out, &cell, false, width));
        assert!(out.ends_with(&suffix), "{out:?}");
        assert!(
            out[..out.len() - suffix.len()].ends_with('…'),
            "{out:?}"
        );
        assert!(TableFormatter::visible_width(&out) <= width, "{out:?}");

        let mut fallback = String::new();
        assert!(!push_truncated_git(
            &mut fallback,
            &cell,
            false,
            suffix_width
        ));
        assert!(fallback.is_empty());
    }

    #[test]
    fn control_characters_are_escaped_in_names_and_targets() {
        use crate::entry::{Entry, EntryMetadata};
        use crate::formatter::column_config::ColumnKey;

        assert!(matches!(
            escape_display(Cow::Borrowed("日本語 name")),
            Cow::Borrowed(_)
        ));
        assert_eq!(
            escape_display(Cow::Borrowed("a\nb\tc\r\u{7f}\u{1b}")).as_ref(),
            "a\\nb\\tc\\r\\x{7f}\\x{1b}"
        );

        let entry = Entry {
            name: "a\nb\tc\u{1b}[31md".into(),
            metadata: EntryMetadata {
                link_target: Some("tar\u{1b}[31mget\n".into()),
                ..EntryMetadata::default()
            },
            git_status: None,
            tree_prefix: Some("├── ".into()),
        };
        let expected_name = "a\\nb\\tc\\x{1b}[31md";
        let expected_target = "tar\\x{1b}[31mget\\n";
        let mut formatter = TableFormatter::new(false, [ColumnKey::Name; 6], 1);

        let tree = strip_ansi(&formatter.format_tree(&[entry.clone()]));
        assert_eq!(tree, format!("├── {expected_name} -> {expected_target}\n"));

        let table = strip_ansi(&formatter.format(&[entry]));
        assert!(table.contains(&format!("{expected_name} -> {expected_target}")));
        assert_eq!(table.lines().count(), 5);
    }
}
