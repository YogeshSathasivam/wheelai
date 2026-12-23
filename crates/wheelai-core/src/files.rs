//! Reading and writing WheelAI's own JSON files (preferences, usage and history) safely: never
//! through a link, never more than 1 MiB, and replaced whole or not at all.
use std::{
    fs,
    io::{ErrorKind, Write},
    path::Path,
};

/// The largest file WheelAI reads or writes.
pub const FILE_MAX: u64 = 1_048_576;

/// Why a file couldn't be read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReadError {
    /// A link, or bigger than [`FILE_MAX`]: never followed or read.
    Unsafe,
    Unreadable,
}
/// The file's bytes, or `None` when there's no file yet.
pub fn read_capped(path: &Path) -> Result<Option<Vec<u8>>, ReadError> {
    // Of the path itself, not what it points to: a broken link is a link, not a missing file.
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(ReadError::Unreadable),
    };
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > FILE_MAX {
        return Err(ReadError::Unsafe);
    }
    fs::read(path).map(Some).map_err(|_| ReadError::Unreadable)
}

/// Which step of a write failed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WriteError {
    /// The path has no folder, or the folder can't be made.
    Folder,
    /// Bigger than [`FILE_MAX`].
    TooBig,
    /// The new contents couldn't be written down beside the file.
    Write,
    /// The file couldn't be replaced; the previous one is untouched.
    Replace,
}
/// Replaces the file with `data` in one step: written to a file beside it and flushed to disk,
/// then renamed over it, so the file is always either the old or the new version.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), WriteError> {
    if data.len() as u64 > FILE_MAX {
        return Err(WriteError::TooBig);
    }
    let parent = path.parent().ok_or(WriteError::Folder)?;
    fs::create_dir_all(parent).map_err(|_| WriteError::Folder)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|_| WriteError::Write)?;
    tmp.write_all(data)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| WriteError::Write)?;
    tmp.persist(path).map_err(|_| WriteError::Replace)?;
    Ok(())
}
