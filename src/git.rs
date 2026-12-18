use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;

/// Ordered from lowest to highest priority, so `max` picks what a directory shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GitStatus {
    Untracked,
    Renamed,
    Deleted,
    Added,
    Modified,
    Conflicted,
}

/// Git status of the entries in one listed directory, keyed by entry name.
pub struct Statuses {
    entries: HashMap<Vec<u8>, GitStatus>,
    whole_dir: Option<GitStatus>,
}

impl Statuses {
    pub fn get(&self, name: &OsStr) -> Option<GitStatus> {
        self.entries
            .get(name.as_bytes())
            .copied()
            .or(self.whole_dir)
    }
}

/// Reads the status of `directory`'s entries from the surrounding git worktree.
/// Returns `None` when `directory` is not in a repository or git is unavailable.
pub fn statuses_for(directory: &Path) -> Option<Statuses> {
    let abs = std::fs::canonicalize(directory).ok()?;
    let root = abs.ancestors().find(|dir| dir.join(".git").exists())?;
    let prefix = abs.strip_prefix(root).ok()?.as_os_str().as_bytes();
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
    output
        .status
        .success()
        .then(|| parse(&output.stdout, prefix))
}

fn parse(output: &[u8], prefix: &[u8]) -> Statuses {
    let mut entries = HashMap::new();
    let mut whole_dir = None;
    let mut records = output.split(|&b| b == 0);
    while let Some(record) = records.next() {
        if record.len() < 4 {
            continue;
        }
        let (x, y, path) = (record[0], record[1], &record[3..]);
        // Rename and copy records carry the source path as a second record.
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            records.next();
        }
        let Some(status) = status_from_xy(x, y) else {
            continue;
        };
        if let Some(dir) = path.strip_suffix(b"/")
            && (prefix == dir || (prefix.starts_with(dir) && prefix.get(dir.len()) == Some(&b'/')))
        {
            whole_dir = Some(whole_dir.map_or(status, |current: GitStatus| current.max(status)));
            continue;
        }
        let rel = if prefix.is_empty() {
            path
        } else {
            let Some(rest) = path.strip_prefix(prefix) else {
                continue;
            };
            let Some(rest) = rest.strip_prefix(b"/") else {
                continue;
            };
            rest
        };
        let rel = rel.strip_suffix(b"/").unwrap_or(rel);
        if rel.is_empty() {
            whole_dir = Some(whole_dir.map_or(status, |current: GitStatus| current.max(status)));
            continue;
        }
        let name = rel.split(|&b| b == b'/').next().unwrap();
        entries
            .entry(name.to_vec())
            .and_modify(|current: &mut GitStatus| *current = (*current).max(status))
            .or_insert(status);
    }
    Statuses { entries, whole_dir }
}

fn status_from_xy(x: u8, y: u8) -> Option<GitStatus> {
    use GitStatus::*;
    Some(match (x, y) {
        (b'D', b'D')
        | (b'A', b'U')
        | (b'U', b'D')
        | (b'U', b'A')
        | (b'D', b'U')
        | (b'A', b'A')
        | (b'U', b'U') => Conflicted,
        (b'?', b'?') => Untracked,
        (b'R', _) | (_, b'R') => Renamed,
        (b'D', _) | (_, b'D') => Deleted,
        (b'A', _) | (_, b'A') => Added,
        (b'M', _) | (_, b'M') | (b'T', _) | (_, b'T') => Modified,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(statuses: &Statuses, name: &str) -> Option<GitStatus> {
        statuses.get(OsStr::new(name))
    }

    #[test]
    fn parses_records_relative_to_the_listed_directory() {
        let statuses = parse(
            b" M src/main.rs\0?? src/new.rs\0R  src/renamed.rs\0src/old.rs\0",
            b"src",
        );
        assert_eq!(get(&statuses, "main.rs"), Some(GitStatus::Modified));
        assert_eq!(get(&statuses, "new.rs"), Some(GitStatus::Untracked));
        assert_eq!(get(&statuses, "renamed.rs"), Some(GitStatus::Renamed));
        assert_eq!(get(&statuses, "other.rs"), None);
    }

    #[test]
    fn collapses_nested_paths_and_conflicts_win() {
        let statuses = parse(b"?? pkg/a/x.rs\0 M pkg/a/y.rs\0UU pkg/b/c.rs\0", b"pkg");
        assert_eq!(get(&statuses, "a"), Some(GitStatus::Modified));
        assert_eq!(get(&statuses, "b"), Some(GitStatus::Conflicted));
    }

    #[test]
    fn untracked_directory_marks_its_children() {
        let statuses = parse(b"?? node_modules/\0", b"node_modules");
        assert_eq!(get(&statuses, "a.js"), Some(GitStatus::Untracked));
    }

    #[test]
    fn nested_untracked_directory_marks_descendants() {
        let statuses = parse(b"?? node_modules/\0", b"node_modules/pkg");
        assert_eq!(get(&statuses, "a.js"), Some(GitStatus::Untracked));
        let sibling = parse(b"?? node_modules/\0", b"node_modules2");
        assert_eq!(get(&sibling, "a.js"), None);
    }

    #[test]
    fn untracked_directory_at_root_is_an_entry() {
        let statuses = parse(b"?? node_modules/\0", b"");
        assert_eq!(get(&statuses, "node_modules"), Some(GitStatus::Untracked));
    }
}
