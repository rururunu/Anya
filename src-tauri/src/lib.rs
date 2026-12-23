mod adapters;
mod app_state;
pub mod boot_timing;
mod commands;
mod core;
mod models;
mod runtime;
mod services;

pub use core::chat::eval_harness;
pub use core::plugins::run_plugin_host;

use std::time::Instant;

use rdev::{listen, Event, EventType};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, RunEvent,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use app_state::AppState;
use commands::{
    app, ask, chat, computer_use, deepseek_files, diff, harness, icons, mcp, opencli, permission,
    plugins, remote, settings, skills, token_usage, updater, window, workspace,
};
use models::settings::AppLanguage;
use services::app_lifecycle;
use services::overlay_native::clear_minimize_pending;
use services::settings_store::{
    apply_runtime_settings, load_settings, register_enabled_mcp_tools, SettingsState,
};
use services::window::{
    cleanup_overlay_state, configure_overlay_window, handle_overlay_focused, is_overlay_label,
    mark_blur_guard, should_keep_overlay_visible, show_settings_window, show_workbench_window,
    toggle_overlay,
};

fn cursor_pos() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    unsafe { GetCursorPos(&mut pt).ok().map(|_| (pt.x, pt.y)) }
}

fn trigger_overlay(app: &AppHandle) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static CAPTURING: AtomicBool = AtomicBool::new(false);
    let source = crate::core::context::platform::WindowDetector::detect().ok();
    if source
        .as_ref()
        .is_none_or(|window| window.pid == std::process::id())
    {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || toggle_overlay(&handle, cursor_pos()));
        return;
    }
    if CAPTURING.swap(true, Ordering::AcqRel) {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || toggle_overlay(&handle, cursor_pos()));
        return;
    }
    let handle = app.clone();
    let mouse = cursor_pos();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        struct CaptureReset;
        impl Drop for CaptureReset {
            fn drop(&mut self) {
                CAPTURING.store(false, Ordering::Release);
            }
        }
        let _reset = CaptureReset;
        let window = source.unwrap();
        let context = crate::core::context::store::capture_for_window(window.clone());
        let _ = tx.send((context, Some(window)));
    });
    std::thread::spawn(move || {
        // A slow accessibility/clipboard provider must not delay showing the
        // overlay. The visible window has priority; a capture that misses this
        // handoff is discarded because the source focus may already have changed.
        let (mut context, window) = rx
            .recv_timeout(std::time::Duration::from_millis(120))
            .unwrap_or_else(|_| crate::core::context::store::snapshot_foreground());
        if let Some(state) = handle.try_state::<AppState>() {
            context = state.core.chat().overlay_show_context(context);
        }
        let target = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            crate::services::window::toggle_overlay_with_context(
                &target,
                mouse,
                Some((context, window)),
            );
        });
    });
}

fn start_hotkey_listener(app: AppHandle) {
    std::thread::spawn(move || {
        let mut primary_detector = crate::services::hotkey::DoubleModifierDetector::default();
        let mut secondary = crate::services::hotkey::SecondaryHotkeyDetector::default();
        let start = Instant::now();
        let callback = move |event: Event| {
            match event.event_type {
                EventType::MouseMove { .. } => return,
                EventType::ButtonPress(button) => return primary_detector.button_press(button),
                EventType::ButtonRelease(button) => return primary_detector.button_release(button),
                EventType::Wheel { .. } => return primary_detector.cancel_taps(),
                _ => {}
            }
            let primary_enabled = crate::services::hotkey::primary_hotkey_enabled();
            let secondary_enabled = crate::services::hotkey::secondary_hotkey_enabled();
            let primary = crate::services::hotkey::current_primary_hotkey();
            let chord = crate::services::hotkey::current_secondary_hotkey();
            let now = start.elapsed().as_millis() as u64;
            let triggered = match event.event_type {
                EventType::KeyPress(key) => {
                    primary_detector.key_press(key, now, primary);
                    if secondary_enabled {
                        secondary.key_press(key, &chord);
                    } else {
                        secondary = crate::services::hotkey::SecondaryHotkeyDetector::default();
                    }
                    false
                }
                EventType::KeyRelease(key) => {
                    let primary_hit =
                        primary_detector.key_release(key, now, primary) && primary_enabled;
                    let chord_hit = secondary_enabled && secondary.key_release(key, &chord);
                    primary_hit || chord_hit
                }
                _ => false,
            };

            if !primary_enabled {
                primary_detector.cancel_taps();
            }
            if triggered {
                trigger_overlay(&app);
            }
        };

        if let Err(error) = listen(callback) {
            eprintln!("failed to listen for global shortcuts: {error:?}");
        }
    });
}

