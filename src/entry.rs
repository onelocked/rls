#[derive(Clone, Debug, Default)]
pub struct Entry {
    /// File name only, lossy UTF-8. Never the full path.
    pub name: String,
    pub metadata: EntryMetadata,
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
    /// Symbolic-link target as stored on disk. Only filled when symlink
    /// targets were requested (`--show-hidden`).
    pub link_target: Option<Box<str>>,
}
