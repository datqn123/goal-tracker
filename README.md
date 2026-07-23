# Tauri + Vanilla

This template should help get you started developing with Tauri in vanilla HTML, CSS and Javascript.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)

## Todo workflow

The Todo board is a vertically stacked Kanban with three columns:

- **Cần làm** — default for new work
- **Đang làm** — actively being worked
- **Xong** — finished

Each task has one of three priorities: **High**, **Medium**, or **Low**.

Scheduling (assigning a date) is separate from board status. A Todo created
from the Board is scheduled for the local current day by default, so it
appears in Today and the current calendar week; users can later move it to
another date or remove its schedule in the edit dialog.

When upgrading from an older database, historic `open` and `backlog` tasks move into **Cần làm** while preserving metadata and schedule history.
