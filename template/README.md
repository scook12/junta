# Desktop workspace

This is a standalone Rust app generated from Junta. The Cargo package name supplies the window title and the default storage directory. The UI uses native GPUI Kit controls; the example agent runs locally and sends no messages to a remote service.

## Open the workspace

Use macOS 15 or newer, Xcode Command Line Tools, and rustup. The toolchain file selects Rust 1.98.0, rustfmt, and Clippy.

```sh
cargo run --locked
```

Open **Commands** in the header or press **Cmd+K**. Search for **New record** and save a note or URL. The left panel holds the collection, the center shows the selection, and the right panel holds chat. Drag either divider to resize. Hide and reopen a panel to get its previous width back.

| Action | macOS shortcut |
| --- | --- |
| Search commands | Cmd+K |
| Create or edit a record | Cmd+N / Cmd+E |
| Toggle the collection or agent panel | Cmd+B / Cmd+Shift+B |
| Focus the collection or chat composer | Cmd+1 / Cmd+2 |
| Narrow or widen the collection | Cmd+Option+[ / Cmd+Option+] |
| Narrow or widen the agent panel | Cmd+Option+, / Cmd+Option+. |
| Open settings | Cmd+, |
| Reload settings and theme | Cmd+Shift+R |
| Quit | Cmd+Q |

In a record dialog, **Cmd+Enter** saves and **Esc** discards the draft. In chat, **Enter** sends and **Shift+Enter** adds a line. The offline reply counts the prompt's words and lines and suggests a title; the progress bar follows those tasks.

## Choose settings and a theme

Open **Settings** to change the appearance, interface font, monospace font, or speaker placement. **Save settings** writes to the active TOML file and applies the changes. External edits take effect on the next launch or **Reload settings and theme**. The app does not watch the filesystem.

To try the supplied settings without touching your regular workspace:

```sh
cargo run --locked -- --config ./config/settings.toml --data-dir "$(mktemp -d)"
```

`--config` selects a file, not a profile. Saving from the dialog updates that file. Relative theme paths resolve from the file's directory. `--data-dir` selects an independent workspace and, unless `--config` is supplied, its default settings location. An invalid reload reports the error and keeps the working settings. With no configuration file, the app follows the system appearance and uses system fonts.

To supply your own colors, copy [`config/harbor.json`](config/harbor.json), edit its light and dark color roles, and set `theme_path` in [the settings file](config/settings.toml). Omit `theme_path` to use Kit's built-in palettes.

The app registers Hack, Fira Code, Inter, and Atkinson Hyperlegible for its own process. It does not install fonts on your Mac. Font sources and redistribution notices travel with the files in `assets/fonts/`.

## Find your data

On macOS the default directory is `~/Library/Application Support/<package-name>/`. `settings.toml` holds preferences. `state.json` holds the layout, records, selected record, chat text, and task progress. The transcript is **local plaintext**, not encrypted. Do not use it to store credentials. Closing a window or quitting flushes pending changes. An interrupted response remains in the transcript and does not restart a request.

The app locks each data directory to one running writer. If it reports an unreadable or incompatible state file, quit and back up the file before repairing it. To open a clean workspace without changing the original, start with a new `--data-dir`.

## Make it your app

| To change | Start here |
| --- | --- |
| Header, splitters, keyboard focus | `src/shell/mod.rs`, `src/shell/layout.rs` |
| A palette command or shortcut | `src/shell/commands.rs` and `Workspace::execute` |
| The example collection and edit dialogs | `src/records/` |
| Chat presentation and provider events | `src/chat/` |
| The offline provider | `src/demo/` |
| File settings, theme application, or font registration | `src/settings.rs`, `config/`, `assets/` |
| Saved data or its version | `src/store.rs` |

To replace the offline agent, implement `chat::ChatProvider` and pass it to `ChatView::with_provider` in `Workspace::new`. Each call to `start` returns one request's stream of text, task updates, and a terminal result. The chat component owns the transcript and presentation; it does not import the demo backend.

Run the checks after changing the app:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked
```

Rust tests cover data and failure paths. GPUI test windows drive keyboard and pointer input on the production views. For changes to fonts, accessibility, native window behavior, or appearance, also open the actual app. [AGENTS.md](AGENTS.md) describes the module boundaries for contributors.
