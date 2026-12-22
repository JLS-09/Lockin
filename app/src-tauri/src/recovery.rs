//! Keeps the window alive when its page process dies (Linux).
//!
//! WebKit draws the page in a separate process. When that process crashes (a bug
//! in WebKit or the graphics driver) or hangs, the window stays on its last
//! frame: nothing scrolls, no button works. This notices it, says why in the
//! app's output, and loads the page again. Nothing is lost: everything is in
//! the database, and the daemon runs a study session on its own.

use std::cell::RefCell;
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

/// Runs in the page: asks for a new frame and answers how many it has drawn so
/// far, or -1 while the window isn't in front (then it may draw nothing).
const SIGN_OF_LIFE: &str = "(() => {
    requestAnimationFrame(() => (window.lockinFrames = (window.lockinFrames ?? 0) + 1));
    return document.hasFocus() ? (window.lockinFrames ?? 0) : -1;
})()";

/// What the page last showed of itself.
struct Pulse {
    /// When the question that's still open was asked, if there is one.
    asked: Option<Instant>,
    /// The number of frames in the last answer, and since when it's the same.
    frames: i64,
    since: Instant,
}

/// Ask the page for a sign of life every few seconds, and stop its process when
/// it's stuck, which ends in `reload_after_a_crash`. Two kinds of stuck: no
/// answer at all, or answers but no new frames (the page runs, but nothing it
/// does shows). WebKit has its own signal for a hanging page, but it doesn't
/// come for every kind of hang.
fn stop_when_hanging(view: &WebView) {
    let pulse = Rc::new(RefCell::new(Pulse {
        asked: None,
        frames: -1,
        since: Instant::now(),
    }));
    let view = view.clone();
    glib::timeout_add_seconds_local(ASK_SECONDS, move || {
        let mut now = pulse.borrow_mut();
        let silent = now.asked.is_some_and(|at| at.elapsed() > HANG);
        // Only after it has drawn something: a page that was just loaded while
        // the screen is off must not be loaded over and over.
        let frozen = now.frames > 0 && now.since.elapsed() > HANG;
        if silent || frozen {
            let why = if silent {
                "doesn't answer"
            } else {
                "doesn't draw"
            };
            eprintln!("lockin: the page {why} any more, stopping its process");
            now.asked = None;
            now.frames = -1;
            drop(now);
            view.terminate_web_process();
        } else if now.asked.is_none() {
            now.asked = Some(Instant::now());
            drop(now);
            let pulse = pulse.clone();
            let answer = move |result: Result<_, glib::Error>| {
                let mut pulse = pulse.borrow_mut();
                pulse.asked = None;
                // An error is an answer too, just without a number.
                let frames = result
                    .ok()
                    .and_then(|value: javascriptcore::Value| value.to_string().parse().ok())
                    .unwrap_or(-1);
                if frames != pulse.frames {
                    pulse.frames = frames;
                    pulse.since = Instant::now();
                }
            };
            view.evaluate_javascript(SIGN_OF_LIFE, None, None, None::<&gio::Cancellable>, answer);
        }
        glib::ControlFlow::Continue
    });
}
