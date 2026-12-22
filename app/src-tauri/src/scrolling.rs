//! Keeps the page and its scrolling on one thread (Linux).
//!
//! WebKit scrolls a scrolling area, like the page beside the sidebar, on a thread
//! of its own ("async overflow scrolling"). In WebKitGTK 2.54 the page could lose
//! track of it: after scrolling, the page never drew again and no click worked,
//! while the scrolling itself went on. With that feature off, the page scrolls
//! itself and both always agree.
//!
//! The webkit2gtk crate doesn't have WebKit's feature list yet (it's in
//! WebKitGTK since 2.42), so the few functions for it are declared here.

use std::ffi::{CStr, c_char, c_int, c_void};

use glib::translate::ToGlibPtr;
use webkit2gtk::{WebView, WebViewExt};

const FEATURE: &CStr = c"AsyncOverflowScrolling";

// https://webkitgtk.org/reference/webkit2gtk/stable/struct.FeatureList.html
#[link(name = "webkit2gtk-4.1")]
unsafe extern "C" {
    fn webkit_settings_get_all_features() -> *mut c_void;
    fn webkit_feature_list_get_length(list: *mut c_void) -> usize;
    fn webkit_feature_list_get(list: *mut c_void, index: usize) -> *mut c_void;
    fn webkit_feature_list_unref(list: *mut c_void);
    fn webkit_feature_get_identifier(feature: *mut c_void) -> *const c_char;
    fn webkit_settings_set_feature_enabled(
        settings: *mut c_void,
        feature: *mut c_void,
        enabled: c_int,
    );
}

/// Turn async overflow scrolling off for this window's page.
pub fn on_the_page_itself(view: &WebView) {
    let Some(settings) = WebViewExt::settings(view) else {
        return;
    };
    let settings: *mut webkit2gtk::ffi::WebKitSettings = settings.to_glib_none().0;
    let mut found = false;
    // SAFETY: `settings` lives as long as the view. The list is ours until the
    // unref at the end, and its features and their names live as long as it does.
    unsafe {
        let list = webkit_settings_get_all_features();
        for index in 0..webkit_feature_list_get_length(list) {
            let feature = webkit_feature_list_get(list, index);
            if CStr::from_ptr(webkit_feature_get_identifier(feature)) == FEATURE {
                webkit_settings_set_feature_enabled(settings.cast(), feature, 0);
                found = true;
            }
        }
        webkit_feature_list_unref(list);
    }
    if !found {
        eprintln!("lockin: this WebKit has no switch for async scrolling, left as it is");
    }
}
