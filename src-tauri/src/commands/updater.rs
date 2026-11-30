//! App update check, silent download, and Windows install.
//!
//! Manifests are read from GitCode first. GitHub is used only when GitCode cannot be reached.
//! Installer bytes prefer the GitCode asset even when `latest.json` still points at GitHub.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;
use url::Url;

use crate::services::app_lifecycle::{clear_allow_exit, mark_allow_exit, prepare_for_update};

mod delta;
pub(crate) mod download;

const PROGRESS_EVENT: &str = "updater://progress";
const GITCODE_MANIFEST: &str =
    "https://gitcode.com/GuoLvaita/Anya/releases/download/latest/latest.json";
const GITHUB_MANIFEST: &str =
    "https://github.com/rururunu/Anya/releases/latest/download/latest.json";
const GITCODE_ASSET_BASE: &str = "https://gitcode.com/GuoLvaita/Anya/releases/download";
const GITHUB_ASSET_BASE: &str = "https://github.com/rururunu/Anya/releases/download";

const MAX_INSTALLER_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// All mutations of installer and partial files are serialized across Tauri windows.
static FETCH: Mutex<()> = Mutex::const_new(());
static DISCOVERED: Mutex<Option<Update>> = Mutex::const_new(None);
static REPORT_PROGRESS: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize)]
#[serde(tag = "event", content = "data", rename_all_fields = "camelCase")]
enum UpdateProgressEvent {
    Downloading {
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
    },
    Finished,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResponse {
    status: &'static str,
    version: String,
    notes: String,
    downloaded: bool,
}

/// Check GitCode first, then GitHub. When `download` is set, prefetch the installer before reporting it.
#[tauri::command]
pub async fn check_app_update(
    app: AppHandle,
    download: bool,
) -> Result<UpdateCheckResponse, String> {
    let Some(update) = check_update(&app).await? else {
        *DISCOVERED.lock().await = None;
        return Ok(UpdateCheckResponse {
            status: "up-to-date",
            version: String::new(),
            notes: String::new(),
            downloaded: false,
        });
    };

    *DISCOVERED.lock().await = Some(update.clone());
    let cache = UpdateCache::new(&app, &update)?;
    let public_key = updater_public_key(&app)?;
    if !download {
        return Ok(response_for(&update, cache.ready()));
    }

    let _fetch = FETCH.lock().await;
    cache.prepare(&update)?;
    if !cache.ready() {
        prepare_installer(&app, &update, &cache, public_key).await?;
        cache.mark_ready()?;
    }
    Ok(response_for(&update, true))
}

#[tauri::command]
pub async fn download_and_install_update(
    app: AppHandle,
    version: Option<String>,
) -> Result<(), String> {
    REPORT_PROGRESS.store(true, Ordering::SeqCst);
    let _fetch = FETCH.lock().await;
    let result = install_ready(&app, version.as_deref()).await;
    if result.is_err() {
        REPORT_PROGRESS.store(false, Ordering::SeqCst);
        clear_allow_exit();
    }
    result
}

async fn install_ready(app: &AppHandle, requested: Option<&str>) -> Result<(), String> {
    // A user who confirmed a prefetched release can install it even if connectivity dropped.
    let known = DISCOVERED.lock().await.clone();
    let update = match known {
        Some(known) if requested.is_none_or(|version| known.version == version) => known,
        _ => check_update(app).await?.ok_or("No update available")?,
    };
    if requested.is_some_and(|version| version != update.version) {
        return Err("The available version changed. Check for updates again.".into());
    }
    let cache = UpdateCache::new(app, &update)?;
    let public_key = updater_public_key(app)?;
    cache.prepare(&update)?;
    let cached = if cache.installer.is_file() {
        match load_verified_installer(&cache.installer, &update.signature, public_key).await {
            Ok(bytes) => Some(bytes),
            Err(_) => {
                remove_if_present(&cache.installer)?;
                remove_if_present(&cache.verified_marker)?;
                None
            }
        }
    } else {
        None
    };
    let bytes = match cached {
        Some(bytes) => bytes,
        None => {
            prepare_installer(app, &update, &cache, public_key).await?;
            load_verified_installer(&cache.installer, &update.signature, public_key).await?
        }
    };

    let _ = app.emit(PROGRESS_EVENT, UpdateProgressEvent::Finished);
    prepare_for_update(app);
    update.install(bytes).map_err(|e| e.to_string())
}

async fn load_verified_installer(
    path: &Path,
    signature: &str,
    public_key: &str,
) -> Result<Vec<u8>, String> {
    let path = path.to_owned();
    let key = public_key.to_owned();
    let signature = signature.to_owned();
    tokio::task::spawn_blocking(move || {
        // Tauri install() accepts raw bytes and does not verify them. Install exactly
        // the verified buffer, even if the cache has been replaced after prefetch.
        let bytes = read_artifact(fs::File::open(path).map_err(|e| e.to_string())?)?;
        let (key, sig) = signing_inputs(&key, &signature)?;
        key.verify(&bytes, &sig, true).map_err(|e| e.to_string())?;
        Ok(bytes)
    })
    .await
    .map_err(|e| e.to_string())?
}

async fn check_update(app: &AppHandle) -> Result<Option<Update>, String> {
    let mut last_error = None;
    for endpoint in [GITCODE_MANIFEST, GITHUB_MANIFEST] {
        let url = endpoint.parse::<Url>().map_err(|error| error.to_string())?;
        let updater = app
            .updater_builder()
            .endpoints(vec![url])
            .map_err(|error| error.to_string())?
            .timeout(Duration::from_secs(25))
            .configure_client(|builder| builder.connect_timeout(Duration::from_secs(8)))
            .on_before_exit(|| {
                // Skip `cleanup_before_exit`: it deadlocks with tray prevent_exit on Windows.
                mark_allow_exit();
            })
            .build()
            .map_err(|error| error.to_string())?;

        match updater.check().await {
            Ok(update) => return Ok(update),
            Err(error) => last_error = Some(error.to_string()),
        }
    }

    Err(last_error.unwrap_or_else(|| "No update endpoint responded".to_string()))
}

struct UpdateCache {
    root: PathBuf,
    installer: PathBuf,
    verified_marker: PathBuf,
    part: PathBuf,
    reconstructed: PathBuf,
    base_msi: PathBuf,
}

impl UpdateCache {
    fn new(app: &AppHandle, update: &Update) -> Result<Self, String> {
        if !version_directory(&update.version) || !version_directory(&update.current_version) {
            return Err("Invalid installer version".into());
        }
        let root = app
            .path()
            .app_local_data_dir()
            .map_err(|e| e.to_string())?
            .join("updates");
        let directory = root.join(&update.version);
        // A republished version with different signed bytes cannot reuse an earlier partial.
        let artifact = format!("{:x}", Sha256::digest(update.signature.as_bytes()));
        Ok(Self {
            base_msi: root.join(&update.current_version).join("installer.msi"),
            root,
            installer: directory.join("installer.msi"),
            verified_marker: directory.join(format!("{artifact}.verified")),
            part: directory.join(format!("{artifact}.msi.part")),
            reconstructed: directory.join(format!("{artifact}.reconstructed")),
        })
    }

