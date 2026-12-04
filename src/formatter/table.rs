use super::column_config::ColumnKey;
use super::render_entry_name;
use crate::entry::{Entry, EntryMetadata};
use crate::utils::color::{self, *};
use colored::*;
use std::borrow::Cow;
use std::cell::{Cell as MinuteCell, RefCell};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, SystemTime};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

static USER_CACHE: LazyLock<Mutex<HashMap<u32, Arc<str>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static GROUP_CACHE: LazyLock<Mutex<HashMap<u32, Arc<str>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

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
}

impl TableFormatter {
    pub fn new(show_icons: bool, columns: [ColumnKey; 6], column_count: usize) -> Self {
        Self {
            show_icons,
            columns,
            last_minute: MinuteCell::new(u64::MAX),
            last_text: RefCell::new(None),
            column_count,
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

    fn get_border_color() -> Color {
        Color::BrightBlack
    }

    fn get_header_color() -> Color {
        color::directory_color()
    }

    fn create_separator(widths: &[usize], border_color: &Color) -> String {
        let mut separator = String::new();
        separator.push('├');
        for (i, &width) in widths.iter().enumerate() {
            separator.push_str(&"─".repeat(width + Self::PADDING * 2));
            if i < widths.len() - 1 {
                separator.push('┼');
            }
        }
        separator.push('┤');
        separator.color(border_color.clone()).to_string()
    }

    fn push_header(
        headers: &[String],
        widths: &[usize],
        header_color: &Color,
        colored_pipe: &str,
        out: &mut String,
    ) {
        out.push_str(colored_pipe);
        for (width, title) in widths.iter().zip(headers.iter()) {
            let title = Self::truncate_cell(title, *width);
            out.push(' ');
            out.push_str(
                &format!("{:width$}", title, width = width)
                    .color(header_color.clone())
                    .bold()
                    .to_string(),
            );
            out.push(' ');
            out.push_str(colored_pipe);
        }
        out.push('\n');
    }

    fn create_top_border(widths: &[usize], border_color: &Color) -> String {
        let mut border = String::new();
        border.push('┌');
        for (i, &width) in widths.iter().enumerate() {
            border.push_str(&"─".repeat(width + Self::PADDING * 2));
            if i < widths.len() - 1 {
                border.push('┬');
            }
        }
        border.push('┐');
        border.color(border_color.clone()).to_string()
    }

    fn create_bottom_border(widths: &[usize], border_color: &Color) -> String {
        let mut border = String::new();
        border.push('└');
        for (i, &width) in widths.iter().enumerate() {
            border.push_str(&"─".repeat(width + Self::PADDING * 2));
            if i < widths.len() - 1 {
                border.push('┴');
            }
        }
        border.push('┘');
        border.color(border_color.clone()).to_string()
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

    fn render_column(&self, entry: &Entry, metadata: &EntryMetadata, column: &ColumnKey) -> String {
        match column {
            ColumnKey::Permissions => colorize_permissions(metadata.permissions),
            ColumnKey::Size => {
                if color::is_no_color() {
                    color::size_text(metadata.size)
                } else {
                    colorize_size(metadata.size).to_string()
                }
            }
            ColumnKey::Modified => self.format_timestamp(metadata.modified),
            ColumnKey::User => {
                if color::is_no_color() {
                    lookup_user(metadata.uid).to_string()
                } else {
                    colorize_user(&lookup_user(metadata.uid)).to_string()
                }
            }
            ColumnKey::Group => {
                if color::is_no_color() {
                    lookup_group(metadata.gid).to_string()
                } else {
                    colorize_group(&lookup_group(metadata.gid)).to_string()
                }
            }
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
        let text = if color::is_no_color() {
            color::date_text(&time)
        } else {
            colorize_date(&time).to_string()
        };
        self.last_minute.set(minute);
        *self.last_text.borrow_mut() = Some(text.clone());
        text
    }

    pub fn format(&self, files: &[Entry]) -> String {
        if files.is_empty() {
            return String::new();
        }

        let headers: Vec<String> = self.columns[..self.column_count]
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
            for (idx, column) in self.columns[..self.column_count].iter().enumerate() {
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

        let alignments: Vec<bool> = self.columns[..self.column_count]
            .iter()
            .map(ColumnKey::align_right)
            .collect();
        let border_color = Self::get_border_color();
        let header_color = Self::get_header_color();
        let colored_pipe = "│".color(border_color.clone()).to_string();

        let text_bytes: usize = rows
            .iter()
            .map(|cells| cells.iter().map(|cell| cell.text.len()).sum::<usize>())
            .sum();
        let row_overhead = self.column_count * (colored_pipe.len() + 2) + 1;
        let mut output = String::with_capacity(
            text_bytes + rows.len() * row_overhead + widths.iter().sum::<usize>() + 64,
        );
        output.push_str(&Self::create_top_border(&widths, &border_color));
        output.push('\n');
        Self::push_header(&headers, &widths, &header_color, &colored_pipe, &mut output);
        output.push_str(&Self::create_separator(&widths, &border_color));
        output.push('\n');

        for cells in rows {
            Self::create_row(&cells, &widths, &alignments, &colored_pipe, &mut output);
        }

        output.push_str(&Self::create_bottom_border(&widths, &border_color));
        output.push('\n');

        output
    }
}

fn lookup_user(uid: u32) -> Arc<str> {
    if let Ok(cache) = USER_CACHE.lock() {
        if let Some(cached) = cache.get(&uid) {
            return Arc::clone(cached);
        }
    }
    let name = resolve_user(uid);
    if let Ok(mut cache) = USER_CACHE.lock() {
        cache.insert(uid, Arc::clone(&name));
    }
    name
}

fn resolve_user(uid: u32) -> Arc<str> {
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
            return Arc::from(uid.to_string());
        }
        let name = unsafe { std::ffi::CStr::from_ptr(pwd.pw_name) };
        return Arc::from(name.to_string_lossy().into_owned());
    }
}

fn lookup_group(gid: u32) -> Arc<str> {
    if let Ok(cache) = GROUP_CACHE.lock() {
        if let Some(cached) = cache.get(&gid) {
            return Arc::clone(cached);
        }
    }
    let name = resolve_group(gid);
    if let Ok(mut cache) = GROUP_CACHE.lock() {
        cache.insert(gid, Arc::clone(&name));
    }
    name
}

fn resolve_group(gid: u32) -> Arc<str> {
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
            return Arc::from(gid.to_string());
        }
        let name = unsafe { std::ffi::CStr::from_ptr(group.gr_name) };
        return Arc::from(name.to_string_lossy().into_owned());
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
