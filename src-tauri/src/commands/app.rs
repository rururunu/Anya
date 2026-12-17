use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::models::app_info::AppInfo;

#[tauri::command]
pub fn apply_workbench_mica(app: AppHandle) -> bool {
    crate::services::settings_store::get_settings(&app).is_ok_and(|settings| {
        crate::services::workbench_glass::apply_from_settings(&app, &settings)
    })
}

/// 在系统文件管理器中打开运行日志目录。
#[tauri::command]
pub fn open_runtime_log(app: AppHandle) -> Result<(), String> {
    let dir = crate::core::chat::telemetry::logs_dir()
        .ok_or_else(|| "log directory is not ready".to_string())?;
    std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    app.opener()
        .open_path(dir.display().to_string(), None::<String>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_app_info(app: AppHandle) -> Result<AppInfo, String> {
    Ok(AppInfo {
        name: app.package_info().name.clone(),
        version: app.package_info().version.to_string(),
        identifier: app.config().identifier.clone(),
    })
}

#[tauri::command]
pub fn webview_gpu_disabled() -> bool {
    crate::services::settings_store::webview_gpu_disabled()
}

#[tauri::command]
pub fn relaunch_app(app: AppHandle) {
    crate::services::app_lifecycle::mark_allow_exit();
    app.restart();
}