    // A hint for background polling. The installation path always verifies the bytes again.
    fn ready(&self) -> bool {
        self.installer.is_file() && self.verified_marker.is_file()
    }

    fn mark_ready(&self) -> Result<(), String> {
        fs::write(&self.verified_marker, []).map_err(|e| e.to_string())
    }

    fn prepare(&self, update: &Update) -> Result<(), String> {
        let directory = self
            .installer
            .parent()
            .ok_or("Missing installer directory")?;
        fs::create_dir_all(directory).map_err(|e| e.to_string())?;
        // Keep only the running version as the delta base and the requested release in flight.
        for entry in fs::read_dir(&self.root)
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name != update.current_version
                && name != update.version
                && version_directory(&name)
                && entry.file_type().is_ok_and(|kind| kind.is_dir())
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        let patch_part = self.reconstructed.with_extension("delta.part");
        for entry in fs::read_dir(directory)
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_file())
                && path != self.installer
                && path != self.verified_marker
                && path != self.part
                && path != patch_part
            {
                let _ = fs::remove_file(path);
            }
        }
        Ok(())
    }
}

fn version_directory(version: &str) -> bool {
    version.as_bytes().first().is_some_and(u8::is_ascii_digit)
        && !version.ends_with('.')
        && version
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".+-".contains(&c))
}

