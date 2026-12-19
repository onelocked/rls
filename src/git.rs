use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;

/// Tracked change kind, ordered lowest to highest priority for directory aggregation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GitChange {
    Renamed,
    Deleted,
    Added,
    Modified,
    Conflicted,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GitStatus {
    pub untracked: bool,
    pub tracked: Option<GitChange>,
}

impl GitStatus {
    fn merge(&mut self, other: Self) {
        self.untracked |= other.untracked;
        self.tracked = match (self.tracked, other.tracked) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
    }

    fn untracked() -> Self {
        Self {
            untracked: true,
            tracked: None,
        }
    }

    fn tracked(change: GitChange) -> Self {
        Self {
            untracked: false,
            tracked: Some(change),
        }
    }
}

/// Git status indexed by repository-relative path.
pub struct Repo {
    exact: HashMap<Vec<u8>, GitStatus>,
    dirs: HashMap<Vec<u8>, GitStatus>,
    untracked_dirs: HashSet<Vec<u8>>,
}

impl Repo {
    /// Loads the repository status and the listed directory's path relative to the root.
    /// Returns `None` when `directory` is not in a repository or git is unavailable.
    pub fn load(directory: &Path) -> Option<(Self, Vec<u8>)> {
        let abs = std::fs::canonicalize(directory).ok()?;
        let root = abs.ancestors().find(|dir| dir.join(".git").exists())?;
        let prefix = abs.strip_prefix(root).ok()?.as_os_str().as_bytes().to_vec();
        let mut command = Command::new("git");
        command
            .args(["-c", "core.fsmonitor=false"])
            .arg("--no-optional-locks")
            .arg("-C")
            .arg(root)
            .args(["status", "--porcelain=v1", "-z"]);
        for var in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
            "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            "GIT_COMMON_DIR",
            "GIT_NAMESPACE",
        ] {
            command.env_remove(var);
        }
        let output = command.output().ok()?;
        if !output.status.success() {
            return None;
        }
        Some((parse(&output.stdout, &prefix), prefix))
    }

    #[cfg(test)]
    pub(crate) fn from_porcelain(output: &[u8]) -> Self {
        parse(output, b"")
    }

    pub fn status_at(&self, path: &[u8]) -> Option<GitStatus> {
        let mut status = self.exact.get(path).copied();
        if let Some(&dir_status) = self.dirs.get(path) {
            status
                .get_or_insert_with(GitStatus::default)
                .merge(dir_status);
        }
        if self.has_untracked_ancestor(path) {
            status.get_or_insert_with(GitStatus::default).untracked = true;
        }
        status
    }

    fn has_untracked_ancestor(&self, path: &[u8]) -> bool {
        path.iter()
            .enumerate()
            .any(|(idx, &byte)| byte == b'/' && self.untracked_dirs.contains(&path[..idx]))
    }
}

fn parse(output: &[u8], prefix: &[u8]) -> Repo {
    let mut exact = HashMap::new();
    let mut dirs = HashMap::new();
    let mut untracked_dirs = HashSet::new();
    let mut records = output.split(|&b| b == 0);
    while let Some(record) = records.next() {
        if record.len() < 4 {
            continue;
        }
        let (x, y, raw_path) = (record[0], record[1], &record[3..]);
        // Rename and copy records carry the source path as a second record.
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            records.next();
        }
        let Some(status) = status_from_xy(x, y) else {
            continue;
        };
        let is_dir = raw_path.ends_with(b"/");
        let path = raw_path.strip_suffix(b"/").unwrap_or(raw_path);
        if path.is_empty() {
            continue;
        }
        if !prefix.is_empty() {
            let under_prefix =
                path.len() > prefix.len() && path.starts_with(prefix) && path[prefix.len()] == b'/';
            if path != prefix && !under_prefix {
                if is_dir
                    && status.untracked
                    && prefix.len() > path.len()
                    && prefix.starts_with(path)
                    && prefix[path.len()] == b'/'
                {
                    untracked_dirs.insert(path.to_vec());
                }
                continue;
            }
        }
        merge_into(&mut exact, path, status);
        merge_into(&mut dirs, prefix, status);
        if is_dir && status.untracked {
            untracked_dirs.insert(path.to_vec());
        }
        for (idx, &byte) in path.iter().enumerate() {
            if byte == b'/' && idx > 0 && idx >= prefix.len() {
                merge_into(&mut dirs, &path[..idx], status);
            }
        }
    }
    Repo {
        exact,
        dirs,
        untracked_dirs,
    }
}

fn merge_into(map: &mut HashMap<Vec<u8>, GitStatus>, path: &[u8], status: GitStatus) {
    if let Some(current) = map.get_mut(path) {
        current.merge(status);
    } else {
        map.insert(path.to_vec(), status);
    }
}

