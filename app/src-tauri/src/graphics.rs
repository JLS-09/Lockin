//! Settings for WebKit on computers with an NVIDIA card (Linux).
//!
//! WebKit can hang inside NVIDIA's driver while it paints new parts of a page:
//! you scroll down, the rest stays empty, and no click works any more. Painting
//! on the processor instead of the graphics card avoids that code. The graphics
//! card still puts the finished frame together, so animations stay smooth.

use std::path::Path;

/// (variable, value): each only when you didn't set it yourself.
const SETTINGS: [(&str, &str); 2] = [
    // Paint the page on the processor.
    ("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1"),
    // Tauri's advice for NVIDIA on Wayland (v2.tauri.app/develop/debug/linux-graphics).
    ("__NV_DISABLE_EXPLICIT_SYNC", "1"),
];

pub fn avoid_nvidia_hangs() {
    // Only there while NVIDIA's own driver is loaded.
    if !Path::new("/sys/module/nvidia").exists() {
        return;
    }
    for (name, value) in SETTINGS {
        if std::env::var_os(name).is_none() {
            // SAFETY: called first in `run`, before anything starts a second thread.
            unsafe { std::env::set_var(name, value) };
        }
    }
    eprintln!("lockin: NVIDIA driver found, painting the page on the processor");
}