fn updater_public_key(app: &AppHandle) -> Result<&str, String> {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|v| v.get("pubkey"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing updater signing key".to_string())
}

fn signing_inputs(public_key: &str, signature: &str) -> Result<(PublicKey, Signature), String> {
    fn decoded(value: &str) -> Result<String, String> {
        String::from_utf8(STANDARD.decode(value.trim()).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())
    }
    let key = PublicKey::decode(&decoded(public_key)?).map_err(|e| e.to_string())?;
    let sig = Signature::decode(&decoded(signature)?).map_err(|e| e.to_string())?;
    Ok((key, sig))
}

fn read_artifact(file: fs::File) -> Result<Vec<u8>, String> {
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    if size > MAX_INSTALLER_BYTES {
        return Err("Update artifact exceeds size limit".into());
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(MAX_INSTALLER_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_INSTALLER_BYTES {
        return Err("Update artifact exceeds size limit".into());
    }
    Ok(bytes)
}

fn verify_file(path: &Path, signature: &str, public_key: &str) -> Result<(), String> {
    let (key, sig) = signing_inputs(public_key, signature)?;
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > MAX_INSTALLER_BYTES {
        return Err("Update artifact exceeds size limit".into());
    }
    // Match Tauri's support for older non-prehashed minisign signatures.
    let mut verifier = match key.verify_stream(&sig) {
        Ok(verifier) => verifier,
        Err(minisign_verify::Error::UnsupportedLegacyMode) => {
            return key
                .verify(&read_artifact(file)?, &sig, true)
                .map_err(|e| e.to_string());
        }
        Err(error) => return Err(error.to_string()),
    };
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        verifier.update(&buf[..n]);
    }
    verifier.finalize().map_err(|e| e.to_string())
}

async fn validate(path: &Path, update: &Update, public_key: &str) -> Result<(), String> {
    let path = path.to_owned();
    let signature = update.signature.clone();
    let key = public_key.to_owned();
    tokio::task::spawn_blocking(move || verify_file(&path, &signature, &key))
        .await
        .map_err(|e| e.to_string())?
}

fn remove_if_present(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

async fn prepare_installer(
    app: &AppHandle,
    update: &Update,
    cache: &UpdateCache,
    public_key: &str,
) -> Result<(), String> {
    if cache.installer.is_file() {
        if validate(&cache.installer, update, public_key).await.is_ok() {
            return Ok(());
        }
        remove_if_present(&cache.installer)?;
    }
    let mut last_event: Option<Instant> = None;
    let mut progress = |downloaded_bytes: u64, total_bytes: Option<u64>| {
        if REPORT_PROGRESS.load(Ordering::Relaxed)
            && (Some(downloaded_bytes) == total_bytes
                || last_event.is_none_or(|time| time.elapsed() >= Duration::from_millis(100)))
        {
            let _ = app.emit(
                PROGRESS_EVENT,
                UpdateProgressEvent::Downloading {
                    downloaded_bytes,
                    total_bytes,
                },
            );
            last_event = Some(Instant::now());
        }
    };
    let rebuilt = delta::reconstruct(
        update,
        &update.current_version,
        &cache.base_msi,
        &cache.reconstructed,
        public_key,
        &mut progress,
    )
    .await;
    match rebuilt {
        Ok(true) => match validate(&cache.reconstructed, update, public_key).await {
            Ok(()) => {
                return fs::rename(&cache.reconstructed, &cache.installer)
                    .map_err(|e| e.to_string())
            }
            Err(error) => tracing::warn!(%error, "Reconstructed installer signature failed"),
        },
        Err(error) => tracing::warn!(%error, "Delta update failed; downloading full installer"),
        Ok(false) => (),
    }
    remove_if_present(&cache.reconstructed)?;
    let mut last_error = "No installer download URL".to_string();
    for url in download_candidates(&update.download_url) {
        // A stale partial plus a good mirror can still produce a bad signature. Retry
        // that mirror once from zero before giving up on it.
        let had_partial = cache.part.metadata().is_ok_and(|m| m.len() > 0);
        for _ in 0..=usize::from(had_partial) {
            if let Err(error) = download::fetch(
                std::slice::from_ref(&url),
                &cache.part,
                MAX_INSTALLER_BYTES,
                &mut progress,
            )
            .await
            {
                last_error = error;
                break;
            }
            match validate(&cache.part, update, public_key).await {
                Ok(()) => {
                    return fs::rename(&cache.part, &cache.installer).map_err(|e| e.to_string())
                }
                Err(error) => {
                    last_error = error;
                    remove_if_present(&cache.part)?;
                }
            }
        }
    }
    Err(last_error)
}
fn response_for(update: &Update, downloaded: bool) -> UpdateCheckResponse {
    UpdateCheckResponse {
        status: "available",
        version: update.version.clone(),
        notes: update.body.clone().unwrap_or_default(),
        downloaded,
    }
}

fn download_candidates(url: &Url) -> Vec<Url> {
    let Some((tag, file)) = release_asset(url) else {
        return vec![url.clone()];
    };

    let mut urls = Vec::new();
    if let Some(gitcode) = asset_url(GITCODE_ASSET_BASE, &tag, &file) {
        urls.push(gitcode);
    }
    if let Some(github) = asset_url(GITHUB_ASSET_BASE, &tag, &file) {
        urls.push(github);
    }
    if !urls.iter().any(|candidate| candidate == url) {
        urls.push(url.clone());
    }
    urls
}

fn release_asset(url: &Url) -> Option<(String, String)> {
    let segments: Vec<&str> = url.path_segments()?.collect();
    let download = segments.iter().position(|segment| *segment == "download")?;
    if segments.get(download.checked_sub(1)?) != Some(&"releases") {
        return None;
    }
    let tag = (*segments.get(download + 1)?).to_string();
    let file = (*segments.get(download + 2)?).to_string();
    if segments.len() != download + 3 || tag.is_empty() || file.is_empty() {
        return None;
    }
    Some((tag, file))
}

fn asset_url(base: &str, tag: &str, file: &str) -> Option<Url> {
    let mut url = Url::parse(base).ok()?;
    url.path_segments_mut().ok()?.extend([tag, file]);
    Some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_artifact_must_match_the_release_signature() {
        // Public minisign-verify test vector, wrapped in Tauri's base64 envelope.
        let key = STANDARD.encode(
            "untrusted comment: test key\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3",
        );
        let signature = STANDARD.encode(concat!(
            "untrusted comment: signature from minisign secret key\n",
            "RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/",
            "z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\n",
            "trusted comment: timestamp:1633700835\tfile:test\tprehashed\n",
            "wLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ=="
        ));
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("installer.msi");
        fs::write(&file, b"test").unwrap();
        verify_file(&file, &signature, &key).unwrap();
        fs::write(&file, b"edited").unwrap();
        assert!(verify_file(&file, &signature, &key).is_err());
    }

    #[test]
    fn installer_urls_try_gitcode_before_github() {
        let source = Url::parse(
            "https://github.com/rururunu/Anya/releases/download/v0.3.0/Anya_0.3.0_x64.msi",
        )
        .unwrap();
        let urls = download_candidates(&source);
        assert_eq!(
            urls[0].as_str(),
            "https://gitcode.com/GuoLvaita/Anya/releases/download/v0.3.0/Anya_0.3.0_x64.msi"
        );
        assert_eq!(urls[1].as_str(), source.as_str());
        assert_eq!(urls.len(), 2);
    }

    #[test]
    fn gitcode_asset_still_falls_back_to_github() {
        let source = Url::parse(
            "https://gitcode.com/GuoLvaita/Anya/releases/download/v0.3.0/Anya_0.3.0_x64.msi",
        )
        .unwrap();
        let urls = download_candidates(&source);
        assert_eq!(urls[0], source);
        assert_eq!(
            urls[1].as_str(),
            "https://github.com/rururunu/Anya/releases/download/v0.3.0/Anya_0.3.0_x64.msi"
        );
    }

    #[test]
    fn non_release_url_is_unchanged() {
        let source = Url::parse("https://example.com/files/app.msi").unwrap();
        let urls = download_candidates(&source);
        assert_eq!(urls, vec![source]);
    }
}
