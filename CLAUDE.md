# Vector Studio

Native vector illustration app in Rust (egui + Vello) for macOS, and it must keep building on Windows 10/11. Code is in `vector-studio/`.

## Rules

- **Every feature and every change ships with an end-to-end test** in `vector-studio/app/tests/e2e/`, plus unit tests where they fit. See `vector-studio/TESTING.md` for the harness, the naming rules for accessible names, and the coverage table to update.
- Before calling work done: `cargo test --workspace` and `cargo clippy --workspace --all-targets`, both clean.
- Cargo needs `export PATH="/opt/homebrew/opt/rustup/bin:$PATH"`.
- Platform-specific code (paths, system tools, fonts, profiles) goes behind `#[cfg(...)]` with a Windows branch. A test that needs something only macOS has gets `#[cfg_attr(not(target_os = "macos"), ignore = "…")]`.

## Git flow

1. Every change starts on its own branch off an up-to-date `main`: `feat/<slug>`, `fix/<slug>` or `ci/<slug>`. Never commit or push to `main`.
2. When the work is done and checked locally, push the branch and open a pull request into `main` (`gh pr create --base main`).
3. CI (`.github/workflows/ci.yml`) runs on every pull request and on `main`:
   - **macOS**: `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` (end-to-end tests included, with libcdr installed).
   - **Windows**: the same clippy, which builds every target, and `cargo test --workspace --lib` (no GPU for the end-to-end tests).
4. A pull request merges only when CI is green. The user merges.
