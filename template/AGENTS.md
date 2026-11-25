# Working on this desktop app

Build and test from this directory. Use the commands in `README.md` and the pinned `rust-toolchain.toml`. `src/main.rs` is the executable entry. `desktop_app::run` owns startup, native window setup, and error reporting.

- Keep mutable UI state in retained GPUI entities. Do not construct a new collection, chat composer, draft input, or provider task on every render.
- Add workspace commands to `src/shell/commands.rs` and their behavior to `Workspace::execute`. Reuse the action for buttons, keybindings, and the command palette. Preserve text editing and restore focus when a dialog or panel closes.
- Keep the sample records and provider replaceable. Inject a `chat::ChatProvider` at `ChatView::with_provider` in the shell, not inside the chat component. Do not put credentials, HTTP clients, or live tasks in serializable types.
- `settings.toml` belongs to the user. Keep settings reload transactional and preserve unrelated TOML when saving UI edits. `state.json` belongs to the workspace. Route state writes through `Store`, keep its version explicit, and do not overwrite files that fail to read.
- Scope colors to theme roles. Start a theme from `config/harbor.json`. To bundle a font, add its face, upstream notice, and checksum to `assets/fonts/` and register the bytes in `src/settings/theme.rs` before creating the window. Do not install fonts globally or fetch them at runtime.
- Use isolated temporary directories in tests. Drive real GPUI controls for focus, resize, and dialog regressions. Make the offline backend deterministic for state tests. Do not contact a model provider from CI.
