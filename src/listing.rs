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
    let path = Path::new(directory);
    let git = if args.show_icons && args.show_git {
        git::Repo::load(listing_context(directory))
    } else {
        None
    };
    let entries = if args.tree {
        collect_tree(path, args, git.as_ref())?
    } else {
        let mut entries = collect_entries(path, args)?;
        if let Some((repo, prefix)) = &git {
            attach_git(&mut entries, repo, prefix);
        }
        sort_entries(&mut entries, sort_options(args));
        entries
    };

    let column_count = if args.show_hidden {
        DEFAULT_COLUMNS.len()
    } else {
        4
    };
    let mut formatter = TableFormatter::new(args.show_icons, DEFAULT_COLUMNS, column_count);
    let mut output = if args.tree {
        formatter.format_tree(&entries)
    } else {
        formatter.format(&entries)
    };
    if !output.is_empty() {
        if !args.tree {
            output.push('\n');
        }
        std::io::stdout().lock().write_all(output.as_bytes())?;
    }

    Ok(())
}

fn sort_options(args: &Args) -> SortOptions {
    SortOptions {
        dirs_first: args.sort_dirs_first,
        case_sensitive: args.sort_case_sensitive,
        natural: args.sort_natural,
    }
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

fn collect_tree(
    directory: &Path,
    args: &Args,
    git: Option<&(git::Repo, Vec<u8>)>,
) -> Result<Vec<Entry>> {
    let metadata = directory.symlink_metadata().ok();
    if metadata.as_ref().is_some_and(|metadata| !metadata.is_dir()) {
        let mut entries = collect_entries(directory, args)?;
        if let Some((repo, prefix)) = git {
            attach_git(&mut entries, repo, prefix);
        }
        return Ok(entries);
    }

    let mut entries = Vec::new();
    if let Some(metadata) = metadata {
        let mut root = Entry {
            name: directory.as_os_str().to_owned(),
            metadata: metadata::from_metadata(&metadata),
            git_status: None,
            tree_prefix: None,
        };
        if let Some((repo, prefix)) = git {
            root.git_status = Some(repo.status_at(prefix).unwrap_or_default());
        }
        entries.push(root);
    }

    let mut ancestors = Vec::new();
    let git = git.map(|(repo, prefix)| (repo, prefix.as_slice()));
    collect_tree_dir(directory, args, git, 1, &mut ancestors, &mut entries)?;
    Ok(entries)
}

fn collect_tree_dir(
    directory: &Path,
    args: &Args,
    git: Option<(&git::Repo, &[u8])>,
    depth: usize,
    ancestors: &mut Vec<bool>,
    out: &mut Vec<Entry>,
) -> Result<()> {
    let mut entries = collect_entries(directory, args)?;
    sort_entries(&mut entries, sort_options(args));
    if let Some((repo, prefix)) = git {
        attach_git(&mut entries, repo, prefix);
    }

    let count = entries.len();
    let can_descend = args.tree_depth.is_none_or(|max| depth < max);
    for (idx, mut entry) in entries.into_iter().enumerate() {
        let last = idx + 1 == count;
        let mut prefix = String::new();
        for &more in ancestors.iter() {
            prefix.push_str(if more { "│   " } else { "    " });
        }
        prefix.push_str(if last { "└── " } else { "├── " });
        entry.tree_prefix = Some(prefix.into_boxed_str());
        let is_dir = entry.metadata.is_dir && !entry.metadata.is_symlink;
        let name = entry.name.clone();
        out.push(entry);

        if is_dir && can_descend {
            let child = directory.join(&name);
            ancestors.push(!last);
            match git {
                Some((repo, parent_prefix)) => {
                    let child_prefix = join_rel(parent_prefix, &name);
                    collect_tree_dir(
                        &child,
                        args,
                        Some((repo, &child_prefix)),
                        depth + 1,
                        ancestors,
                        out,
                    )?;
                }
                None => {
                    collect_tree_dir(&child, args, None, depth + 1, ancestors, out)?;
                }
            }
            ancestors.pop();
        }
    }
    Ok(())
}

fn attach_git(entries: &mut [Entry], repo: &git::Repo, prefix: &[u8]) {
    for entry in entries {
        let path = join_rel(prefix, &entry.name);
        entry.git_status = Some(repo.status_at(&path).unwrap_or_default());
    }
}

fn join_rel(prefix: &[u8], name: &OsStr) -> Vec<u8> {
    let name = name.as_bytes();
    let mut out = Vec::with_capacity(prefix.len() + name.len() + 1);
    if !prefix.is_empty() {
        out.extend_from_slice(prefix);
        out.push(b'/');
    }
    out.extend_from_slice(name);
    out
}

fn collect_entries(path: &Path, args: &Args) -> Result<Vec<Entry>> {
    if let Some(metadata) = path
        .symlink_metadata()
        .ok()
        .filter(|metadata| !metadata.is_dir())
    {
        let name = path
            .file_name()
            .map(OsString::from)
            .unwrap_or_else(|| OsString::from(path.as_os_str()));
        let mut metadata = metadata::from_metadata(&metadata);
        if args.show_hidden && metadata.is_symlink {
            metadata.link_target = read_link_target(path);
        }
        return Ok(vec![Entry {
            name,
            metadata,
            git_status: None,
            tree_prefix: None,
        }]);
    }

    let dir = lister::read_dir(path, args.show_hidden)?;

    let metadata = if dir.names.len() < PARALLEL_THRESHOLD {
        sequential_metadata(&dir, path, args.show_hidden)
    } else {
        parallel_metadata(&dir, path, args.show_hidden)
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
                tree_prefix: None,
            })
        })
        .collect())
}

