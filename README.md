# Junta desktop starter

Generate a standalone, keyboard-first Rust desktop app built on [GPUI Kit](https://github.com/longbridge/gpui-kit). The example pairs an editable collection with an offline agent conversation. Replace either without rebuilding the shell. Generated apps do not depend on this repository.

## Start an app

Use macOS 15 or later, Xcode Command Line Tools, and [rustup](https://rustup.rs/). Install the generator once:

```sh
cargo install cargo-generate --version 0.23.5 --locked
```

From this checkout:

```sh
cargo generate --path ./template --name my-app --destination ..
cd ../my-app
cargo run --locked
```

From the published repository, use `cargo generate --git https://github.com/scook12/junta.git template --name my-app`. Add `--revision <commit>` to use a particular version.

Press **Cmd+K** and choose **New record**. Use **Cmd+2** to focus chat and send a message to the offline demo. Both side panels resize by dragging and can be hidden independently. Records, their selection, panel layout, and the conversation are local to this generated app.

The generated [README](template/README.md) covers settings, themes, fonts, keyboard commands, storage, and replacing the demo. [AGENTS.md](AGENTS.md) describes how to change the template itself. macOS is the supported target; this repository does not certify Windows or Linux builds.

## Check a template change

```sh
./scripts/check-template
```

The script creates a clean, named app outside the checkout. It verifies the bundled fonts and notices, checks formatting, runs Clippy with warnings denied, exercises Rust and GPUI interaction tests, and builds the binary using the generated lockfile. The root CI runs this same command. The CI copied into a new app runs Cargo directly. Do not run Cargo inside `template/`; its manifest and lockfile contain generator variables.

## License

Junta is licensed under the [MIT License](LICENSE). Generated apps include the starter code's notice in `LICENSE-Junta`. The bundled fonts retain their [upstream licenses](template/assets/fonts/README.md).
