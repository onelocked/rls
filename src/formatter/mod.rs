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
    let target = entry.metadata.link_target.as_deref();
    if crate::theme::is_no_color() {
        let is_dir = kind == FileKind::Directory;
        let icon = show_icons.then(|| get_icon_as(path, is_dir));
        let mut name = String::with_capacity(
            entry.name.len()
                + usize::from(is_dir)
                + icon.map_or(0, |i| i.len() + 1)
                + target.map_or(0, |target| target.len() + 4),
        );
        if let Some(icon) = icon {
            name.push_str(icon);
            name.push(' ');
        }
        name.push_str(&entry.name);
        if is_dir {
            name.push('/');
        }
        if let Some(target) = target {
            name.push_str(" -> ");
            name.push_str(target);
        }
        return name;
    }
    let name = colorize_file_name_as(path, kind).to_string();
    let mut name = format_with_icon_as(path, kind, name, show_icons);
    if let Some(target) = target {
        name.push_str(" -> ");
        name.push_str(target);
    }
    name
}
