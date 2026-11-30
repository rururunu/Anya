use std::fs::{self, File};
use std::io;
use std::path::Path;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri_plugin_updater::Update;
use url::Url;

#[derive(Deserialize)]
struct Delta {
    format: String,
    from: String,
    file: String,
    size: u64,
    target_size: u64,
    source_sha256: String,
    target_sha256: String,
    signature: String,
}

impl Delta {
    fn asset_url(&self, installer: &Url, running_version: &str) -> Option<Url> {
        let valid_file = self.file.ends_with(".delta")
            && self
                .file
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
        let valid_hash = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
        if self.format != "msdelta-raw-v1"
            || self.from != running_version
            || self.size == 0
            || self.size >= self.target_size
            || self.target_size > 1024 * 1024 * 1024
            || !valid_hash(&self.source_sha256)
            || !valid_hash(&self.target_sha256)
            || !valid_file
            || self.signature.is_empty()
        {
            return None;
        }
        installer.join(&self.file).ok()
    }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut source = File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    io::copy(&mut source, &mut hash).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", hash.finalize()))
}

/// Only the release signer can authorize input to the native delta decoder.
/// The caller verifies the complete reconstructed installer with Tauri's public key.
pub(super) async fn reconstruct(
    update: &Update,
    running_version: &str,
    base_msi: &Path,
    target_path: &Path,
    public_key: &str,
    progress: &mut (impl FnMut(u64, Option<u64>) + Send),
) -> Result<bool, String> {
    let Some(value) = update.raw_json.pointer("/platforms/windows-x86_64/delta") else {
        return Ok(false);
    };
    let delta: Delta = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    let Some(url) = delta.asset_url(&update.download_url, running_version) else {
        return Ok(false);
    };
    if !base_msi.is_file() {
        return Ok(false);
    }
    let base = base_msi.to_owned();
    let source_hash = tauri::async_runtime::spawn_blocking(move || sha256_file(&base))
        .await
        .map_err(|e| e.to_string())??;
    if source_hash != delta.source_sha256 {
        return Ok(false);
    }
    let patch = target_path.with_extension("delta.part");
    super::download::fetch(
        &super::download_candidates(&url),
        &patch,
        delta.size,
        progress,
    )
    .await?;
    let base = base_msi.to_owned();
    let target = target_path.to_owned();
    let key = public_key.to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let result = (|| {
            if fs::metadata(&patch).map_err(|e| e.to_string())?.len() != delta.size {
                return Err("Incomplete delta".to_string());
            }
            super::verify_file(&patch, &delta.signature, &key)?;
            apply(&base, &patch, &target, delta.target_size)?;
            if sha256_file(&target)? != delta.target_sha256 {
                return Err("Reconstructed installer hash mismatch".to_string());
            }
            Ok(true)
        })();
        let _ = fs::remove_file(&patch);
        if result.is_err() {
            let _ = fs::remove_file(&target);
        }
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(windows)]
fn apply(base: &Path, patch: &Path, target: &Path, expected_size: u64) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::ApplicationInstallationAndServicing::{
        ApplyDeltaW, GetDeltaInfoW, DELTA_HEADER_INFO,
    };
    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    let (source, delta, output) = (wide(base), wide(patch), wide(target));
    let mut header = DELTA_HEADER_INFO::default();
    // Every pointer references a NUL-terminated owned buffer kept alive through both calls.
    unsafe {
        GetDeltaInfoW(PCWSTR(delta.as_ptr()), &mut header)
            .ok()
            .map_err(|e| e.to_string())?;
        if header.TargetSize as u64 != expected_size {
            return Err("Unexpected delta target size".into());
        }
        ApplyDeltaW(
            0,
            PCWSTR(source.as_ptr()),
            PCWSTR(delta.as_ptr()),
            PCWSTR(output.as_ptr()),
        )
        .ok()
        .map_err(|e| e.to_string())
    }
}

#[cfg(not(windows))]
fn apply(_: &Path, _: &Path, _: &Path, _: u64) -> Result<(), String> {
    Err("MSI patching requires Windows".into())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use base64::Engine;

    #[test]
    fn reconstructs_release_script_patch_and_checks_declared_size() {
        let dir = std::env::temp_dir().join(format!("anya-delta-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let (base, patch, output) = (dir.join("base"), dir.join("patch"), dir.join("out"));
        fs::write(&base, b"old release").unwrap();
        // Generated by scripts/make-msi-delta.ps1 from the original and expected byte strings.
        let bytes = base64::engine::general_purpose::STANDARD
            .decode("UEEzMDbu0iCUgN0BGAMCAEgWJAGVgFQhAQ/WmF7z3XkC")
            .unwrap();
        fs::write(&patch, bytes).unwrap();
        assert!(apply(&base, &patch, &output, 13).is_err());
        assert!(!output.exists());
        apply(&base, &patch, &output, 12).unwrap();
        assert_eq!(fs::read(output).unwrap(), b"new release!");
        fs::remove_dir_all(dir).unwrap();
    }
}
