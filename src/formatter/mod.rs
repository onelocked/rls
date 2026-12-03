use crate::entry::Entry;
use crate::utils::color::{colorize_file_name_as, FileKind};
use crate::utils::icons::{format_with_icon_as, get_icon_as};
use std::path::Path;

pub mod column_config;
mod table;

pub use table::TableFormatter;

/// Renders an entry's colored name and optional icon without touching the
/// filesystem, using the metadata collected while listing.
pub(crate) fn render_entry_name(entry: &Entry, show_icons: bool) -> String {
    let path = Path::new(&entry.name);
    let kind = FileKind::of_entry(path, &entry.metadata);
    if crate::theme::is_no_color() {
        let is_dir = kind == FileKind::Directory;
        let icon = show_icons.then(|| get_icon_as(path, is_dir));
        let mut name = String::with_capacity(
            entry.name.len() + usize::from(is_dir) + icon.map_or(0, |i| i.len() + 1),
        );
        if let Some(icon) = icon {
            name.push_str(icon);
            name.push(' ');
        }
        name.push_str(&entry.name);
        if is_dir {
            name.push('/');
        }
        return name;
    }
    let name = colorize_file_name_as(path, kind).to_string();
    format_with_icon_as(path, kind, name, show_icons)
}
