# Auto-start Debug Guard Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prevent Tauri debug runs from overwriting Windows auto-start with a development-only executable while preserving release auto-start.

**Architecture:** Introduce a small `autostart` Rust adapter that owns the debug/release policy. `lib.rs` uses it during setup and `commands/settings.rs` uses it for settings reads/writes, so no command directly mutates the OS registration outside the adapter.

**Tech Stack:** Rust, Tauri 2, `tauri-plugin-autostart`, Cargo tests, Windows Run registry.

---

### Task 1: Add the regression test

**Files:**
- Create: `src-tauri/src/autostart.rs`
- Modify: `src-tauri/src/lib.rs:1-6`

- [ ] **Step 1: Write the failing test**

Add a test in `src-tauri/src/autostart.rs` that calls `should_sync_os_autostart()` and expects `false` in debug builds and `true` in release builds using matching `#[cfg]` assertions. Register the module with `mod autostart;` in `lib.rs`.

- [ ] **Step 2: Run the focused test to verify it fails**

Run `cargo test --manifest-path src-tauri/Cargo.toml autostart --lib`.

Expected: compilation fails because `should_sync_os_autostart` has not been implemented yet.

### Task 2: Implement and route the adapter

**Files:**
- Modify: `src-tauri/src/autostart.rs`
- Modify: `src-tauri/src/lib.rs:9-65`
- Modify: `src-tauri/src/commands/settings.rs:1-52`

- [ ] **Step 1: Implement the minimal adapter**

Implement `should_sync_os_autostart`, `sync`, and `read_enabled` with `cfg!(debug_assertions)`: debug `sync` is a no-op and debug `read_enabled` returns the SQLite value; release paths call `app.autolaunch().enable()`, `.disable()`, and `.is_enabled()`.

- [ ] **Step 2: Replace direct plugin calls**

Use `autostart::sync` in `lib.rs` setup and `commands/settings.rs` when the user changes the setting. Use `autostart::read_enabled` when returning settings. Remove direct `ManagerExt` imports from those files.

- [ ] **Step 3: Run the focused test to verify it passes**

Run `cargo test --manifest-path src-tauri/Cargo.toml autostart --lib`.

Expected: the adapter tests pass.

### Task 3: Verify the release artifact and repair the local registration

**Files:**
- No source files.

- [ ] **Step 1: Run all tests**

Run `cargo test --manifest-path src-tauri/Cargo.toml` and `npm test` from `goal-tracker`.

- [ ] **Step 2: Build release**

Run `npm run tauri build` and confirm the release executable is produced and does not contain `http://127.0.0.1:1430`.

- [ ] **Step 3: Repair the current Run entry**

Set `HKCU:\Software\Microsoft\Windows\CurrentVersion\Run\goal-tracker` to the quoted release executable path, then read it back and verify it no longer points to `target\\debug`.
