use crate::error::Result;
use std::fs::{self, DirEntry};

pub fn read_dir(directory: &str) -> Result<Vec<DirEntry>> {
    Ok(fs::read_dir(directory)?.flatten().collect())
}
