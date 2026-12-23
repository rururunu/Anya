//! Application-owned data. Workspace paths and session IDs are keys, never path components.
use super::context::ToolContext;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn key(value: &[u8]) -> String {
    format!("{:x}", Sha256::digest(value))
}

#[cfg(test)]
fn data() -> io::Result<PathBuf> {
    static ROOT: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    Ok(ROOT
        .get_or_init(|| tempfile::tempdir().unwrap())
        .path()
        .to_owned())
}

#[cfg(not(test))]
fn data() -> io::Result<PathBuf> {
    crate::core::runtime_components::local_data().map_err(|e| io::Error::other(e.to_string()))
}

// Check each component before creating anything or authorizing a read.
// A junction under an application directory must not redirect writes or cleanup.
pub(crate) fn checked_dir(root: &Path, parts: &[&str]) -> io::Result<PathBuf> {
    if !root.is_absolute() {
        return Err(io::Error::other("Expected an absolute data directory"));
    }
    let mut path = root.to_path_buf();
    for part in parts {
        if Path::new(part).file_name() != Some(std::ffi::OsStr::new(part)) {
            return Err(io::Error::other("Invalid directory component"));
        }
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) => {
                #[cfg(windows)]
                let redirect = {
                    use std::os::windows::fs::MetadataExt;
                    meta.file_attributes() & 0x400 != 0
                };
                #[cfg(not(windows))]
                let redirect = meta.file_type().is_symlink();
                if redirect || !meta.is_dir() {
                    return Err(io::Error::other("Unsafe application directory"));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(path)
}

fn workspace_key(root: &Path) -> io::Result<String> {
    Ok(key(fs::canonicalize(root)?.as_os_str().as_encoded_bytes()))
}

pub(crate) fn workspace_dir(root: &Path, kind: &str) -> io::Result<PathBuf> {
    let dir = checked_dir(&data()?, &["workspaces", &workspace_key(root)?, kind])?;
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

// A Git checkout can contain uncommitted work. Keep it outside reset and cache roots.
pub(crate) fn worktree(common: &Path, name: &str) -> io::Result<PathBuf> {
    #[cfg(not(test))]
    let base = dirs::data_local_dir().ok_or_else(|| io::Error::other("No local data directory"))?;
    #[cfg(test)]
    let base = data()?;
    let folder = if cfg!(debug_assertions) {
        "Anya Debug"
    } else {
        "Anya"
    };
    checked_dir(&base, &[folder, "worktrees", &workspace_key(common)?, name])
}

pub(crate) fn office_dir() -> io::Result<PathBuf> {
    checked_dir(&data()?, &["runtimes", "office", "v1"])
}

fn session_dir(id: &str) -> io::Result<PathBuf> {
    checked_dir(&data()?, &["session-artifacts", &key(id.as_bytes())])
}

pub(crate) fn output(id: &str, kind: &str, extension: &str) -> io::Result<PathBuf> {
    let dir = checked_dir(&session_dir(id)?, &[kind])?;
    fs::create_dir_all(&dir)?;
    Ok(dir
        .join(uuid::Uuid::new_v4().to_string())
        .with_extension(extension))
}

pub(crate) fn save(id: &str, kind: &str, extension: &str, body: &str) -> io::Result<PathBuf> {
    let path = output(id, kind, extension)?;
    super::file_io::atomic_write(&path, body)?;
    Ok(path)
}

// With very small model budgets even the full path may not fit. Only resolve
// UUID references for tool results belonging to this session.
pub(crate) fn tool_result(id: &str, raw: &str) -> Option<PathBuf> {
    let uuid = uuid::Uuid::parse_str(raw.strip_prefix("anya:")?).ok()?;
    let dir = checked_dir(&session_dir(id).ok()?, &["tool-results"]).ok()?;
    Some(dir.join(format!("{uuid}.txt")))
}

pub(crate) fn clear_session(id: &str) {
    if let Ok(dir) = session_dir(id) {
        let _ = fs::remove_dir_all(dir);
    }
}

fn contains(dir: &Path, canonical: &Path) -> bool {
    fs::canonicalize(dir).is_ok_and(|root| canonical.starts_with(root))
}

pub(crate) fn readable(ctx: &ToolContext, path: &Path) -> bool {
    let Ok(actual) = fs::canonicalize(path) else {
        return false;
    };
    if !actual.is_file() {
        return false;
    }
    let id = ctx.root_session_id();
    session_dir(id).is_ok_and(|dir| contains(&dir, &actual))
        || ctx
            .app_handle
            .as_ref()
            .and_then(|app| crate::core::remote::inbox_dir(app, id))
            .is_some_and(|dir| contains(&dir, &actual))
        || office_dir()
            .is_ok_and(|dir| fs::canonicalize(dir).is_ok_and(|root| actual == root.join("API.md")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_cache_and_session_cleanup() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let index = workspace_dir(a.path(), "index").unwrap();
        assert!(!index.starts_with(a.path()));
        assert_ne!(index, workspace_dir(b.path(), "index").unwrap());
        assert_eq!(index, workspace_dir(&a.path().join("."), "index").unwrap());
        assert!(checked_dir(a.path(), &[".."]).is_err());
        let first = save("../first", "search", "txt", "first").unwrap();
        let second = save("second", "search", "txt", "second").unwrap();
        clear_session("../first");
        assert!(!first.exists());
        assert!(index.is_dir());
        assert!(second.is_file());
        clear_session("second");
    }
}
