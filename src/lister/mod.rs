use std::fs::{self, DirEntry};
use std::io::Result;

pub fn read_dir(directory: &str) -> Result<Vec<DirEntry>> {
    Ok(fs::read_dir(directory)?.flatten().collect())
}
