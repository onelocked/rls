use super::column_config::ColumnKey;
use super::render_entry_name;
use crate::entry::{Entry, EntryMetadata};
use crate::utils::color::{self, PALETTE, RESET, colorize_permissions, size_text};
use std::borrow::Cow;
use std::cell::{Cell as MinuteCell, RefCell};
use std::collections::HashMap;
use std::time::{Duration, SystemTime};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

struct Cell {
    text: String,
    width: usize,
}

pub struct TableFormatter {
    show_icons: bool,
    last_minute: MinuteCell<u64>,
    last_text: RefCell<Option<String>>,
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
            last_minute: MinuteCell::new(u64::MAX),
            last_text: RefCell::new(None),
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
            if c != '\u{1b}' {
                width += c.width().unwrap_or(0);
                continue;
            }
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' {
                            break;
                        }
                        if c == '\u{1b}' {
                            if chars.peek() == Some(&'\\') {
                                chars.next();
                            }
                            break;
                        }
                    }
                }
                _ => {}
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

    fn create_row(
        cells: &[Cell],
        widths: &[usize],
        align_right: &[bool],
        colored_pipe: &str,
        out: &mut String,
    ) {
        out.push_str(colored_pipe);
        for ((cell, &width), &right) in cells.iter().zip(widths.iter()).zip(align_right.iter()) {
            out.push(' ');
            let (text, text_width) = if cell.width > width {
                let truncated = Self::truncate_cell(&cell.text, width);
                let truncated_width = Self::visible_width(&truncated);
                (Cow::Owned(truncated), truncated_width)
            } else {
                (Cow::Borrowed(cell.text.as_str()), cell.width)
            };
            let padding = width.saturating_sub(text_width);
            if right {
                out.extend(std::iter::repeat_n(' ', padding));
                out.push_str(&text);
            } else {
                out.push_str(&text);
                out.extend(std::iter::repeat_n(' ', padding));
            }
            out.push(' ');
            out.push_str(colored_pipe);
        }
        out.push('\n');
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
                match chars.peek().copied() {
                    Some('[') => {
                        out.push(c);
                        out.push(chars.next().unwrap());
                        for c in chars.by_ref() {
                            out.push(c);
                            if ('\u{40}'..='\u{7e}').contains(&c) {
                                break;
                            }
                        }
                    }
                    Some(']') => {
                        chars.next();
                        while let Some(c) = chars.next() {
                            if c == '\u{7}' {
                                break;
                            }
                            if c == '\u{1b}' {
                                if chars.peek() == Some(&'\\') {
                                    chars.next();
                                }
                                break;
                            }
                        }
                    }
                    _ => {}
                }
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

    fn paint(codes: &'static str, text: &str) -> String {
        let mut out = String::with_capacity(text.len() + RESET.len() + 8);
        color::push_painted(&mut out, Some(codes), text);
        out
    }

    fn render_column(
        &mut self,
        entry: &Entry,
        metadata: &EntryMetadata,
        column: &ColumnKey,
    ) -> String {
        match column {
            ColumnKey::Permissions => colorize_permissions(metadata.permissions),
            ColumnKey::Size => Self::paint(PALETTE.size, &size_text(metadata.size)),
            ColumnKey::Modified => {
                Self::paint(PALETTE.date, &self.format_timestamp(metadata.modified))
            }
            ColumnKey::User => Self::paint(
                PALETTE.user,
                self.users
                    .entry(metadata.uid)
                    .or_insert_with(|| resolve_user(metadata.uid)),
            ),
            ColumnKey::Group => Self::paint(
                PALETTE.group,
                self.groups
                    .entry(metadata.gid)
                    .or_insert_with(|| resolve_group(metadata.gid)),
            ),
            ColumnKey::Name => render_entry_name(entry, self.show_icons),
        }
    }

    fn format_timestamp(&self, seconds: u64) -> String {
        if seconds == 0 {
            return "-".to_string();
        }
        let minute = seconds / 60;
        if self.last_minute.get() == minute {
            if let Some(text) = self.last_text.borrow().as_ref() {
                return text.clone();
            }
        }
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        let text = color::date_text(&time);
        self.last_minute.set(minute);
        *self.last_text.borrow_mut() = Some(text.clone());
        text
    }

    pub fn format(&mut self, files: &[Entry]) -> String {
        if files.is_empty() {
            return String::new();
        }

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
        let mut rows = Vec::with_capacity(files.len());

        for entry in files {
            let mut cells = Vec::with_capacity(self.column_count);
            for (idx, column) in columns.iter().enumerate() {
                let text = self.render_column(entry, &entry.metadata, column);
                let width = Self::visible_width(&text);
                if width > widths[idx] {
                    widths[idx] = width;
                }
                cells.push(Cell { text, width });
            }
            rows.push(cells);
        }

        if crate::utils::tty::stdout_is_terminal() {
            if let Some(term_width) = Self::terminal_width() {
                let overhead = self.column_count * (Self::PADDING * 2 + 1) + 1;
                Self::shrink_to_budget(&mut widths, term_width.saturating_sub(overhead));
            }
        }

        let alignments: Vec<bool> = columns.iter().map(ColumnKey::align_right).collect();
        let mut colored_pipe = String::new();
        color::push_painted(&mut colored_pipe, Some(PALETTE.border), "│");

        let text_bytes: usize = rows
            .iter()
            .map(|cells| cells.iter().map(|cell| cell.text.len()).sum::<usize>())
            .sum();
        let row_overhead = self.column_count * (colored_pipe.len() + 2) + 1;
        let mut output = String::with_capacity(
            text_bytes + rows.len() * row_overhead + widths.iter().sum::<usize>() + 64,
        );
        Self::push_border(&mut output, '┌', '┬', '┐', &widths);
        output.push('\n');
        Self::push_header(&headers, &widths, &colored_pipe, &mut output);
        Self::push_border(&mut output, '├', '┼', '┤', &widths);
        output.push('\n');

        for cells in rows {
            Self::create_row(&cells, &widths, &alignments, &colored_pipe, &mut output);
        }

        Self::push_border(&mut output, '└', '┴', '┘', &widths);
        output.push('\n');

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
    use super::TableFormatter;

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
        let formatter =
            TableFormatter::new(false, [super::super::column_config::ColumnKey::Name; 6], 0);
        let first = formatter.format_timestamp(1_700_000_000);
        assert_eq!(first, formatter.format_timestamp(1_700_000_000));
        assert_eq!(first, formatter.format_timestamp(1_700_000_030));
    }
}