fn status_from_xy(x: u8, y: u8) -> Option<GitStatus> {
    let change = match (x, y) {
        (b'D', b'D')
        | (b'A', b'U')
        | (b'U', b'D')
        | (b'U', b'A')
        | (b'D', b'U')
        | (b'A', b'A')
        | (b'U', b'U') => GitChange::Conflicted,
        (b'?', b'?') => return Some(GitStatus::untracked()),
        (b'R', _) | (_, b'R') => GitChange::Renamed,
        (b'D', _) | (_, b'D') => GitChange::Deleted,
        (b'A', _) | (_, b'A') => GitChange::Added,
        (b'M', _) | (_, b'M') | (b'T', _) | (_, b'T') => GitChange::Modified,
        _ => return None,
    };
    Some(GitStatus::tracked(change))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(repo: &Repo, path: &str) -> Option<GitStatus> {
        repo.status_at(path.as_bytes())
    }

    #[test]
    fn parses_records_relative_to_repo_root() {
        let repo = parse(
            b" M src/main.rs\0?? src/new.rs\0R  src/renamed.rs\0src/old.rs\0",
            b"",
        );
        assert_eq!(
            get(&repo, "src/main.rs"),
            Some(GitStatus {
                untracked: false,
                tracked: Some(GitChange::Modified)
            })
        );
        assert_eq!(
            get(&repo, "src/new.rs"),
            Some(GitStatus {
                untracked: true,
                tracked: None
            })
        );
        assert_eq!(
            get(&repo, "src/renamed.rs"),
            Some(GitStatus {
                untracked: false,
                tracked: Some(GitChange::Renamed)
            })
        );
        assert_eq!(get(&repo, "src/other.rs"), None);
        assert_eq!(
            get(&repo, "src"),
            Some(GitStatus {
                untracked: true,
                tracked: Some(GitChange::Modified)
            })
        );
    }

    #[test]
    fn directories_aggregate_untracked_and_tracked_separately() {
        let repo = parse(b"?? pkg/a/x.rs\0 M pkg/a/y.rs\0UU pkg/b/c.rs\0", b"");
        assert_eq!(
            get(&repo, "pkg/a"),
            Some(GitStatus {
                untracked: true,
                tracked: Some(GitChange::Modified)
            })
        );
        assert_eq!(
            get(&repo, "pkg/b"),
            Some(GitStatus {
                untracked: false,
                tracked: Some(GitChange::Conflicted)
            })
        );
    }

    #[test]
    fn untracked_directory_marks_its_children() {
        let repo = parse(b"?? node_modules/\0", b"");
        assert_eq!(
            get(&repo, "node_modules"),
            Some(GitStatus {
                untracked: true,
                tracked: None
            })
        );
        assert_eq!(
            get(&repo, "node_modules/a.js"),
            Some(GitStatus {
                untracked: true,
                tracked: None
            })
        );
        assert_eq!(
            get(&repo, "node_modules/deep/a.js"),
            Some(GitStatus {
                untracked: true,
                tracked: None
            })
        );
    }

    #[test]
    fn nested_untracked_directory_marks_descendants() {
        let repo = parse(b"?? node_modules/\0", b"");
        assert_eq!(
            get(&repo, "node_modules/pkg/a.js"),
            Some(GitStatus {
                untracked: true,
                tracked: None
            })
        );
        assert_eq!(get(&repo, "node_modules2/a.js"), None);
    }

    #[test]
    fn root_aggregates_whole_repository() {
        let repo = parse(b" M src/main.rs\0?? new/\0", b"");
        assert_eq!(
            get(&repo, ""),
            Some(GitStatus {
                untracked: true,
                tracked: Some(GitChange::Modified)
            })
        );
        assert_eq!(get(&parse(b"", b""), ""), None);
    }

    #[test]
    fn exact_directory_record_merges_with_descendant_status() {
        let repo = parse(b"D  foo\0A  foo/bar\0", b"");
        assert_eq!(
            get(&repo, "foo"),
            Some(GitStatus {
                untracked: false,
                tracked: Some(GitChange::Added)
            })
        );
    }

    #[test]
    fn exact_entry_keeps_untracked_ancestor_status() {
        let repo = parse(b"?? node_modules/\0 M node_modules/a.js\0", b"");
        assert_eq!(
            get(&repo, "node_modules/a.js"),
            Some(GitStatus {
                untracked: true,
                tracked: Some(GitChange::Modified)
            })
        );
    }

    #[test]
    fn prefix_filter_drops_unrelated_paths() {
        let repo = parse(
            b" M src/main.rs\0?? src/new.rs\0 M other/lib.rs\0 M src2/x.rs\0?? outside/\0",
            b"src",
        );
        assert_eq!(
            get(&repo, "src/main.rs"),
            Some(GitStatus {
                untracked: false,
                tracked: Some(GitChange::Modified)
            })
        );
        assert_eq!(
            get(&repo, "src/new.rs"),
            Some(GitStatus {
                untracked: true,
                tracked: None
            })
        );
        assert_eq!(
            get(&repo, "src"),
            Some(GitStatus {
                untracked: true,
                tracked: Some(GitChange::Modified)
            })
        );
        assert_eq!(get(&repo, "src2/x.rs"), None);
        assert_eq!(get(&repo, "other/lib.rs"), None);
        assert_eq!(get(&repo, "outside/a"), None);
        assert_eq!(get(&repo, ""), None);
    }

    #[test]
    fn prefix_filter_keeps_untracked_directory_ancestors() {
        let repo = parse(b"?? a/b/\0", b"a/b/c");
        assert_eq!(get(&repo, "a/b"), None);
        assert_eq!(
            get(&repo, "a/b/c"),
            Some(GitStatus {
                untracked: true,
                tracked: None
            })
        );
        assert_eq!(
            get(&repo, "a/b/c/d.rs"),
            Some(GitStatus {
                untracked: true,
                tracked: None
            })
        );
    }

    #[test]
    fn rename_source_record_is_consumed_before_prefix_filtering() {
        let repo = parse(
            b"R  outside/new.rs\0 M src/old.rs\0 M src/main.rs\0",
            b"src",
        );
        assert_eq!(get(&repo, "src/old.rs"), None);
        assert_eq!(
            get(&repo, "src/main.rs"),
            Some(GitStatus {
                untracked: false,
                tracked: Some(GitChange::Modified)
            })
        );
    }
}
