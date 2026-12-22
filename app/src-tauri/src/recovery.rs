//! Loads the page again when its process crashes (Linux).
//!
//! WebKit draws the page in a separate process. When that one crashes, the
//! window would stay on its last frame until you start Lockin again. Nothing is
//! lost by loading the page again: everything is in the database, and the daemon
//! runs a study session on its own.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use webkit2gtk::{WebView, WebViewExt};

/// Reload at most this many times within `WINDOW`: a page that crashes again
/// each time it loads mustn't keep the computer busy forever.
const MAX_RELOADS: usize = 3;
const WINDOW: Duration = Duration::from_secs(60);

pub fn reload_after_a_crash(view: &WebView) {
    let reloads: RefCell<Vec<Instant>> = RefCell::default();
    view.connect_web_process_terminated(move |view, reason| {
        eprintln!("lockin: the page process stopped ({reason:?}), loading the page again");
        let mut reloads = reloads.borrow_mut();
        reloads.retain(|at| at.elapsed() < WINDOW);
        if reloads.len() >= MAX_RELOADS {
            eprintln!("lockin: it keeps stopping, so the page stays closed. Start Lockin again.");
            return;
        }
        reloads.push(Instant::now());
        view.reload();
    });
}