fn sequential_metadata(
    dir: &Dir,
    directory: &Path,
    show_link_target: bool,
) -> Vec<Option<EntryMetadata>> {
    dir.names
        .iter()
        .map(|name| entry_metadata(dir, name, directory, show_link_target))
        .collect()
}

fn parallel_metadata(
    dir: &Dir,
    directory: &Path,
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
    directory: &Path,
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
        metadata.link_target = read_link_target(&directory.join(name));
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
            tree: false,
            tree_depth: None,
        }
    }

    #[test]
    fn lists_file_with_metadata() {
        let dir = std::env::temp_dir().join(format!("rls-listing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("file.txt"), "hello").unwrap();

        let args = args_for(&dir);
        let entries = collect_entries(&dir, &args).unwrap();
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
        let names: Vec<String> = collect_entries(&dir, &args)
            .unwrap()
            .into_iter()
            .map(|entry| entry.name.to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["visible"]);

        args.show_hidden = true;
        let mut names: Vec<String> = collect_entries(&dir, &args)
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
        let entries = collect_entries(&dir, &args).unwrap();
        assert_eq!(entries.len(), PARALLEL_THRESHOLD + 1);
        assert!(entries.iter().all(|entry| !entry.name.is_empty()));

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn tree_walks_directories_and_respects_depth() {
        let dir = std::env::temp_dir().join(format!("rls-tree-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("alpha/nested")).unwrap();
        fs::write(dir.join("alpha/nested/deep.txt"), "").unwrap();
        fs::write(dir.join("alpha/child.txt"), "").unwrap();
        fs::write(dir.join("beta.txt"), "").unwrap();

        let mut args = args_for(&dir);
        args.tree = true;
        args.sort_dirs_first = true;
        let rows = |args: &Args| -> Vec<(String, String)> {
            collect_tree(&dir, args, None)
                .unwrap()
                .into_iter()
                .map(|entry| {
                    (
                        entry.name.to_string_lossy().into_owned(),
                        entry.tree_prefix.unwrap_or_default().into_string(),
                    )
                })
                .collect()
        };

        let root = (dir.to_string_lossy().into_owned(), String::new());
        assert_eq!(
            rows(&args),
            [
                root.clone(),
                ("alpha".into(), "├── ".into()),
                ("nested".into(), "│   ├── ".into()),
                ("deep.txt".into(), "│   │   └── ".into()),
                ("child.txt".into(), "│   └── ".into()),
                ("beta.txt".into(), "└── ".into()),
            ]
        );

        args.tree_depth = Some(1);
        assert_eq!(
            rows(&args),
            [
                root.clone(),
                ("alpha".into(), "├── ".into()),
                ("beta.txt".into(), "└── ".into()),
            ]
        );

        args.tree_depth = Some(2);
        assert_eq!(
            rows(&args),
            [
                root,
                ("alpha".into(), "├── ".into()),
                ("nested".into(), "│   ├── ".into()),
                ("child.txt".into(), "│   └── ".into()),
                ("beta.txt".into(), "└── ".into()),
            ]
        );

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn tree_git_statuses_cover_root_and_children() {
        use crate::git::{GitChange, GitStatus};

        let dir = std::env::temp_dir().join(format!("rls-tree-git-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::create_dir_all(dir.join("untracked")).unwrap();
        fs::write(dir.join("tracked.txt"), "").unwrap();
        fs::write(dir.join("sub/changed.txt"), "").unwrap();
        fs::write(dir.join("untracked/child.txt"), "").unwrap();

        let mut args = args_for(&dir);
        args.tree = true;
        args.sort_dirs_first = true;
        let repo = git::Repo::from_porcelain(
            b" M tracked.txt\0 M sub/changed.txt\0?? untracked/\0",
        );
        let entries = collect_tree(&dir, &args, Some(&(repo, Vec::new()))).unwrap();
        let status = |name: &str| {
            entries
                .iter()
                .find(|entry| entry.name.to_string_lossy() == name)
                .unwrap()
                .git_status
        };
        let modified = Some(GitStatus {
            untracked: false,
            tracked: Some(GitChange::Modified),
        });
        let untracked = Some(GitStatus {
            untracked: true,
            tracked: None,
        });
        let root = Some(GitStatus {
            untracked: true,
            tracked: Some(GitChange::Modified),
        });
        assert_eq!(entries[0].git_status, root);
        assert_eq!(status("tracked.txt"), modified);
        assert_eq!(status("sub"), modified);
        assert_eq!(status("changed.txt"), modified);
        assert_eq!(status("untracked"), untracked);
        assert_eq!(status("child.txt"), untracked);

        fs::remove_dir_all(&dir).unwrap();
    }
}
