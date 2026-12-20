use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use super::{context::ToolContext, error::ToolError};
use sha2::{Digest, Sha256};

pub(crate) type Observations = HashMap<(String, PathBuf), Option<Vec<u8>>>;
pub(crate) fn observations() -> &'static Mutex<Observations> {
    static STORE: OnceLock<Mutex<Observations>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}
pub(crate) fn clear_session(session_id: &str) {
    let child_prefix = format!("{session_id}-sub-");
    if let Ok(mut store) = observations().lock() {
        store
            .retain(|(session, _), _| session != session_id && !session.starts_with(&child_prefix));
    }
}
pub(crate) fn version(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}

pub(crate) fn check_version(
    store: &Observations,
    ctx: &ToolContext,
    path: &Path,
    before: Option<&str>,
    current: Option<&[u8]>,
) -> Result<(), ToolError> {
    let key = (ctx.session_id.clone(), path.to_owned());
    if before.map(str::as_bytes) != current
        || store
            .get(&key)
            .is_some_and(|known| *known != current.map(version))
    {
        return Err(ToolError::new("File changed since last read. Read the latest version before editing. No changes written."));
    }
    Ok(())
}

// Allow first-time anchored edits and explicit overwrites in ordinary mode.
pub(crate) fn commit_text(
    ctx: &ToolContext,
    path: &Path,
    before: Option<&str>,
    after: &str,
) -> Result<(), ToolError> {
    let digest = version(after.as_bytes());
    let mut store = observations()
        .lock()
        .map_err(|_| ToolError::new("Observation lock failed"))?;
    let current = match fs::read(path) {
        Ok(data) => Some(data),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    check_version(&store, ctx, path, before, current.as_deref())?;
    ctx.ensure_not_cancelled()?;
    let scope = super::agent::scope::current(ctx);
    if let Some(scope) = scope {
        scope.check(path)?;
    }
    atomic_write(path, after)?;
    if let Some(scope) = scope {
        scope.record(path);
    }
    store.insert((ctx.session_id.clone(), path.to_owned()), Some(digest));
    Ok(())
}

pub fn atomic_write(path: &Path, content: impl AsRef<[u8]>) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let temporary = temporary_path(path, parent);
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(content.as_ref())?;
        file.sync_all()?;
        drop(file);
        if let Ok(metadata) = fs::metadata(path) {
            fs::set_permissions(&temporary, metadata.permissions())?;
        }
        replace_file(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn temporary_path(path: &Path, parent: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("file");
    parent.join(format!(".{name}.anya-{}.tmp", uuid::Uuid::new_v4()))
}

#[cfg(windows)]
fn replace_file(source: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        MoveFileExW(
            PCWSTR(source.as_ptr()),
            PCWSTR(target.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|error| {
            let code = error.code().0 as u32;
            if code & 0xffff_0000 == 0x8007_0000 {
                io::Error::from_raw_os_error((code & 0xffff) as i32)
            } else {
                io::Error::other(error)
            }
        })
    }
}

#[cfg(not(windows))]
fn replace_file(source: &Path, target: &Path) -> io::Result<()> {
    fs::rename(source, target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomically_replaces_existing_file() {
        let root = std::env::temp_dir().join(format!("peek-atomic-{}", uuid::Uuid::new_v4()));
        let path = root.join("nested").join("file.txt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "old").unwrap();

        atomic_write(&path, "new").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        let _ = fs::remove_dir_all(root);
    }
}
