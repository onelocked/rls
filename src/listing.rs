use crate::args::Args;
use crate::entry::{Entry, EntryMetadata};
use crate::formatter::{TableFormatter, column_config::ColumnKey};
use crate::git;
use crate::lister::{self, Dir};
use crate::metadata;
use crate::sorter::{SortOptions, sort_entries};
use std::ffi::{OsStr, OsString};
use std::io::{Result, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

const PARALLEL_THRESHOLD: usize = 256;
const MAX_THREADS: usize = 8;

const DEFAULT_COLUMNS: [ColumnKey; 6] = [
    ColumnKey::Name,
    ColumnKey::Modified,
    ColumnKey::Size,
    ColumnKey::Permissions,
    ColumnKey::User,
    ColumnKey::Group,
];

pub fn list_directory(directory: &str, args: &Args) -> Result<()> {
    let mut entries = collect_entries(directory, args)?;
    if args.show_icons && args.show_git && !entries.is_empty() {
        if let Some(statuses) = git::statuses_for(listing_context(directory)) {
            for entry in &mut entries {
                entry.git_status = statuses.get(&entry.name);
            }
        }
    }

    sort_entries(
        &mut entries,
        SortOptions {
            dirs_first: args.sort_dirs_first,
            case_sensitive: args.sort_case_sensitive,
            natural: args.sort_natural,
        },
    );

    let column_count = if args.show_hidden {
        DEFAULT_COLUMNS.len()
    } else {
        4
    };
    let mut formatter = TableFormatter::new(args.show_icons, DEFAULT_COLUMNS, column_count);
    let mut output = formatter.format(&entries);
    if !output.is_empty() {
        output.push('\n');
        std::io::stdout().lock().write_all(output.as_bytes())?;
    }

    Ok(())
}

fn listing_context(directory: &str) -> &Path {
    let path = Path::new(directory);
    if path
        .symlink_metadata()
        .is_ok_and(|metadata| !metadata.is_dir())
    {
        path.parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    } else {
        path
    }
}

fn collect_entries(directory: &str, args: &Args) -> Result<Vec<Entry>> {
    let path = Path::new(directory);

    if let Some(metadata) = path
        .symlink_metadata()
        .ok()
        .filter(|metadata| !metadata.is_dir())
    {
        let name = path
            .file_name()
            .map(OsString::from)
            .unwrap_or_else(|| OsString::from(directory));
        let mut metadata = metadata::from_metadata(&metadata);
        if args.show_hidden && metadata.is_symlink {
            metadata.link_target = read_link_target(path);
        }
        return Ok(vec![Entry {
            name,
            metadata,
            git_status: None,
        }]);
    }

    let dir = lister::read_dir(directory, args.show_hidden)?;

    let metadata = if dir.names.len() < PARALLEL_THRESHOLD {
        sequential_metadata(&dir, directory, args.show_hidden)
    } else {
        parallel_metadata(&dir, directory, args.show_hidden)
    };

    Ok(dir
        .names
        .into_iter()
        .zip(metadata)
        .filter_map(|(name, metadata)| {
            metadata.map(|metadata| Entry {
                name,
                metadata,
                git_status: None,
            })
        })
        .collect())
}

fn sequential_metadata(
    dir: &Dir,
    directory: &str,
    show_link_target: bool,
) -> Vec<Option<EntryMetadata>> {
    dir.names
        .iter()
        .map(|name| entry_metadata(dir, name, directory, show_link_target))
        .collect()
}

fn parallel_metadata(
    dir: &Dir,
    directory: &str,
    show_link_target: bool,
) -> Vec<Option<EntryMetadata>> {
    let threads = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1)
        .min(MAX_THREADS);
    if threads == 1 {
        return sequential_metadata(dir, directory, show_link_target);
    }
    let chunk = dir.names.len().div_ceil(threads);
    let mut metadata: Vec<Option<EntryMetadata>> = vec![None; dir.names.len()];

    std::thread::scope(|scope| {
        for (slots, names) in metadata.chunks_mut(chunk).zip(dir.names.chunks(chunk)) {
            scope.spawn(move || {
                for (slot, name) in slots.iter_mut().zip(names) {
                    *slot = entry_metadata(dir, name, directory, show_link_target);
                }
            });
        }
    });

    metadata
}

fn entry_metadata(
    dir: &Dir,
    name: &OsStr,
    directory: &str,
    show_link_target: bool,
) -> Option<EntryMetadata> {
    let bytes = name.as_bytes();
    // Directory entry names are at most 255 bytes and never contain NUL.
    let mut path = [0u8; 256];
    path[..bytes.len()].copy_from_slice(bytes);
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `path` is NUL-terminated and `stat` is writable for the size of a `stat`.
    let rc = unsafe {
        libc::fstatat(
            dir.file.as_raw_fd(),
            path.as_ptr().cast(),
            &mut stat,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if rc != 0 {
        return None;
    }
    let mut metadata = metadata::from_stat(&stat);
    if show_link_target && metadata.is_symlink {
        metadata.link_target = read_link_target(&Path::new(directory).join(name));
    }
    Some(metadata)
}

fn read_link_target(path: &Path) -> Option<Box<str>> {
    std::fs::read_link(path)
        .ok()
        .map(|target| target.to_string_lossy().into_owned().into_boxed_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn args_for(directory: &std::path::Path) -> Args {
        Args {
            directories: vec![directory.to_string_lossy().into_owned()],
            show_icons: false,
            no_color: true,
            show_hidden: false,
            show_git: false,
            sort_dirs_first: false,
            sort_case_sensitive: true,
            sort_natural: true,
        }
    }

    #[test]
    fn lists_file_with_metadata() {
        let dir = std::env::temp_dir().join(format!("rls-listing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("file.txt"), "hello").unwrap();

        let args = args_for(&dir);
        let entries = collect_entries(&args.directories[0], &args).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name.to_str(), Some("file.txt"));
        assert_eq!(entries[0].metadata.size, 5);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hidden_files_are_excluded_by_default() {
        let dir = std::env::temp_dir().join(format!("rls-hidden-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("visible"), "").unwrap();
        fs::write(dir.join(".hidden"), "").unwrap();

        let mut args = args_for(&dir);
        let names: Vec<String> = collect_entries(&args.directories[0], &args)
            .unwrap()
            .into_iter()
            .map(|entry| entry.name.to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["visible"]);

        args.show_hidden = true;
        let mut names: Vec<String> = collect_entries(&args.directories[0], &args)
            .unwrap()
            .into_iter()
            .map(|entry| entry.name.to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, [".hidden", "visible"]);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn large_directories_stat_in_parallel() {
        let dir = std::env::temp_dir().join(format!("rls-listing-large-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for i in 0..PARALLEL_THRESHOLD + 1 {
            fs::write(dir.join(format!("f{i}")), "").unwrap();
        }

        let args = args_for(&dir);
        let entries = collect_entries(&args.directories[0], &args).unwrap();
        assert_eq!(entries.len(), PARALLEL_THRESHOLD + 1);
        assert!(entries.iter().all(|entry| !entry.name.is_empty()));

        fs::remove_dir_all(&dir).unwrap();
    }
}
