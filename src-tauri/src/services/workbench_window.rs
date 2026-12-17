//! Workbench window size: about three quarters of the screen, capped at 2170×1210.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewWindow};

pub const DEFAULT_WIDTH: f64 = 2170.0;
pub const DEFAULT_HEIGHT: f64 = 1210.0;
const DEFAULT_WIDTH_RATIO: f64 = 0.75;
const DEFAULT_HEIGHT_RATIO: f64 = 0.80;
const MIN_WIDTH: f64 = 960.0;
const MIN_HEIGHT: f64 = 640.0;
const STATE_FILE: &str = "workbench-window.json";
const SAVE_DEBOUNCE_MS: u64 = 300;

static RESTORED: AtomicBool = AtomicBool::new(false);
static SAVE_GENERATION: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct WorkbenchWindowState {
    width: f64,
    height: f64,
    #[serde(default)]
    maximized: bool,
}

impl Default for WorkbenchWindowState {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            maximized: false,
        }
    }
}

fn state_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(STATE_FILE))
}

fn load_state(app: &AppHandle) -> WorkbenchWindowState {
    let Some(path) = state_path(app) else {
        return WorkbenchWindowState::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_state(app: &AppHandle, state: &WorkbenchWindowState) {
    let Some(path) = state_path(app) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(raw) = serde_json::to_string_pretty(state) {
        let _ = fs::write(path, raw);
    }
}

struct WorkArea {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn proportional_default(area_width: f64, area_height: f64) -> (f64, f64) {
    (
        (area_width * DEFAULT_WIDTH_RATIO)
            .round()
            .min(DEFAULT_WIDTH),
        (area_height * DEFAULT_HEIGHT_RATIO)
            .round()
            .min(DEFAULT_HEIGHT),
    )
}

fn clamp_logical_size(width: f64, height: f64, max_width: f64, max_height: f64) -> (f64, f64) {
    let cap_w = max_width.max(1.0);
    let cap_h = max_height.max(1.0);
    (
        width.round().clamp(MIN_WIDTH.min(cap_w), cap_w),
        height.round().clamp(MIN_HEIGHT.min(cap_h), cap_h),
    )
}

fn monitor_work_area(window: &WebviewWindow) -> Option<WorkArea> {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())
        .or_else(|| {
            window
                .available_monitors()
                .ok()
                .and_then(|monitors| monitors.into_iter().next())
        })?;
    let scale = monitor.scale_factor().max(0.1);
    let area = monitor.work_area();
    Some(WorkArea {
        x: area.position.x as f64 / scale,
        y: area.position.y as f64 / scale,
        width: (area.size.width as f64 / scale).max(1.0),
        height: (area.size.height as f64 / scale).max(1.0),
    })
}

/// Fit the saved or default workbench size inside the current monitor before the first show.
pub fn apply_saved_workbench_size(window: &WebviewWindow) {
    if RESTORED.swap(true, Ordering::SeqCst) {
        return;
    }
    let state = load_state(window.app_handle());
    let Some(area) = monitor_work_area(window) else {
        let _ = window.set_size(LogicalSize::new(state.width, state.height));
        if state.maximized {
            let _ = window.maximize();
        }
        return;
    };
    let requested =
        if !state.maximized && state.width == DEFAULT_WIDTH && state.height == DEFAULT_HEIGHT {
            proportional_default(area.width, area.height)
        } else {
            (state.width, state.height)
        };
    let (width, height) = clamp_logical_size(requested.0, requested.1, area.width, area.height);
    let _ = window.set_min_size(Some(LogicalSize::new(
        MIN_WIDTH.min(area.width).max(1.0),
        MIN_HEIGHT.min(area.height).max(1.0),
    )));
    let _ = window.set_size(LogicalSize::new(width, height));
    let _ = window.set_position(LogicalPosition::new(
        area.x + ((area.width - width) * 0.5).max(0.0),
        area.y + ((area.height - height) * 0.5).max(0.0),
    ));
    if state.maximized {
        let _ = window.maximize();
    }
}

/// Persist the current workbench size for the next launch.
pub fn remember_workbench_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("workbench") else {
        return;
    };
    if window.is_minimized().unwrap_or(false) {
        return;
    }
    let maximized = window.is_maximized().unwrap_or(false);
    let mut state = load_state(app);
    if !maximized {
        if let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
            let scale = scale.max(0.1);
            state.width = size.width as f64 / scale;
            state.height = size.height as f64 / scale;
        }
    }
    state.maximized = maximized;
    save_state(app, &state);
}

/// Debounce disk writes while the user is dragging a resize handle.
pub fn schedule_remember(app: &AppHandle) {
    let gen = SAVE_GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(SAVE_DEBOUNCE_MS)).await;
        if SAVE_GENERATION.load(Ordering::Relaxed) != gen {
            return;
        }
        remember_workbench_window(&app);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_keeps_requested_size_on_large_displays() {
        let (width, height) = clamp_logical_size(2170.0, 1210.0, 3840.0, 2160.0);
        assert_eq!((width, height), (2170.0, 1210.0));
    }

    #[test]
    fn clamp_fits_small_work_area() {
        let (width, height) = clamp_logical_size(2170.0, 1210.0, 1920.0, 1080.0);
        assert_eq!((width, height), (1920.0, 1080.0));
    }

    #[test]
    fn default_uses_about_three_quarters_of_the_work_area() {
        assert_eq!(proportional_default(1920.0, 1080.0), (1440.0, 864.0));
    }

    #[test]
    fn default_stays_capped_on_a_large_display() {
        assert_eq!(proportional_default(3840.0, 2160.0), (2170.0, 1210.0));
    }

    #[test]
    fn clamp_shrinks_below_configured_minimum_on_tiny_screens() {
        let (width, height) = clamp_logical_size(2170.0, 1210.0, 800.0, 500.0);
        assert_eq!((width, height), (800.0, 500.0));
    }

    #[test]
    fn default_state_matches_config() {
        let state = WorkbenchWindowState::default();
        assert_eq!(state.width, DEFAULT_WIDTH);
        assert_eq!(state.height, DEFAULT_HEIGHT);
        assert!(!state.maximized);
    }
}
