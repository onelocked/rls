use std::ffi::OsString;
use std::fs::File;
use std::io::Result;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStringExt;
use std::path::Path;

/// A directory together with the names it held when it was read.
pub struct Dir {
    pub file: File,
    pub names: Vec<OsString>,
}

/// Linux `getdents64` record: `d_ino` (8) `d_off` (8) `d_reclen` (2) `d_type` (1) `d_name` (19..).
const RECLEN_OFFSET: usize = 16;
const NAME_OFFSET: usize = 19;
const CHUNK: usize = 64 * 1024;

pub fn read_dir(directory: &Path, show_hidden: bool) -> Result<Dir> {
    let file = File::open(directory)?;
    let mut buf = vec![0u8; CHUNK];
    let mut names = Vec::new();
    loop {
        // SAFETY: the buffer is `CHUNK` bytes and outlives the call.
        let n = unsafe {
            libc::syscall(
                libc::SYS_getdents64,
                file.as_raw_fd(),
                buf.as_mut_ptr(),
                buf.len(),
            )
        };
        if n < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let n = n as usize;
        if n == 0 {
            break;
        }
        let mut offset = 0;
        while offset < n {
            let reclen =
                u16::from_ne_bytes([buf[offset + RECLEN_OFFSET], buf[offset + RECLEN_OFFSET + 1]])
                    as usize;
            let name = &buf[offset + NAME_OFFSET..offset + reclen];
            let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())];
            if name != b"." && name != b".." && (show_hidden || name.first() != Some(&b'.')) {
                names.push(OsString::from_vec(name.to_vec()));
            }
            offset += reclen;
        }
    }
    Ok(Dir { file, names })
}
