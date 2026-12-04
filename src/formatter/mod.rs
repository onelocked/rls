use crate::entry::Entry;
use crate::utils::color::{self, FileKind, PALETTE, RESET};
use crate::utils::icons::get_icon_as;
use std::path::Path;

pub mod column_config;
mod table;

pub use table::TableFormatter;

pub(crate) fn render_entry_name(entry: &Entry, show_icons: bool) -> String {
    let name = entry.name.to_string_lossy();
    let path = Path::new(&*name);
    let kind = FileKind::of_entry(&entry.metadata);
    let is_dir = kind == FileKind::Directory;
    let icon = show_icons.then(|| get_icon_as(path, is_dir));
    let target = entry.metadata.link_target.as_deref();
    let styles = usize::from(icon.is_some()) + 1;
    let mut rendered = String::with_capacity(
        name.len()
            + usize::from(is_dir)
            + icon.map_or(0, |i| i.len() + 1)
            + styles * (RESET.len() + 8)
            + target.map_or(0, |target| target.len() + 4),
    );
    if let Some(icon) = icon {
        // A symlink's icon takes only the link colour, unlike other icons, which follow the name style.
        let codes = if kind == FileKind::Symlink {
            Some(PALETTE.symlink_icon)
        } else {
            kind.style()
        };
        color::push_painted(&mut rendered, codes, icon);
        rendered.push(' ');
    }
    let styled = color::push_style(&mut rendered, kind.style());
    rendered.push_str(&name);
    if is_dir {
        rendered.push('/');
    }
    if styled {
        rendered.push_str(RESET);
    }
    if let Some(target) = target {
        rendered.push_str(" -> ");
        rendered.push_str(target);
    }
    rendered
}
