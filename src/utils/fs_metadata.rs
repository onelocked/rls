use crate::entry::EntryMetadata;
use std::fs::Metadata;
use std::os::unix::fs::MetadataExt;

pub fn from_metadata(metadata: &Metadata) -> EntryMetadata {
    EntryMetadata {
        size: metadata.len(),
        modified: timestamp(metadata.modified()),
        is_dir: metadata.is_dir(),
        is_symlink: metadata.is_symlink(),
        permissions: permission_mode(metadata),
        uid: metadata_uid(metadata),
        gid: metadata_gid(metadata),
        link_target: None,
    }
}

pub fn permission_mode(metadata: &Metadata) -> u32 {
    metadata.mode()
}

fn metadata_uid(metadata: &Metadata) -> u32 {
    metadata.uid()
}

fn metadata_gid(metadata: &Metadata) -> u32 {
    metadata.gid()
}

fn timestamp(value: std::io::Result<std::time::SystemTime>) -> u64 {
    value
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}
