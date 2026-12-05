//! Updates from the project's GitHub releases, through Velopack. The app looks for one at
//! launch (unless Help > Check for Updates Automatically is off) and from Help > Check for
//! Updates…, downloads it in the background, and installs it when the app quits. The title
//! bar's Restart to update installs it at once, after the usual unsaved-changes questions.
//!
//! Only installed copies update; a `cargo run` build has the update items disabled.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use crate::app::AppState;

/// Where the releases, and the update feeds in them, are published.
pub const REPO_URL: &str = "https://github.com/Drivakos/vector-studio";
/// The Software Update window's title.
pub const WINDOW: &str = "Software Update";
/// A check with no answer from the update server after this long has stalled: it counts as
/// failed, so the person can try again. Velopack's GitHub source sets no HTTP timeout of its
/// own. The download that follows has no limit: Velopack reports its progress only in 5%
/// steps, which a slow but healthy download can take minutes to make.
pub const STALL: Duration = Duration::from_secs(120);

/// What a check in the background found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateEvent {
    /// Nothing newer than the running version.
    UpToDate,
    /// A newer version was found and is downloading; `Ready` or `Failed` follows.
    Downloading { version: String },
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

/// What the background check sends back.
#[derive(Debug, PartialEq)]
enum Message<T> {
    /// It found this version and started downloading it.
    Downloading(String),
    Done(Result<T, String>),
}

/// A check running in the background.
struct Pending<T> {
    messages: Receiver<Message<T>>,
    started: Instant,
    downloading: bool,
}

impl<T> Pending<T> {
    fn new(messages: Receiver<Message<T>>, now: Instant) -> Self {
        Self { messages, started: now, downloading: false }
    }

    /// The next message, if one came in. A check that stopped, or got no answer for
    /// [`STALL`] before its download began, failed.
    fn poll(&mut self, now: Instant) -> Option<Message<T>> {
        match self.messages.try_recv() {
            Ok(message) => {
                self.downloading |= matches!(message, Message::Downloading(_));
                Some(message)
            }
            Err(TryRecvError::Disconnected) => Some(Message::Done(Err("the update check stopped".to_owned()))),
            Err(TryRecvError::Empty) if !self.downloading && now.duration_since(self.started) >= STALL => {
                Some(Message::Done(Err(format!("no answer from the update server in {} seconds", STALL.as_secs()))))
            }
            Err(TryRecvError::Empty) => None,
        }
    }
}

/// Updates through Velopack's update manager, from [`REPO_URL`]'s releases.
pub struct VelopackUpdater {
    /// None when this copy was not installed.
    manager: Option<velopack::UpdateManager>,
    pending: Option<Pending<Option<velopack::UpdateInfo>>>,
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
            let send = |message| {
                let _ = tx.send(message);
                ctx.request_repaint();
            };
            let result = (|| {
                match manager.check_for_updates().map_err(|e| e.to_string())? {
                    velopack::UpdateCheck::UpdateAvailable(info) => {
                        send(Message::Downloading(info.TargetFullRelease.Version.clone()));
                        manager.download_updates(&info, None).map_err(|e| e.to_string())?;
                        Ok(Some(*info))
                    }
                    velopack::UpdateCheck::NoUpdateAvailable | velopack::UpdateCheck::RemoteIsEmpty => Ok(None),
                }
            })();
            send(Message::Done(result));
        });
        // A stalled thread is left to finish or fail on its own; its answer is no longer wanted.
        self.pending = Some(Pending::new(rx, Instant::now()));
    }

    fn poll(&mut self) -> Option<UpdateEvent> {
        let result = match self.pending.as_mut()?.poll(Instant::now())? {
            Message::Downloading(version) => return Some(UpdateEvent::Downloading { version }),
            Message::Done(result) => result,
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
    poll(ctx, state);
    if state.update.window {
        window(ctx, state);
    }
}

/// The launch check and results coming in, without the window: also run in Full-Screen
/// Preview, so an update downloaded there still installs on quit.
pub fn poll(ctx: &egui::Context, state: &mut AppState) {
    if !state.update.launched {
        state.update.launched = true;
        if state.prefs.check_updates && state.updater.can_update() {
            state.update.checking = true;
            state.updater.start_check(ctx);
        }
    }

    // Every message waiting, so a download that finished just as the app quits is not missed.
    while state.update.checking
        && let Some(event) = state.updater.poll()
    {
        // The title bar was drawn before the result came in: draw it again.
        ctx.request_repaint();
        match &event {
            UpdateEvent::Downloading { .. } => {}
            UpdateEvent::Ready { version } => state.update.ready = Some(version.clone()),
            UpdateEvent::Failed(e) => log::warn!("update check failed: {e}"),
            UpdateEvent::UpToDate => {}
        }
        state.update.checking = matches!(event, UpdateEvent::Downloading { .. });
        state.update.last = Some(event);
    }
    if state.update.checking {
        // Look again now and then, so a stalled check is noticed without any input.
        ctx.request_repaint_after(Duration::from_secs(5));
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
                    Some(UpdateEvent::Downloading { version }) if state.update.checking => {
                        ui.label(format!("Downloading Vector Studio {version}…"));
                    }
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
/// afterwards if `restart`. An error means the update will not be installed.
pub fn before_exit(state: &mut AppState, restart: bool) -> Result<(), String> {
    if state.update.ready.is_none() {
        return Ok(());
    }
    state.updater.apply_after_exit(restart).inspect_err(|e| log::error!("could not install the update: {e}"))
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

    #[test]
    fn a_check_with_no_answer_fails_but_a_download_has_no_limit() {
        let start = Instant::now();
        let (tx, messages) = mpsc::channel::<Message<u32>>();
        let mut pending = Pending::new(messages, start);
        assert_eq!(pending.poll(start + STALL - Duration::from_secs(1)), None, "still within the limit");
        let failed = pending.poll(start + STALL).expect("stalled");
        assert!(matches!(failed, Message::Done(Err(e)) if e.contains("no answer")));

        let (tx2, messages) = mpsc::channel();
        let mut pending = Pending::new(messages, start);
        tx2.send(Message::Downloading("9.9.9".to_owned())).unwrap();
        assert_eq!(pending.poll(start), Some(Message::Downloading("9.9.9".to_owned())));
        assert_eq!(pending.poll(start + STALL * 10), None, "a slow download keeps going");
        tx2.send(Message::Done(Ok(7))).unwrap();
        assert_eq!(pending.poll(start + STALL * 10), Some(Message::Done(Ok(7))));
        drop(tx);
    }

    #[test]
    fn a_check_whose_thread_ended_without_an_answer_failed() {
        let (tx, messages) = mpsc::channel::<Message<u32>>();
        let mut pending = Pending::new(messages, Instant::now());
        drop(tx);
        assert!(matches!(pending.poll(Instant::now()), Some(Message::Done(Err(_)))));
    }
}
