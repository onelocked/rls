use crate::error::Result;
use std::fs;
use std::path::PathBuf;

/// Lists the direct children of `directory`.
pub fn read_dir(directory: &str) -> Result<Vec<PathBuf>> {
    Ok(fs::read_dir(directory)?
        .flatten()
        .map(|entry| entry.path())
        .collect())
}
