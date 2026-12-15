//! Locate or build the vendored Windows Computer Use helper.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use sha2::{Digest, Sha256};

/// Absolute path of `dsh-cua-windows.exe`, building it when sources are newer.
pub fn executable() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("ANYA_CUA_HELPER") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "ANYA_CUA_HELPER is not an executable: {}",
            path.display()
        ));
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("native/cua-windows");
    let built = root.join("entry/bin/Release/net48/dsh-cua-windows.exe");
    if built.is_file() && !sources_newer(&root, &built) {
        return Ok(built);
    }
    if !root.join("entry/CuaWindows.csproj").is_file() {
        return Err(
            "The Windows Computer Use helper is not built. Set ANYA_CUA_HELPER to dsh-cua-windows.exe."
                .into(),
        );
    }
    let output = Command::new("dotnet")
        .args([
            "build",
            "entry/CuaWindows.csproj",
            "-c",
            "Release",
            "--nologo",
        ])
        .current_dir(&root)
        .output()
        .map_err(|err| format!("Build the Computer Use helper with the .NET SDK ({err})"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        return Err(format!(
            "Computer Use helper build failed: {}",
            tail(&detail, 1200)
        ));
    }
    if !built.is_file() {
        return Err(format!(
            "Computer Use helper build did not produce {}",
            built.display()
        ));
    }
    Ok(built)
}

/// Lowercase SHA-256 of the helper bytes. The process refuses a different key.
pub fn runtime_key(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|err| format!("Read Computer Use helper: {err}"))?;
    Ok(hex(&Sha256::digest(bytes)))
}

fn sources_newer(root: &Path, exe: &Path) -> bool {
    let Ok(built) = fs::metadata(exe).and_then(|meta| meta.modified()) else {
        return true;
    };
    let mut newest = SystemTime::UNIX_EPOCH;
    for relative in ["entry", "protocol", "protocol.schema.json"] {
        visit(&root.join(relative), &mut newest);
    }
    newest > built
}

fn visit(path: &Path, newest: &mut SystemTime) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if meta.is_file() {
        if let Ok(modified) = meta.modified() {
            if modified > *newest {
                *newest = modified;
            }
        }
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "bin" || name == "obj" {
            continue;
        }
        visit(&entry.path(), newest);
    }
}

fn hex(bytes: impl AsRef<[u8]>) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let bytes = bytes.as_ref();
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0xf) as usize] as char);
    }
    out
}

fn tail(text: &str, max: usize) -> String {
    let trimmed = text.trim();
    if trimmed.len() <= max {
        return trimmed.to_string();
    }
    trimmed[trimmed.len() - max..].to_string()
}
