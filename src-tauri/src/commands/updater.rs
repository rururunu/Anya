//! App update check, silent download, and Windows install.
//!
//! Manifests are read from GitCode first. GitHub is used only when GitCode cannot be reached.
//! Installer bytes prefer the GitCode asset even when `latest.json` still points at GitHub.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;
use url::Url;

use crate::services::app_lifecycle::{clear_allow_exit, mark_allow_exit, prepare_for_update};

const PROGRESS_EVENT: &str = "updater://progress";
const GITCODE_MANIFEST: &str =
    "https://gitcode.com/GuoLvaita/Anya/releases/download/latest/latest.json";
const GITHUB_MANIFEST: &str =
    "https://github.com/rururunu/Anya/releases/latest/download/latest.json";
const GITCODE_ASSET_BASE: &str = "https://gitcode.com/GuoLvaita/Anya/releases/download";
const GITHUB_ASSET_BASE: &str = "https://github.com/rururunu/Anya/releases/download";

/// Acquire `FETCH` before `READY` when both locks are needed.
static FETCH: Mutex<()> = Mutex::const_new(());
static READY: Mutex<Option<ReadyUpdate>> = Mutex::const_new(None);
static REPORT_PROGRESS: AtomicBool = AtomicBool::new(false);

struct ReadyUpdate {
    version: String,
    update: Update,
    bytes: Vec<u8>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "event", content = "data")]
enum UpdateProgressEvent {
    Started { content_length: Option<u64> },
    Progress { chunk_length: usize },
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
        *READY.lock().await = None;
        return Ok(UpdateCheckResponse {
            status: "up-to-date",
            version: String::new(),
            notes: String::new(),
            downloaded: false,
        });
    };

    if !download {
        let downloaded = READY
            .lock()
            .await
            .as_ref()
            .is_some_and(|ready| ready.version == update.version);
        return Ok(response_for(&update, downloaded));
    }

    let _fetch = FETCH.lock().await;
    {
        let ready = READY.lock().await;
        if ready
            .as_ref()
            .is_some_and(|item| item.version == update.version)
        {
            return Ok(response_for(&update, true));
        }
    }

    let bytes = download_preferring_gitcode(&update, &app).await?;
    let response = response_for(&update, true);
    *READY.lock().await = Some(ReadyUpdate {
        version: update.version.clone(),
        update,
        bytes,
    });
    Ok(response)
}

/// Install a prefetched package, downloading it first when the user asked before prefetch finished.
#[tauri::command]
pub async fn download_and_install_update(app: AppHandle) -> Result<(), String> {
    REPORT_PROGRESS.store(true, Ordering::SeqCst);
    let _fetch = FETCH.lock().await;
    let result = install_ready(&app).await;
    if result.is_err() {
        REPORT_PROGRESS.store(false, Ordering::SeqCst);
        clear_allow_exit();
    }
    result
}

async fn install_ready(app: &AppHandle) -> Result<(), String> {
    let cached = READY.lock().await.take();
    let from_cache = cached.is_some();
    let ready = match cached {
        Some(ready) => ready,
        None => {
            let update = check_update(app)
                .await?
                .ok_or_else(|| "No update available".to_string())?;
            let bytes = download_preferring_gitcode(&update, app).await?;
            ReadyUpdate {
                version: update.version.clone(),
                update,
                bytes,
            }
        }
    };

    if from_cache {
        let _ = app.emit(PROGRESS_EVENT, UpdateProgressEvent::Finished);
    }

    prepare_for_update(app);
    if let Err(error) = ready.update.install(&ready.bytes) {
        *READY.lock().await = Some(ready);
        return Err(error.to_string());
    }
    Ok(())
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

async fn download_preferring_gitcode(update: &Update, app: &AppHandle) -> Result<Vec<u8>, String> {
    let mut last_error = String::from("download failed");
    let candidates = download_candidates(&update.download_url);
    for url in candidates {
        let mut attempt = update.clone();
        attempt.download_url = url;
        let progress_app = app.clone();
        let mut started = false;
        match attempt
            .download(
                move |chunk_length, content_length| {
                    if !REPORT_PROGRESS.load(Ordering::Relaxed) {
                        return;
                    }
                    if !started {
                        started = true;
                        let _ = progress_app.emit(
                            PROGRESS_EVENT,
                            UpdateProgressEvent::Started { content_length },
                        );
                    }
                    let _ = progress_app.emit(
                        PROGRESS_EVENT,
                        UpdateProgressEvent::Progress { chunk_length },
                    );
                },
                || {},
            )
            .await
        {
            Ok(bytes) => {
                if REPORT_PROGRESS.load(Ordering::Relaxed) {
                    let _ = app.emit(PROGRESS_EVENT, UpdateProgressEvent::Finished);
                }
                return Ok(bytes);
            }
            Err(error) => last_error = error.to_string(),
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
