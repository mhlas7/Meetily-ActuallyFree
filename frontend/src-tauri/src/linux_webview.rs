//! Linux-only: recover the main window when WebKitGTK's web process dies.
//!
//! The UI runs in a separate WebKitWebProcess. If that process crashes or is
//! killed, the window freezes, but the Rust backend keeps recording. Nothing
//! reloads the page by default, so we reload it here. The frontend re-syncs its
//! recording state from the backend when it mounts (RecordingStateContext).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, Runtime};
use webkit2gtk::WebViewExt;

/// Stop auto-reloading if the page dies this many times within the window,
/// so a page that crashes on load can't spin in a reload loop.
const MAX_RELOADS: usize = 3;
const RELOAD_WINDOW: Duration = Duration::from_secs(60);

pub fn install_crash_recovery<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window("main") else {
        log::warn!("WebView crash recovery: no 'main' window, not installed");
        return;
    };

    let result = window.with_webview(|webview| {
        let recent: Mutex<Vec<Instant>> = Mutex::new(Vec::new());
        webview
            .inner()
            .connect_web_process_terminated(move |view, reason| {
                let now = Instant::now();
                let mut recent = recent.lock().unwrap_or_else(|e| e.into_inner());
                recent.retain(|t| now.duration_since(*t) < RELOAD_WINDOW);

                if recent.len() >= MAX_RELOADS {
                    log::error!(
                        "WebKit web process terminated ({:?}); {} reloads in the last {}s, \
                         not reloading again. The backend is still running; use the tray \
                         menu or restart the app.",
                        reason,
                        recent.len(),
                        RELOAD_WINDOW.as_secs()
                    );
                    return;
                }

                recent.push(now);
                log::error!(
                    "WebKit web process terminated ({:?}); reloading main window (attempt {}/{})",
                    reason,
                    recent.len(),
                    MAX_RELOADS
                );
                view.reload();
            });
    });

    match result {
        Ok(()) => log::info!("WebView crash recovery installed for main window"),
        Err(e) => log::error!("Failed to install WebView crash recovery: {}", e),
    }
}
