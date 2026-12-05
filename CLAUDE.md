# Vector Studio

Native vector illustration app in Rust (egui + Vello). macOS is the main platform; it must keep building on Windows 10/11 and Linux (X11 and Wayland). Code is in `vector-studio/`.

## Rules

- **Every feature and every change ships with an end-to-end test** in `vector-studio/app/tests/e2e/`, plus unit tests where they fit. See `vector-studio/TESTING.md` for the harness, the naming rules for accessible names, and the coverage table to update.
- Before calling work done: `cargo test --workspace` and `cargo clippy --workspace --all-targets`, both clean.
- Cargo needs `export PATH="/opt/homebrew/opt/rustup/bin:$PATH"`.
- Platform-specific code (paths, system tools, fonts, profiles) goes behind `#[cfg(...)]` with a branch for Windows and for Linux (`not(any(target_os = "macos", windows))`, or `not(windows)` when the macOS code also suits Linux). A test that needs something only macOS has gets `#[cfg_attr(not(target_os = "macos"), ignore = "…")]`.

## Git flow

1. Every change starts on its own branch off an up-to-date `main`: `feat/<slug>`, `fix/<slug>`, `ci/<slug>` or `docs/<slug>`. Never commit or push to `main`.
2. When the work is done and checked locally, push the branch and open a pull request into `main` (`gh pr create --base main`). One pull request per change.
3. CI (`.github/workflows/ci.yml`) runs on every pull request and on `main`:
   - **macOS**: `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` (end-to-end tests included, with libcdr installed).
   - **Windows**: the same clippy, which builds every target, and `cargo test --workspace --lib` (no GPU for the end-to-end tests).
   - **Linux** (Ubuntu): the same as Windows, with libcdr installed (`LIBCDR_PREFIX=/usr`, `LIBREVENGE_PREFIX=/usr`).
   - **Package**: on `ci/` branch pull requests and version tags only, after the three above pass. Builds the macOS `.app` and the Linux folder with `.github/scripts/package-*.sh`, then Velopack's `vpk` turns them and the Windows `.exe` into installers (`.pkg`, `Setup.exe`, AppImage), portable zips, update packages and update feeds. The macOS and Linux downloads carry libcdr's libraries; the Windows one has no CorelDRAW import. Keep `vpk`'s version in `ci.yml` equal to the `velopack` crate's in `app/Cargo.toml`.
4. A pull request merges only when CI is green. The user merges.

## Releases

A pushed tag `vX.Y.Z` publishes a GitHub release with every platform's installers, update packages and update feeds. The tag must equal `version` in `[workspace.package]` of `vector-studio/Cargo.toml`, or the package jobs fail and nothing is published. Bump the version in a pull request first, then tag the merge commit on `main`. Installed copies update themselves from these releases (`app/src/updater.rs`), so a published release reaches every installed copy at its next launch. Only tag or push a tag when the user asks.
