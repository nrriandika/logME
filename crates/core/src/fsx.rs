//! Reading and replacing files without losing somebody else's edit.

use crate::{Error, Result};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
    sync::{Mutex, PoisonError},
    thread::sleep,
    time::Duration,
};

/// Makes "compare, then rename" one step for all writers in this process.
static REPLACE: Mutex<()> = Mutex::new(());

const ATTEMPTS: u32 = 12;
pub const TEMP_PREFIX: &str = ".logme-tmp-";

/// `None` when the file does not exist.
pub fn read(path: &Path) -> Result<Option<String>> {
    for attempt in 0..ATTEMPTS {
        match fs::read(path) {
            Ok(bytes) => return String::from_utf8(bytes).map(Some).map_err(|_| Error::NotUtf8(path.into())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) if is_transient(&e) => backoff(attempt),
            Err(e) => return Err(Error::Io(path.into(), e)),
        }
    }
    Err(Error::Busy(path.into()))
}

/// Replace a file's content with `transform(current)`.
///
/// `transform` receives `None` when the file does not exist and returns `None` to leave
/// the file as it is. It can run more than once: if the file changes between reading and
/// replacing, it is applied again to the new content. Returns whether a write happened.
pub fn update<F>(path: &Path, mut transform: F) -> Result<bool>
where
    F: FnMut(Option<&str>) -> Result<Option<String>>,
{
    let dir = path.parent().ok_or_else(|| Error::Invalid("Path has no parent folder.".into()))?;
    for attempt in 0..ATTEMPTS {
        let before = read(path)?;
        let Some(after) = transform(before.as_deref())? else { return Ok(false) };
        if before.as_deref() == Some(after.as_str()) {
            return Ok(false);
        }
        fs::create_dir_all(dir).map_err(|e| Error::Io(dir.into(), e))?;
        match replace_if_unchanged(path, dir, before.as_deref(), &after) {
            Ok(true) => return Ok(true),
            Ok(false) => {} // Changed underneath us: go round again with the new content.
            Err(e) if is_transient(&e) => backoff(attempt),
            Err(e) => return Err(Error::Io(path.into(), e)),
        }
    }
    Err(Error::Busy(path.into()))
}

fn replace_if_unchanged(path: &Path, dir: &Path, before: Option<&str>, after: &str) -> io::Result<bool> {
    let mut temp = tempfile::Builder::new().prefix(TEMP_PREFIX).suffix(".md").tempfile_in(dir)?;
    temp.write_all(after.as_bytes())?;

    let Some(before) = before else {
        temp.as_file().sync_all()?;
        // Fails instead of replacing if someone created the file in the meantime.
        return match temp.persist_noclobber(path) {
            Ok(_) => Ok(true),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(e.error),
        };
    };

    copy_created_time(path, temp.as_file());
    temp.as_file().sync_all()?;

    // While this handle is open no other program can open the file for writing, which is
    // how Obsidian saves. It does not stop a program that replaces the file by renaming
    // another one over it; for logME itself the mutex covers that case.
    let _replacing = REPLACE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut guard = match open_locked(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    let mut current = Vec::with_capacity(before.len());
    guard.read_to_end(&mut current)?;
    if current != before.as_bytes() {
        return Ok(false);
    }
    let temp = temp.into_temp_path();
    fs::rename(&temp, path)?;
    drop(guard);
    Ok(true)
}

#[cfg(windows)]
fn open_locked(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    const SHARE_DELETE: u32 = 4; // Needed so our own rename can replace the file.
    OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_DELETE).open(path)
}

#[cfg(not(windows))]
fn open_locked(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).open(path)
}

/// Obsidian and Dataview show the creation time, and a rename would reset it.
#[cfg(windows)]
fn copy_created_time(from: &Path, to: &File) {
    use std::os::windows::fs::FileTimesExt;
    if let Ok(created) = fs::metadata(from).and_then(|m| m.created()) {
        let _ = to.set_times(fs::FileTimes::new().set_created(created));
    }
}

#[cfg(not(windows))]
fn copy_created_time(_: &Path, _: &File) {}

fn is_transient(e: &io::Error) -> bool {
    // Windows: access denied (also reported mid-replace), sharing violation, lock violation.
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

fn backoff(attempt: u32) {
    sleep(Duration::from_millis((4u64 << attempt.min(6)).min(150)));
}
