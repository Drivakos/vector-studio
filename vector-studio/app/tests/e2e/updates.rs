//! Updates: the launch check, Help > Check for Updates…, the title bar's Restart to update,
//! and installing on quit. The updater is scripted; the window and menus are real.

use vector_studio::files::Unsaved;
use vector_studio::updater::UpdateEvent;

use crate::support::E2e;

fn ready(version: &str) -> UpdateEvent {
    UpdateEvent::Ready { version: version.to_owned() }
}

const CHECK: [&str; 2] = ["Help", "Check for Updates…"];
const AUTOMATIC: [&str; 2] = ["Help", "Check for Updates Automatically"];

#[test]
fn a_downloaded_update_installs_and_reopens_from_the_title_bar() {
    let mut app = E2e::installed([ready("9.9.9")]);
    assert_eq!(app.script.borrow().updates.checks, 1, "checks at launch");
    assert!(app.exists("Restart to update"));
    assert!(app.script.borrow().updates.applied.is_empty(), "nothing installs until asked");

    app.click("Restart to update");
    assert_eq!(app.script.borrow().updates.applied, [true], "installs, then opens the app again");
}

#[test]
fn restart_to_update_asks_about_unsaved_changes_first() {
    let mut app = E2e::installed([ready("9.9.9")]);
    app.draw_rect(10.0, 10.0, 60.0, 60.0);
    app.script.borrow_mut().unsaved.extend([Unsaved::Cancel, Unsaved::Discard]);

    app.click("Restart to update");
    assert_eq!(app.script.borrow().shown, ["Unsaved changes"]);
    assert!(app.script.borrow().updates.applied.is_empty(), "Cancel keeps the app open");
    assert!(app.exists("Restart to update"), "and the update waiting");

    app.click("Restart to update");
    assert_eq!(app.script.borrow().updates.applied, [true], "Discard goes on with the restart");
}

#[test]
fn quitting_installs_a_downloaded_update_without_reopening() {
    let mut app = E2e::installed([ready("9.9.9")]);
    app.close_window();
    assert_eq!(app.script.borrow().updates.applied, [false]);
}

#[test]
fn with_no_update_there_is_no_button_and_quitting_installs_nothing() {
    let mut app = E2e::installed([UpdateEvent::UpToDate]);
    assert_eq!(app.script.borrow().updates.checks, 1);
    assert!(!app.exists("Restart to update"));
    app.close_window();
    assert!(app.script.borrow().updates.applied.is_empty());
}

#[test]
fn check_for_updates_shows_what_each_check_found() {
    let results = [UpdateEvent::UpToDate, UpdateEvent::Failed("the network is offline".to_owned())];
    let mut app = E2e::installed_with(results, |s| s.prefs.check_updates = false);
    assert_eq!(app.script.borrow().updates.checks, 0, "no launch check when it is turned off");

    app.menu(&CHECK);
    assert!(app.exists(&format!("Vector Studio {} is up to date.", env!("CARGO_PKG_VERSION"))));
    app.click("OK (Software Update)");
    assert!(!app.exists("OK (Software Update)"), "OK closes the window");

    app.menu(&CHECK);
    assert!(app.exists("Could not check for updates."));
    assert!(app.exists("the network is offline"), "says why");
    app.click("OK (Software Update)");

    // The next check is still running when the window opens...
    app.menu(&CHECK);
    assert!(app.exists("Checking for updates…"));
    assert_eq!(app.script.borrow().updates.checks, 3);
    // ...finds an update and downloads it...
    app.script.borrow_mut().updates.results.push_back(UpdateEvent::Downloading { version: "9.9.9".to_owned() });
    app.run();
    assert!(app.exists("Downloading Vector Studio 9.9.9…"));
    assert!(!app.exists("Restart to update"), "not before the download is done");
    // ...which finishes.
    app.script.borrow_mut().updates.results.push_back(ready("9.9.9"));
    app.run();
    assert!(app.exists("Vector Studio 9.9.9 is ready to install."));
    assert!(app.exists("Restart to update"), "the title bar offers it too");

    app.click("Later (Software Update)");
    assert!(!app.exists("Later (Software Update)"));
    assert!(app.script.borrow().updates.applied.is_empty(), "Later leaves it for when the app quits");

    app.menu(&CHECK);
    assert_eq!(app.script.borrow().updates.checks, 3, "a downloaded update needs no new check");
    app.click("Restart Now (Software Update)");
    assert_eq!(app.script.borrow().updates.applied, [true]);
}

#[test]
fn automatic_checks_turn_off_and_stay_off_through_reset_workspace() {
    let mut app = E2e::installed([UpdateEvent::UpToDate]);
    assert!(app.state().prefs.check_updates, "on by default");

    app.menu(&AUTOMATIC);
    assert!(!app.state().prefs.check_updates);
    app.menu(&["Window", "Reset Workspace"]);
    assert!(!app.state().prefs.check_updates, "a setting, not part of the workspace");

    app.menu(&AUTOMATIC);
    assert!(app.state().prefs.check_updates);
}

#[test]
fn a_copy_that_was_not_installed_cannot_update() {
    let mut app = E2e::new();
    assert!(!app.menu_enabled(&CHECK));
    assert!(!app.menu_enabled(&AUTOMATIC));
    assert_eq!(app.script.borrow().updates.checks, 0, "no launch check");

    let mut app = E2e::installed([]);
    assert!(app.menu_enabled(&CHECK));
    assert!(app.menu_enabled(&AUTOMATIC));
}

#[test]
fn a_failed_restart_says_why_and_keeps_the_app_open() {
    let mut app = E2e::installed([ready("9.9.9")]);
    app.script.borrow_mut().updates.apply_error = Some("the disk is full".to_owned());

    app.click("Restart to update");
    assert_eq!(app.script.borrow().errors, ["Could not install the update: the disk is full"]);
    assert!(app.exists("Restart to update"), "still open, with the update still waiting");

    // Quitting tries again, quietly, and closes whatever happens.
    app.close_window();
    assert_eq!(app.script.borrow().updates.applied, [true, false]);
    assert_eq!(app.script.borrow().errors.len(), 1, "no message on the way out");
}

#[test]
fn an_update_downloaded_during_full_screen_preview_installs_on_quit() {
    // The launch check is still running when the preview starts.
    let mut app = E2e::installed([]);
    app.menu(&["View", "Full-Screen Preview"]);
    assert!(app.state().preview.is_some());

    app.script.borrow_mut().updates.results.push_back(ready("9.9.9"));
    app.run();
    app.close_window();
    assert_eq!(app.script.borrow().updates.applied, [false]);
}

#[test]
fn a_download_that_finishes_as_the_app_quits_still_installs() {
    let mut app = E2e::installed([]);
    // Both news arrive at once, in the frame that handles the close.
    let downloading = UpdateEvent::Downloading { version: "9.9.9".to_owned() };
    app.script.borrow_mut().updates.results.extend([downloading, ready("9.9.9")]);
    app.close_window();
    assert_eq!(app.script.borrow().updates.applied, [false]);
}
