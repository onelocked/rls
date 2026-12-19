use crate::git::GitStatus;
use std::ffi::OsString;

#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub name: OsString,
    pub metadata: EntryMetadata,
    pub git_status: Option<GitStatus>,
    pub tree_prefix: Option<Box<str>>,
}

#[derive(Clone, Debug, Default)]
pub struct EntryMetadata {
    pub size: u64,
    pub modified: u64,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub permissions: u32,
    pub uid: u32,
    pub gid: u32,
    pub link_target: Option<Box<str>>,
}
