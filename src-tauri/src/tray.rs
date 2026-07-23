use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Runtime,
};
use tauri_plugin_notification::NotificationExt;

/// True when system tray was created successfully (close-to-tray is active).
pub static TRAY_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if window.is_minimized().unwrap_or(false) {
        let _ = window.unminimize();
    }
    let _ = window.show();
    let _ = window.set_focus();
}

/// RQ-08: only bring main forward on reminder when it is already visible.
pub fn should_bring_main_on_reminder(main_visible: bool) -> bool {
    main_visible
}

/// Install tray; on failure keep close=exit and notify the user (§7.3).
pub fn setup(app: &AppHandle) {
    if let Err(err) = install(app) {
        eprintln!("tray setup failed: {err}");
        notify_install_failure(app, &err);
    }
}

fn notify_install_failure(app: &AppHandle, err: &str) {
    let _ = app
        .notification()
        .builder()
        .title("Goal Tracker")
        .body(install_failure_body(err))
        .show();
}

fn install_failure_body(err: &str) -> String {
    format!("Không tạo được icon khay hệ thống. Đóng cửa sổ sẽ thoát ứng dụng. ({err})")
}

pub fn install(app: &AppHandle) -> Result<(), String> {
    let open = MenuItem::with_id(app, "open", "Mở cửa sổ", true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let quit =
        MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>).map_err(|e| e.to_string())?;
    let menu = Menu::with_items(app, &[&open, &quit]).map_err(|e| e.to_string())?;

    let icon = app
        .default_window_icon()
        .ok_or_else(|| "không có icon mặc định cho tray".to_string())?
        .clone();

    let tray = TrayIconBuilder::new()
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Goal Tracker")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main_window(app),
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)
        .map_err(|e| e.to_string())?;

    // Keep tray alive for the process lifetime (drop would remove the icon).
    app.manage(tray);
    TRAY_ACTIVE.store(true, Ordering::SeqCst);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reminder_brings_main_only_when_visible() {
        assert!(should_bring_main_on_reminder(true));
        assert!(!should_bring_main_on_reminder(false));
    }

    #[test]
    fn install_failure_message_explains_close_exits() {
        let body = install_failure_body("không có icon mặc định cho tray");
        assert!(body.contains("Đóng cửa sổ sẽ thoát ứng dụng"));
        assert!(body.contains("không có icon mặc định cho tray"));
    }
}
