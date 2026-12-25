//! Project donation link (#2385): since #5232 a pill in the application
//! bar (`panes/app_bar.rs`).
//! Provenance: our own UI; the link comes from .github/FUNDING.yml.

use egui::Ui;

use super::browser_open;
use crate::state::State;

/// The project funding link, also published in README.md and FUNDING.yml.
pub(super) const DONATION_URL: &str = "https://ko-fi.com/camcraft";

fn result_id() -> egui::Id {
    egui::Id::unique("donate-browser-result")
}

/// The native worker reports back without holding or changing the document.
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(super) fn record_result(ctx: &egui::Context, result: Result<(), String>) {
    browser_open::record_result(ctx, result_id(), result);
}

/// The link's name: the application bar's pill and its AccessKit label.
pub(super) const DONATE: &str = "Donate";
/// The pill's hover text.
pub(super) const TIP: &str = "Support CamCraft";

/// Turn the browser worker's answer into the status line. Runs each frame
/// while the application bar is drawn, so a late answer still lands.
pub(super) fn poll(ctx: &egui::Context, state: &mut State) {
    if let Some(result) = browser_open::take_result(ctx, result_id()) {
        match result {
            Ok(()) => *state.status = "Donate: Opened the donation link in the browser".into(),
            Err(error) => {
                *state.status =
                    format!("Donate: Could not open the browser: {error}. Open {DONATION_URL}");
                diag_warn!("{}", state.status);
            }
        }
    }
}

/// Open the donation link: a new tab in the browser build, the system
/// browser on the desktop. No document change.
pub(super) fn open(ui: &Ui, state: &State) {
    browser_open::open(ui, state.browser_build, "donate-browser", result_id(), DONATION_URL);
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::super::browser_open::run_launcher;
    use std::process::{Command, Stdio};

    fn test_launcher() -> Command {
        let mut command = Command::new(std::env::current_exe().expect("test executable"));
        command.stdout(Stdio::null()).stderr(Stdio::null());
        command
    }

    #[test]
    fn donate_launcher_refuses_a_missing_executable() {
        let missing = std::env::temp_dir().join(format!(
            "camcraft-missing-donate-launcher-{}",
            std::process::id()
        ));
        assert!(!missing.exists(), "the fixture path must not be executable");
        assert!(run_launcher(&mut Command::new(missing)).is_err());
    }

    #[test]
    fn donate_launcher_reports_a_nonzero_exit() {
        let error = run_launcher(test_launcher().arg("--bad-option-2385"))
            .expect_err("the launcher rejected its arguments");
        assert!(error.contains("browser launcher"));
    }

    #[test]
    fn donate_launcher_accepts_a_successful_exit() {
        assert!(run_launcher(test_launcher().arg("--list")).is_ok());
    }
}
