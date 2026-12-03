use crate::entry::Entry;
use crate::utils::color::{FileKind, colorize_file_name_as};
use crate::utils::icons::{format_with_icon_as, get_icon_as};
use std::path::Path;

pub mod column_config;
mod table;

pub use table::TableFormatter;

pub(crate) fn render_entry_name(entry: &Entry, show_icons: bool) -> String {
    let name = entry.name.to_string_lossy();
    let path = Path::new(&*name);
    let kind = FileKind::of_entry(&entry.metadata);
    let target = entry.metadata.link_target.as_deref();
    if crate::utils::color::is_no_color() {
        let is_dir = kind == FileKind::Directory;
        let icon = show_icons.then(|| get_icon_as(path, is_dir));
        let mut rendered = String::with_capacity(
            name.len()
                + usize::from(is_dir)
                + icon.map_or(0, |i| i.len() + 1)
                + target.map_or(0, |target| target.len() + 4),
        );
        if let Some(icon) = icon {
            rendered.push_str(icon);
            rendered.push(' ');
        }
        rendered.push_str(&name);
        if is_dir {
            rendered.push('/');
        }
        if let Some(target) = target {
            rendered.push_str(" -> ");
            rendered.push_str(target);
        }
        return rendered;
    }
    let name = colorize_file_name_as(path, kind).to_string();
    let mut name = format_with_icon_as(path, kind, name, show_icons);
    if let Some(target) = target {
        name.push_str(" -> ");
        name.push_str(target);
    }
    name
}
