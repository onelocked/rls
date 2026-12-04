use crate::entry::EntryMetadata;
use std::fs::Metadata;
use std::os::unix::fs::MetadataExt;

pub fn from_metadata(metadata: &Metadata) -> EntryMetadata {
    EntryMetadata {
        size: metadata.len(),
        modified: timestamp(metadata.modified()),
        is_dir: metadata.is_dir(),
        is_symlink: metadata.is_symlink(),
        permissions: metadata.mode(),
        uid: metadata.uid(),
        gid: metadata.gid(),
        link_target: None,
    }
}

pub fn from_stat(stat: &libc::stat) -> EntryMetadata {
    let mode = stat.st_mode as u32;
    EntryMetadata {
        size: stat.st_size as u64,
        modified: stat.st_mtime.max(0) as u64,
        is_dir: mode & 0o170000 == 0o040000,
        is_symlink: mode & 0o170000 == 0o120000,
        permissions: mode,
        uid: stat.st_uid as u32,
        gid: stat.st_gid as u32,
        link_target: None,
    }
}

fn timestamp(value: std::io::Result<std::time::SystemTime>) -> u64 {
    value
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}
