//! The nudge card: a small always-on-top window in the top-right corner that
//! shows the daemon's `/card` page. It never takes focus: the window is
//! ordered front without becoming key (macOS) or shown without activation
//! (Windows), so typing keeps going to whatever the user was doing.
//!
//! Main thread only (tao/wry). Linux has no card; the caller falls back to an
//! OS notification when `open` fails.

use tao::event_loop::EventLoopWindowTarget;

/// Logical size of the card.
const WIDTH: f64 = 380.0;
const HEIGHT: f64 = 196.0;
/// Gap from the screen's top-right corner (clears the macOS menu bar).
const MARGIN_X: f64 = 16.0;
const MARGIN_Y: f64 = 40.0;

/// An open card. Dropping it closes the window.
pub struct CardWindow {
    #[cfg(any(target_os = "macos", windows))]
    _webview: wry::WebView,
    #[cfg(any(target_os = "macos", windows))]
    _window: tao::window::Window,
}

#[cfg(any(target_os = "macos", windows))]
pub fn open<T: 'static>(
    target: &EventLoopWindowTarget<T>,
    url: &str,
) -> anyhow::Result<CardWindow> {
    use tao::dpi::{LogicalPosition, LogicalSize};
    use tao::window::WindowBuilder;

    let mut builder = WindowBuilder::new()
        .with_title("Companion Cube")
        .with_inner_size(LogicalSize::new(WIDTH, HEIGHT))
        .with_resizable(false)
        .with_decorations(false)
        .with_always_on_top(true)
        .with_visible_on_all_workspaces(true)
        .with_focused(false);

    if let Some(mon) = target.primary_monitor() {
        let scale = mon.scale_factor();
        let pos = mon.position().to_logical::<f64>(scale);
        let size = mon.size().to_logical::<f64>(scale);
        builder = builder.with_position(LogicalPosition::new(
            pos.x + size.width - WIDTH - MARGIN_X,
            pos.y + MARGIN_Y,
        ));
    }

    #[cfg(windows)]
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        builder = builder.with_skip_taskbar(true);
    }

    let window = builder.build(target)?;
    let webview = wry::WebViewBuilder::new()
        .with_url(url)
        // First click on a non-key window acts instead of only focusing it.
        .with_accept_first_mouse(true)
        .with_focused(false)
        .build(&window)?;

    Ok(CardWindow {
        _webview: webview,
        _window: window,
    })
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn open<T: 'static>(
    _target: &EventLoopWindowTarget<T>,
    _url: &str,
) -> anyhow::Result<CardWindow> {
    anyhow::bail!("nudge card is not supported on this platform")
}
