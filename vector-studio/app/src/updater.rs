//! Updates from the project's GitHub releases, through Velopack. The app looks for one at
//! launch (unless Help > Check for Updates Automatically is off) and from Help > Check for
//! Updates…, downloads it in the background, and installs it when the app quits. The title
//! bar's Restart to update installs it at once, after the usual unsaved-changes questions.
//!
//! Only installed copies update; a `cargo run` build has the update items disabled.

use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::app::AppState;

/// Where the releases, and the update feeds in them, are published.
pub const REPO_URL: &str = "https://github.com/Drivakos/vector-studio";
/// The Software Update window's title.
pub const WINDOW: &str = "Software Update";

/// What a check in the background found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateEvent {
    /// Nothing newer than the running version.
    UpToDate,
    /// A newer version is downloaded and ready to install.
    Ready { version: String },
    Failed(String),
}

/// Looks for, downloads and installs updates. The app uses [`VelopackUpdater`]; the
/// end-to-end tests script one.
pub trait Updater {
    /// Whether this copy can update itself: false when it was not installed.
    fn can_update(&self) -> bool;
    /// Look for an update and download it, in the background; `ctx` is woken when done.
    /// The result comes from [`Updater::poll`].
    fn start_check(&mut self, ctx: &egui::Context);
    /// The result of the last check, once it is in.
    fn poll(&mut self) -> Option<UpdateEvent>;
    /// Install the downloaded update once this process has exited; with `restart`, open
    /// the app again afterwards.
    fn apply_after_exit(&mut self, restart: bool) -> Result<(), String>;
}

type CheckResult = Result<Option<velopack::UpdateInfo>, String>;

/// Updates through Velopack's update manager, from [`REPO_URL`]'s releases.
pub struct VelopackUpdater {
    /// None when this copy was not installed.
    manager: Option<velopack::UpdateManager>,
    pending: Option<Receiver<CheckResult>>,
    ready: Option<velopack::UpdateInfo>,
}

impl VelopackUpdater {
    pub fn new() -> Self {
        let source = velopack::sources::GithubSource::new(REPO_URL, None, false);
        // Fails when the app was not installed by Velopack, which leaves updates off.
        let manager = velopack::UpdateManager::new(source, None, None)
            .inspect_err(|e| log::info!("updates off: {e}"))
            .ok();
        Self { manager, pending: None, ready: None }
    }
}

impl Default for VelopackUpdater {
    fn default() -> Self {
        Self::new()
    }
}

impl Updater for VelopackUpdater {
    fn can_update(&self) -> bool {
        self.manager.is_some()
    }

    fn start_check(&mut self, ctx: &egui::Context) {
        let Some(manager) = self.manager.clone() else { return };
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| {
                match manager.check_for_updates().map_err(|e| e.to_string())? {
                    velopack::UpdateCheck::UpdateAvailable(info) => {
                        manager.download_updates(&info, None).map_err(|e| e.to_string())?;
                        Ok(Some(*info))
                    }
                    velopack::UpdateCheck::NoUpdateAvailable | velopack::UpdateCheck::RemoteIsEmpty => Ok(None),
                }
            })();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.pending = Some(rx);
    }

    fn poll(&mut self) -> Option<UpdateEvent> {
        let rx = self.pending.as_ref()?;
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("the update check stopped".to_owned()),
        };
        self.pending = None;
        Some(match result {
            Ok(Some(info)) => {
                let version = info.TargetFullRelease.Version.clone();
                self.ready = Some(info);
                UpdateEvent::Ready { version }
            }
            Ok(None) => UpdateEvent::UpToDate,
            Err(e) => UpdateEvent::Failed(e),
        })
    }

    fn apply_after_exit(&mut self, restart: bool) -> Result<(), String> {
        let (Some(manager), Some(info)) = (&self.manager, &self.ready) else {
            return Err("no update is ready".to_owned());
        };
        // Quietly on quit; with its progress window when the person asked to restart.
        manager
            .wait_exit_then_apply_updates(&info.TargetFullRelease, !restart, restart, Vec::<String>::new())
            .map_err(|e| e.to_string())
    }
}

