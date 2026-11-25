# Working on the template

`template/` is the only app source. Edit it, not a generated checkout. The root workflow verifies generation; `template/.github/workflows/ci.yml` belongs to downstream apps. See `template/AGENTS.md` for Rust module ownership.

Run `./scripts/check-template` on macOS for changes to Rust sources, dependencies, assets, generator rules, or CI. For visual or keyboard changes also generate a fresh app and exercise the native window. Use `--data-dir` with a temporary directory for smoke tests so they cannot change a user's workspace.

`template/cargo-generate.toml` expands only `Cargo.toml` and `Cargo.lock`. Rust braces, GitHub Actions expressions, and binary fonts must pass through unchanged. Derive app identity from `CARGO_PKG_NAME` instead of inserting a template name into UI or filesystem paths.

To update dependencies, generate an app with a distinctive name, change the template manifest and its generated counterpart, then use Cargo to update the generated lockfile. Copy the resolved lockfile back, replacing **only** the application's `[[package]]` name with `{{project-name}}`. Run the generation check. Keep the normal and dev versions of `gpui-kit` identical; enable `test-support` only for tests.

Font files under `template/assets/fonts/` are redistributable third-party assets. Keep every corresponding notice, record the upstream revision when replacing a font, and verify the generated app registers it without installing anything on the user's system.
