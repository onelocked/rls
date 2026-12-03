use crate::args::Args;
use crate::entry::{Entry, EntryMetadata};
use crate::formatter::{TableFormatter, column_config::ColumnKey};
use crate::lister;
use crate::sorter::{SortOptions, sort_entries};
use crate::utils::fs_metadata;
use std::fs::DirEntry;
use std::io::{Result, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

const PARALLEL_THRESHOLD: usize = 256;
const MAX_THREADS: usize = 8;

const DEFAULT_COLUMNS: [ColumnKey; 4] = [
    ColumnKey::Name,
    ColumnKey::Modified,
    ColumnKey::Size,
    ColumnKey::Permissions,
];

pub fn list_directory(directory: &str, args: &Args) -> Result<()> {
    let mut entries = collect_entries(directory, args)?;

    sort_entries(
        &mut entries,
        SortOptions {
            dirs_first: args.sort_dirs_first,
            case_sensitive: args.sort_case_sensitive,
            natural: args.sort_natural,
        },
    );

    let columns = [
        DEFAULT_COLUMNS[0].clone(),
        DEFAULT_COLUMNS[1].clone(),
        DEFAULT_COLUMNS[2].clone(),
        DEFAULT_COLUMNS[3].clone(),
        ColumnKey::User,
        ColumnKey::Group,
    ];
    let mut column_count = DEFAULT_COLUMNS.len();
    if args.show_hidden {
        column_count += 2;
    }
    let formatter = TableFormatter::new(args.show_icons, columns, column_count);
    let output = formatter.format(&entries);
    if !output.is_empty() {
        output.push('\n');
        std::io::stdout().lock().write_all(output.as_bytes())?;
    }

    Ok(())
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
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| directory.to_string());
        let mut metadata = fs_metadata::from_metadata(&metadata);
        if args.show_hidden && metadata.is_symlink {
            metadata.link_target = read_link_target(path);
        }
        return Ok(vec![Entry { name, metadata }]);
    }

    let entries = lister::read_dir(directory)?;

    let candidates: Vec<(String, DirEntry)> = entries
        .into_iter()
        .filter_map(|entry| candidate(entry, args.show_hidden))
        .collect();

    let metadata = if candidates.len() < PARALLEL_THRESHOLD {
        sequential_metadata(&candidates, args.show_hidden)
    } else {
        parallel_metadata(&candidates, args.show_hidden)
    };

    Ok(candidates
        .into_iter()
        .zip(metadata)
        .filter_map(|((name, _), metadata)| metadata.map(|metadata| Entry { name, metadata }))
        .collect())
}

fn candidate(entry: DirEntry, show_hidden: bool) -> Option<(String, DirEntry)> {
    let os_name = entry.file_name();
    let bytes = os_name.as_bytes();
    // read_dir never yields these; guard explicit walkers that might.
    if bytes == b"." || bytes == b".." {
        return None;
    }
    if !show_hidden && bytes.first() == Some(&b'.') {
        return None;
    }
    let name = os_name
        .into_string()
        .unwrap_or_else(|s| s.to_string_lossy().into_owned());
    Some((name, entry))
}

fn sequential_metadata(
    candidates: &[(String, DirEntry)],
    show_link_target: bool,
) -> Vec<Option<EntryMetadata>> {
    candidates
        .iter()
        .map(|(_, entry)| entry_metadata(entry, show_link_target))
        .collect()
}

fn parallel_metadata(
    candidates: &[(String, DirEntry)],
    show_link_target: bool,
) -> Vec<Option<EntryMetadata>> {
    let threads = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1)
        .min(MAX_THREADS);
    if threads == 1 {
        return sequential_metadata(candidates, show_link_target);
    }
    let chunk = candidates.len().div_ceil(threads);
    let mut metadata: Vec<Option<EntryMetadata>> = vec![None; candidates.len()];

    std::thread::scope(|scope| {
        for (slots, chunk) in metadata.chunks_mut(chunk).zip(candidates.chunks(chunk)) {
            scope.spawn(move || {
                for (slot, (_, entry)) in slots.iter_mut().zip(chunk) {
                    *slot = entry_metadata(entry, show_link_target);
                }
            });
        }
    });

    metadata
}

fn entry_metadata(entry: &DirEntry, show_link_target: bool) -> Option<EntryMetadata> {
    let metadata = entry.metadata().ok()?;
    let mut metadata = fs_metadata::from_metadata(&metadata);
    if show_link_target && metadata.is_symlink {
        metadata.link_target = read_link_target(&entry.path());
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
        assert_eq!(entries[0].name, "file.txt");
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
            .map(|entry| entry.name)
            .collect();
        assert_eq!(names, ["visible"]);

        args.show_hidden = true;
        let mut names: Vec<String> = collect_entries(&args.directories[0], &args)
            .unwrap()
            .into_iter()
            .map(|entry| entry.name)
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
