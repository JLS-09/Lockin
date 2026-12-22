//! Keeps the window alive when its page process dies (Linux).
//!
//! WebKit draws the page in a separate process. When that process crashes (a bug
//! in WebKit or the graphics driver) or hangs, the window stays on its last
//! frame: nothing scrolls, no button works. This notices it, says why in the
//! app's output, and loads the page again. Nothing is lost: everything is in
//! the database, and the daemon runs a study session on its own.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use webkit2gtk::{WebView, WebViewExt};

/// How often the page is asked for a sign of life...
const ASK_SECONDS: u32 = 5;
/// ...and how long it may stay silent before it counts as hanging.
const HANG: Duration = Duration::from_secs(15);
/// Reload at most this many times within `WINDOW`: a page that crashes again
/// each time it loads mustn't keep the computer busy forever.
const MAX_RELOADS: usize = 3;
const WINDOW: Duration = Duration::from_secs(60);

pub fn watch(view: &WebView) {
    reload_after_a_crash(view);
    stop_when_hanging(view);
}

fn reload_after_a_crash(view: &WebView) {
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

/// Ask the page to run an empty script every few seconds. When the answer
/// doesn't come for `HANG`, its process is stopped, which ends in
/// `reload_after_a_crash`. (WebKit has its own signal for a hanging page, but
/// it doesn't come for every kind of hang.)
fn stop_when_hanging(view: &WebView) {
    // When the question that's still open was asked, if there is one.
    let asked: Rc<Cell<Option<Instant>>> = Rc::default();
    let view = view.clone();
    glib::timeout_add_seconds_local(ASK_SECONDS, move || {
        match asked.get() {
            Some(at) if at.elapsed() > HANG => {
                eprintln!("lockin: the page process hangs, stopping it");
                asked.set(None);
                view.terminate_web_process();
            }
            Some(_) => {} // Still waiting for the answer.
            None => {
                asked.set(Some(Instant::now()));
                let answered = asked.clone();
                // Any answer will do, an error too: then the page is alive.
                view.evaluate_javascript("0", None, None, None::<&gio::Cancellable>, move |_| {
                    answered.set(None)
                });
            }
        }
        glib::ControlFlow::Continue
    });
}
