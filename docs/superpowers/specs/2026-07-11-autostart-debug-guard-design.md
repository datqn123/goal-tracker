# Auto-start Debug Guard

## Problem

Running the Tauri development executable currently calls the auto-start plugin. That writes the debug executable and its development URL into the Windows Run registry entry. At the next login, Windows starts the debug executable without the development server, so WebView2 shows a full-page connection error.

## Requirements

- Development builds must not enable, disable, or read the Windows auto-start registration as the source of truth.
- Release builds must retain the existing auto-start behavior.
- The stored application setting must continue to work in development mode without changing the host's Run registry entry.
- Add a regression test proving debug builds do not use the OS auto-start integration.
- Do not change existing user data or unrelated startup behavior.

## Design

Add one Rust auto-start adapter used by the Tauri setup callback and settings commands. The adapter gates OS reads and writes with `cfg!(debug_assertions)`: debug builds become no-ops and use the SQLite setting; release builds call `tauri_plugin_autostart` exactly as before. This keeps the policy in one place and prevents future settings changes from reintroducing the registry overwrite.

## Verification

- Run the focused Rust test in debug mode and the existing JavaScript tests.
- Build the release executable and verify it contains no development server URL.
- After the code change, repair the current per-user Run entry to point at the release executable so the next login does not launch the debug binary.
