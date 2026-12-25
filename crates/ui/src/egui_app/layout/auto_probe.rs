//! Test-only probe of the Auto rows (#6888): each `auto_opt` row a frame
//! draws, with its row label and the seed the page handed it, so a test
//! can pin which law each page asks for. Off until a test starts it.
//! Provenance: our own test seam over the form helpers.

use std::cell::RefCell;

use camcraft_app::operation::Seed;

thread_local! {
    static ROWS: RefCell<Option<Vec<(String, Seed)>>> = const { RefCell::new(None) };
}

/// Notes one drawn Auto row, if a test is listening on this thread.
pub(crate) fn record(label: &str, seed: &Seed) {
    ROWS.with(|r| {
        if let Some(rows) = r.borrow_mut().as_mut() {
            rows.push((label.to_owned(), seed.clone()));
        }
    });
}

/// Starts listening on this thread, dropping any earlier rows.
pub(crate) fn start() {
    ROWS.with(|r| *r.borrow_mut() = Some(Vec::new()));
}

/// The rows drawn since [`start`], and stops listening.
pub(crate) fn take() -> Vec<(String, Seed)> {
    ROWS.with(|r| r.borrow_mut().take().unwrap_or_default())
}