/// Where updating stands, for the title bar, the Help menu and the Software Update window.
#[derive(Default)]
pub struct UpdateState {
    /// The version downloaded and waiting to be installed.
    pub ready: Option<String>,
    /// A check is running.
    checking: bool,
    /// The launch check has been made (or skipped).
    launched: bool,
    /// The Software Update window is open (Help > Check for Updates…).
    window: bool,
    /// The last check's outcome, for the window.
    last: Option<UpdateEvent>,
    /// Restart to update was clicked: the app closes, after the unsaved-changes questions.
    pub restart_requested: bool,
}

/// Help > Check for Updates…: open the Software Update window and look for an update,
/// unless one is ready or a check is running already.
pub fn check_now(state: &mut AppState, ctx: &egui::Context) {
    state.update.window = true;
    if state.update.ready.is_none() && !state.update.checking {
        state.update.last = None;
        state.update.checking = true;
        state.updater.start_check(ctx);
    }
}

/// Each frame: the launch check, results coming in, and the Software Update window.
pub fn frame(ctx: &egui::Context, state: &mut AppState) {
    if !state.update.launched {
        state.update.launched = true;
        if state.prefs.check_updates && state.updater.can_update() {
            state.update.checking = true;
            state.updater.start_check(ctx);
        }
    }

    if state.update.checking
        && let Some(event) = state.updater.poll()
    {
        state.update.checking = false;
        // The title bar was drawn before the result came in: draw it again.
        ctx.request_repaint();
        match &event {
            UpdateEvent::Ready { version } => state.update.ready = Some(version.clone()),
            UpdateEvent::Failed(e) => log::warn!("update check failed: {e}"),
            UpdateEvent::UpToDate => {}
        }
        state.update.last = Some(event);
    }

    if state.update.window {
        window(ctx, state);
    }
}

fn window(ctx: &egui::Context, state: &mut AppState) {
    let current = env!("CARGO_PKG_VERSION");
    let mut open = true;
    let mut close = false;
    egui::Window::new(WINDOW)
        // Centred, so it does not cover the title bar's Restart to update.
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            if let Some(version) = &state.update.ready {
                ui.label(format!("Vector Studio {version} is ready to install."));
                ui.label("It installs when you quit Vector Studio.");
                ui.horizontal(|ui| {
                    if crate::a11y::window_button(ui, true, "Restart Now", WINDOW).clicked() {
                        state.update.restart_requested = true;
                        close = true;
                    }
                    if crate::a11y::window_button(ui, true, "Later", WINDOW).clicked() {
                        close = true;
                    }
                });
            } else {
                match &state.update.last {
                    _ if state.update.checking => {
                        ui.label("Checking for updates…");
                    }
                    Some(UpdateEvent::Failed(e)) => {
                        ui.label("Could not check for updates.");
                        ui.label(e);
                    }
                    _ => {
                        ui.label(format!("Vector Studio {current} is up to date."));
                    }
                }
                if crate::a11y::window_button(ui, true, "OK", WINDOW).clicked() {
                    close = true;
                }
            }
        });
    if !open || close {
        state.update.window = false;
    }
}

/// The app is about to close: install a downloaded update once it has, and open it again
/// afterwards if `restart`.
pub fn before_exit(state: &mut AppState, restart: bool) {
    if state.update.ready.is_some()
        && let Err(e) = state.updater.apply_after_exit(restart)
    {
        log::error!("could not install the update: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_that_was_not_installed_cannot_update() {
        let mut updater = VelopackUpdater::new();
        assert!(!updater.can_update());
        updater.start_check(&egui::Context::default());
        assert_eq!(updater.poll(), None, "no check was started");
        assert!(updater.apply_after_exit(false).is_err());
    }
}
