# Tauri + Vanilla

This template should help get you started developing with Tauri in vanilla HTML, CSS and Javascript.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)

## Todo workflow

The Todo board is a Kanban with four columns:

- **Backlog** — parked work
- **Todo** — ready to start
- **In Progress** — actively being worked
- **Done** — finished

Each task has one of three priorities: **High**, **Medium**, or **Low**.

Scheduling (assigning a date) is separate from board status — a task can sit in any column with or without a schedule date.

When upgrading from an older database, existing open tasks move into **Backlog** with **Medium** priority.
