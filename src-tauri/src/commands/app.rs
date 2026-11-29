use tauri::AppHandle;

use crate::models::app_info::AppInfo;

#[tauri::command]
pub fn apply_workbench_mica(app: AppHandle) -> bool {
    crate::services::settings_store::get_settings(&app).is_ok_and(|settings| {
        crate::services::workbench_glass::apply_from_settings(&app, &settings)
    })
}

#[tauri::command]
pub fn open_runtime_log() -> Result<(), String> {
    let path = crate::core::chat::telemetry::latest_runtime_log().map_err(|err| err.to_string())?;
    // The rolling appender uses a date as the extension, so open the file as text.
    std::process::Command::new("notepad.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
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