const TRAY_ID: &str = "main";

fn tray_menu(app: &AppHandle, language: AppLanguage) -> tauri::Result<Menu<tauri::Wry>> {
    let (open_label, settings_label, quit_label) = match language {
        AppLanguage::ZhCn => ("打开工作台", "设置", "退出"),
        AppLanguage::EnUs => ("Open Workbench", "Settings", "Quit"),
        AppLanguage::JaJp => ("ワークベンチを開く", "設定", "終了"),
        AppLanguage::RuRu => ("Открыть рабочую область", "Настройки", "Выход"),
        AppLanguage::DeDe => ("Arbeitsbereich öffnen", "Einstellungen", "Beenden"),
        AppLanguage::FrFr => ("Ouvrir l’espace de travail", "Paramètres", "Quitter"),
        AppLanguage::KoKr => ("워크벤치 열기", "설정", "종료"),
    };
    let workbench = MenuItem::with_id(app, "workbench", open_label, true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", settings_label, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
    Menu::with_items(app, &[&workbench, &settings, &quit])
}

fn update_tray_language(app: &AppHandle, language: AppLanguage) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        tray.set_menu(Some(tray_menu(app, language)?))?;
    }
    Ok(())
}

fn setup_tray(app: &tauri::App, language: AppLanguage) -> tauri::Result<()> {
    let menu = tray_menu(app.handle(), language)?;
    // The tray shows the mascot's front view; the app icon keeps the tilted pose.
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-icon.png"))
        .unwrap_or_else(|_| {
            app.default_window_icon()
                .cloned()
                .expect("missing application icon")
        });

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip(app.package_info().name.clone())
        .on_menu_event(|app, event| match event.id.as_ref() {
            "workbench" => show_workbench_window(app),
            "settings" => show_settings_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                show_workbench_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run_factory_reset_worker() -> bool {
    services::factory_reset::run_worker()
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                show_workbench_window(&handle);
            });
        }))
        .register_asynchronous_uri_scheme_protocol("anya-plugin", |_ctx, request, responder| {
            std::thread::spawn(move || {
                responder.respond(crate::core::plugins::handle_plugin_protocol(request));
            });
        })
        .setup(|app| {
            commands::terminal::setup(app.handle());
            if std::env::args().nth(1).as_deref() == Some("--anya-factory-reset-failed") {
                use tauri_plugin_dialog::DialogExt;
                app.dialog()
                    .message(format!(
                        "未能完整清除所有数据，请关闭占用文件的程序后重试。\n{}",
                        std::env::args().nth(2).unwrap_or_default()
                    ))
                    .title("重置未完成")
                    .show(|_| {});
            }
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."));
            crate::core::chat::telemetry::init_logging(&config_dir);
            #[cfg(windows)]
            if let Err(error) = commands::window::register_notification_identity(app.handle()) {
                tracing::warn!(%error, "Failed to register Windows notification identity");
            }
            boot_timing::flush_pending();
            boot_timing::phase("logging ready");
            // Stable root for mcp-remote OAuth tokens (package still appends mcp-remote-{ver}/).
            if let Ok(dir) = app.path().resource_dir() {
                crate::core::mcp::init_resource_dir(dir);
            }
            crate::core::mcp::init_mcp_remote_config_dir(config_dir.join("mcp-auth"));
            let settings = load_settings(app.handle());
            boot_timing::phase("settings loaded");
            apply_runtime_settings(&settings);
            boot_timing::phase("runtime settings applied");
            crate::services::pin_badge::start(app.handle().clone());
            app.manage(SettingsState::new(settings.clone()));
            app.manage(AppState::new(app.handle().clone()));
            core::schedule::start_scheduler(app.handle().clone());
            crate::core::context::providers::local_api::configure_gateway(
                app.handle(),
                settings.external_plugin_gateway_enabled,
            );
            register_enabled_mcp_tools(app.handle());
            boot_timing::phase("mcp registration queued");
            setup_tray(app, settings.language)?;
            boot_timing::phase("tray ready");
            if let Some(window) = app.get_webview_window("overlay") {
                configure_overlay_window(&window);
            }
            boot_timing::phase("overlay window configured");
            start_hotkey_listener(app.handle().clone());
            boot_timing::phase("hotkey listener started");
            show_workbench_window(app.handle());
            boot_timing::phase("workbench window shown");
            crate::services::webview_theme::apply_webview_theme(app.handle(), &settings);
            crate::services::computer_use_hud::init(app.handle());
            crate::core::remote::restore_gateway_if_enabled(app.handle());
            boot_timing::phase("setup done");
            Ok(())
        })
        .on_window_event(|window, event| {
            let label = window.label().to_string();

            if label.starts_with("plugin-") {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = crate::core::plugins::destroy_plugin_window_label(
                        window.app_handle(),
                        &label,
                    );
                    return;
                }
            }

            if label == "workbench" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    crate::services::workbench_window::remember_workbench_window(
                        window.app_handle(),
                    );
                    // During Windows MSI updates the installer / updater may request
                    // close; blocking it deadlocks the install after download finishes.
                    if !app_lifecycle::allow_exit() {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    return;
                }
                if matches!(event, tauri::WindowEvent::Resized(_)) {
                    crate::services::workbench_window::schedule_remember(window.app_handle());
                    return;
                }
            }

            if let tauri::WindowEvent::Destroyed = event {
                if is_overlay_label(&label) {
                    cleanup_overlay_state(&label);
                }
                return;
            }

            let tauri::WindowEvent::Focused(focused) = event else {
                return;
            };

            // 某个 overlay 获得焦点时，设置 blur guard，防止因窗口间焦点切换
            // 导致另一个 overlay 被错误地隐藏（如点击另一个 overlay 的关闭按钮）
            if *focused && is_overlay_label(&label) {
                mark_blur_guard();
                handle_overlay_focused(window.app_handle(), &label);
                return;
            }

            if !*focused && is_overlay_label(&label) {
                clear_minimize_pending();
            }

            if *focused
                || !window.is_visible().unwrap_or(false)
                || window.is_minimized().unwrap_or(false)
            {
                return;
            }

            if is_overlay_label(&label) {
                if should_keep_overlay_visible(&label) {
                    return;
                }
                use crate::services::overlay_native::hide_overlay_without_flash;
                if let Some(webview) = window.app_handle().get_webview_window(&label) {
                    if hide_overlay_without_flash(&webview).is_err() {
                        let _ = webview.hide();
                    }
                } else {
                    let _ = window.hide();
                }
                let _ = window.emit_to(&label, "overlay-hidden", ());
            }
        })
        .invoke_handler(tauri::generate_handler![
            crate::core::tools::builtin::image_gen::batch::image_batch_state,
            crate::core::tools::builtin::image_gen::batch::retry_batch_image,
            crate::core::tools::builtin::image_gen::edit_image_region,
            window::open_settings,
            window::open_session_in_overlay,
            window::open_session_in_workbench,
            window::show_interaction_notification,
            window::dismiss_interaction_notification,
            window::set_window_session_view,
            window::hide_overlay_window,
            window::minimize_overlay_window,
            window::close_overlay_window,
            window::exit_app,
            window::set_overlay_chat_mode_command,
            window::expand_overlay_for_chat,
            window::resize_overlay_input,
            window::set_overlay_popup_open_command,
            window::take_overlay_context,
            window::open_image_preview,
            window::get_preview_image,
            commands::terminal::workbench_terminal,
            computer_use::dismiss_computer_use_hud,
            opencli::get_opencli_setup_status,
            opencli::install_opencli_cli,
            opencli::run_opencli_doctor,
            commands::schedules::set_scheduled_day_skipped,
            commands::schedules::list_unread_schedules,
            commands::schedules::mark_schedule_read,
            commands::schedules::list_scheduled_tasks,
            commands::schedules::create_scheduled_task,
            commands::schedules::update_scheduled_task,
            commands::optional_components::office_runtime_status,
            commands::optional_components::set_office_runtime_enabled,
            settings::local_memory_path,
            settings::clear_personal_memories,
            settings::get_app_settings,
            settings::set_app_settings,
            services::factory_reset::delete_all_user_information,
            settings::list_system_fonts,
            skills::list_skills,
            skills::install_skill,
            skills::install_skill_markdown,
            skills::write_skill_meta,
            skills::uninstall_skill,
            skills::get_skills_dir,
            skills::open_skills_dir,
            plugins::list_user_plugins,
            plugins::open_user_plugin,
            plugins::close_user_plugin_window,
            plugins::close_all_user_plugin_windows,
            plugins::delete_user_plugin,
            plugins::open_plugins_dir,
            plugins::get_anya_user_dir,
            plugins::open_anya_user_dir,
            plugins::plugin_storage_get,
            plugins::plugin_storage_set,
            plugins::plugin_ask_anya,
            plugins::plugin_fs_pick,
            plugins::enable_user_plugin,
            plugins::disable_user_plugin,
            plugins::reload_user_plugin,
            plugins::export_user_plugin,
            plugins::import_user_plugin,
            plugins::get_plugin_ui_source,
            plugins::plugin_host_rpc,
            plugins::plugin_permission_catalog,
            plugins::plugin_capability_catalog,
            plugins::report_plugin_runtime_error,
            plugins::clear_plugin_runtime_errors,
            plugins::plugin_safe_mode_status,
            plugins::clear_plugin_safe_mode,
            mcp::get_mcp_runtime_support,
            mcp::list_mcp_server_statuses,
            mcp::connect_mcp_server,
            mcp::reauthenticate_mcp_server,
            icons::cache_install_icon,
            icons::lookup_install_icon,
            icons::lookup_install_icons,
            icons::clear_install_icon,
            app::get_app_info,
            app::open_runtime_log,
            app::webview_gpu_disabled,
            app::apply_workbench_mica,
            app::relaunch_app,
            updater::check_app_update,
            updater::download_and_install_update,
            diff::build_code_diff,
            diff::preview_read_code,
            diff::working_tree_diff,
            diff::preview_office_change,
            chat::chat,
            chat::chat_cancel,
            chat::agent_debug_snapshot,
            chat::chat_history,
            chat::take_interrupted_turns,
            chat::list_chat_sessions,
            chat::list_archived_chat_sessions,
            chat::list_chat_models,
            chat::list_deepseek_models,
            chat::list_custom_provider_models,
            chat::get_context_usage,
            chat::get_environment_context,
            chat::delete_chat_session,
            chat::branch_chat_session,
            chat::set_chat_session_title,
            chat::regenerate_chat_session_title,
            chat::set_chat_session_archived,
            chat::set_chat_session_workspace,
            chat::clear_all_chat_sessions,
            token_usage::get_token_usage_report,
            token_usage::get_deepseek_balance,
            deepseek_files::upload_deepseek_file,
            deepseek_files::list_deepseek_files,
            deepseek_files::retrieve_deepseek_file,
            deepseek_files::delete_deepseek_file,
            workspace::list_workspaces,
            workspace::list_archived_workspaces,
            workspace::get_current_workspace,
            workspace::list_workspace_files,
            workspace::create_workspace,
            workspace::switch_workspace,
            workspace::clear_current_workspace,
            workspace::delete_workspace,
            workspace::update_workspace,
            workspace::open_workspace_folder,
            workspace::open_workspace_in_terminal,
            workspace::open_in_default_app,
            workspace::reveal_in_explorer,
            workspace::set_workspace_pinned,
            workspace::set_workspace_archived,
            workspace::reorder_workspaces,
            ask::respond_ask_user,
            ask::get_pending_interactions,
            permission::respond_path_permission,
            harness::respond_tool_approval,
            harness::list_checkpoints,
            harness::rewind_session,
            remote::remote_gateway_status,
            remote::remote_gateway_start,
            remote::remote_gateway_stop,
            remote::remote_create_pairing,
            remote::remote_list_devices,
            remote::remote_revoke_device,
            remote::remote_get_tunnel_prefs,
            remote::remote_set_tunnel_prefs,
            remote::remote_sync_session_compose,
            remote::remote_get_session_compose,
            remote::remote_list_staged,
            remote::remote_push_staged,
            remote::remote_remove_staged,
            remote::remote_replace_staged,
            remote::remote_clear_staged,
            remote::remote_insert_staged,
            remote::remote_pop_staged,
            remote::remote_take_staged,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if matches!(&event, RunEvent::Exit) {
                crate::core::computer::shutdown();
                commands::terminal::shutdown(app_handle);
            }
            if let RunEvent::ExitRequested { api, code, .. } = event {
                // Tray-style: ignore window-driven exit unless an update is installing
                // (or the process requested an explicit exit code).
                if code.is_none() && !app_lifecycle::allow_exit() {
                    api.prevent_exit();
                }
            }
        });
}

pub fn configure_prestart_webview() {
    services::settings_store::configure_prestart_webview();
}
