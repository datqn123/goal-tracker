use tauri::{AppHandle, Runtime};
use tauri_plugin_autostart::ManagerExt;

pub fn should_sync_os_autostart() -> bool {
    !cfg!(debug_assertions)
}

pub fn sync<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> Result<(), String> {
    if !should_sync_os_autostart() {
        return Ok(());
    }

    let autolaunch = app.autolaunch();
    if enabled {
        autolaunch.enable().map_err(|err| err.to_string())
    } else {
        autolaunch.disable().map_err(|err| err.to_string())
    }
}

pub fn read_enabled<R: Runtime>(app: &AppHandle<R>, fallback: bool) -> bool {
    if !should_sync_os_autostart() {
        return fallback;
    }

    app.autolaunch().is_enabled().unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    #[test]
    fn debug_build_does_not_sync_os_autostart() {
        #[cfg(debug_assertions)]
        assert!(!super::should_sync_os_autostart());

        #[cfg(not(debug_assertions))]
        assert!(super::should_sync_os_autostart());
    }
}
