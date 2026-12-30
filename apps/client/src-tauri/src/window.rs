//! The main window: its size, its theme and the moment when it appears.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use lg_app::{App, Setting, Theme, WindowSize};
use tauri::{
    AppHandle, LogicalSize, Manager, Runtime, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tokio::sync::watch;

/// Name of the main window in `tauri.conf.json`.
const MAIN: &str = "main";
/// The interface shows the window when its first colors and texts are right. If it never does, the window
/// appears after this time, so that an error is visible.
const LONGEST_WAIT: Duration = Duration::from_secs(3);

/// The interface decides about the end after the person closes the window. If it does not answer, the window closes
/// after this time.
const LONGEST_SILENCE: Duration = Duration::from_secs(5);

/// What happens with the end of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// The interface never waited for it, so it has nothing to store.
    Unwatched,
    /// The window is open, and the interface wants to know when the person closes it.
    Watched,
    /// The person closed the window at this moment, and the interface has not answered.
    Asked(Instant),
}

/// What the window does when the person closes it.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// It closes at once.
    Close,
    /// It waits for the interface since this moment.
    Wait(Instant),
    /// It already waits.
    Waits,
}

/// The one owner of [`End`].
#[derive(Debug)]
struct Closing(watch::Sender<End>);

impl Closing {
    fn new() -> Self {
        Self(watch::Sender::new(End::Unwatched))
    }

    /// Ends when the person closes the window.
    async fn wait(&self) {
        self.0
            .send_if_modified(|end| replace(end, End::Unwatched, End::Watched));
        let mut end = self.0.subscribe();
        // It fails only without a sender, and this is the sender.
        let _ = end.wait_for(|end| matches!(end, End::Asked(_))).await;
    }

    /// The person closes the window.
    fn ask(&self, now: Instant) -> Answer {
        if self
            .0
            .send_if_modified(|end| replace(end, End::Watched, End::Asked(now)))
        {
            return Answer::Wait(now);
        }
        match *self.0.borrow() {
            End::Asked(_) => Answer::Waits,
            End::Unwatched | End::Watched => Answer::Close,
        }
    }

    /// The interface answered, so the window stays open.
    fn stay(&self) {
        self.0.send_if_modified(|end| {
            let is_asked = matches!(end, End::Asked(_));
            if is_asked {
                *end = End::Watched;
            }
            is_asked
        });
    }

    /// The interface has not answered since this moment.
    fn is_silent(&self, since: Instant) -> bool {
        *self.0.borrow() == End::Asked(since)
    }
}

/// Changes one state into another one. Gives whether it was there.
fn replace(end: &mut End, from: End, to: End) -> bool {
    let is_there = *end == from;
    if is_there {
        *end = to;
    }
    is_there
}

/// The last size that the window had while it did not fill the screen.
#[derive(Debug, Default)]
struct FreeSize(Mutex<Option<LogicalSize<u32>>>);

impl FreeSize {
    fn get(&self) -> Option<LogicalSize<u32>> {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn set(&self, size: LogicalSize<u32>) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(size);
    }
}

/// Creates the main window with the size and the theme of the last time. It stays hidden until [`show`].
///
/// # Errors
///
/// Fails if the configuration has no main window or the system cannot create it.
pub fn create(app: &AppHandle, theme: Theme, last: Option<WindowSize>) -> tauri::Result<()> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN)
        .ok_or(tauri::Error::WindowNotFound)?
        .clone();
    let mut builder = WebviewWindowBuilder::from_config(app, &config)?
        .theme(native_theme(theme))
        // The web view of Windows keeps typed texts in a place of its own, and "Delete everything" would not reach them.
        .general_autofill_enabled(false);
    let screen = app
        .primary_monitor()?
        .or(app.available_monitors()?.into_iter().next())
        .map(|monitor| monitor.size().to_logical::<f64>(monitor.scale_factor()));
    app.manage(FreeSize::default());
    app.manage(Closing::new());
    if let Some(size) = last {
        let least = (config.min_width, config.min_height);
        let (width, height) = fitting(size, screen.map(|size| (size.width, size.height)), least);
        app.state::<FreeSize>()
            .set(LogicalSize::new(size.width, size.height));
        builder = builder.inner_size(width, height).maximized(size.maximized);
    }
    let window = builder.build()?;
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Resized(_) => remember(&handle),
        WindowEvent::CloseRequested { api, .. } => {
            save(&handle);
            if waits_for_interface(&handle) {
                api.prevent_close();
            }
        }
        _ => {}
    });
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(LONGEST_WAIT);
        // The app may already be closing. Then there is nothing to show.
        let _ = show(&handle);
    });
    Ok(())
}

/// The main window.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn main<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<WebviewWindow<R>> {
    app.get_webview_window(MAIN)
        .ok_or(tauri::Error::WindowNotFound)
}

/// Shows the main window. A second call changes nothing.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn show<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let window = main(app)?;
    if !window.is_visible()? {
        window.show()?;
        window.set_focus()?;
    }
    Ok(())
}

/// Ends when the person closes the window. The interface then calls [`stay_open`] or [`close`].
pub async fn closing<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Closing>().wait().await;
}

/// Keeps the window open until [`close`], or until the person closes it again.
pub fn stay_open<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Closing>().stay();
}

/// Closes the main window, and the app with it.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn close<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    main(app)?.destroy()
}

/// Tells the interface that the person closes the window. Gives whether the window has to wait for it.
fn waits_for_interface(app: &AppHandle) -> bool {
    let since = match app.state::<Closing>().ask(Instant::now()) {
        Answer::Close => return false,
        Answer::Waits => return true,
        Answer::Wait(since) => since,
    };
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(LONGEST_SILENCE);
        if handle.state::<Closing>().is_silent(since) {
            // The window can be gone already. Then there is nothing to close.
            let _ = close(&handle);
        }
    });
    true
}

/// Brings the main window to the front. A window that is not ready yet appears soon by itself.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn raise<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let window = main(app)?;
    if window.is_visible()? {
        window.unminimize()?;
        window.set_focus()?;
    }
    Ok(())
}

/// Gives the title bar the theme of the interface.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn set_theme<R: Runtime>(app: &AppHandle<R>, theme: Theme) -> tauri::Result<()> {
    main(app)?.set_theme(native_theme(theme))
}

fn native_theme(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

/// Limits a stored size to the screen, which can be another one than the last time.
fn fitting(
    size: WindowSize,
    screen: Option<(f64, f64)>,
    least: (Option<f64>, Option<f64>),
) -> (f64, f64) {
    let limit = |value: u32, most: Option<f64>, least: Option<f64>| {
        f64::from(value)
            .min(most.unwrap_or(f64::MAX))
            .max(least.unwrap_or(1.0))
    };
    (
        limit(size.width, screen.map(|(width, _)| width), least.0),
        limit(size.height, screen.map(|(_, height)| height), least.1),
    )
}

/// Tells whether the window fills the screen.
fn fills(app: &AppHandle) -> tauri::Result<bool> {
    let window = main(app)?;
    Ok(window.is_maximized()? || window.is_fullscreen()?)
}

/// Reads the size of the window without the density of the screen. A window that fills the screen or is
/// minimized has no size of its own. Windows reports zero for a minimized one.
fn free_size(app: &AppHandle) -> tauri::Result<Option<LogicalSize<u32>>> {
    let window = main(app)?;
    if fills(app)? || window.is_minimized()? {
        return Ok(None);
    }
    let size: LogicalSize<u32> = window.inner_size()?.to_logical(window.scale_factor()?);
    Ok((size.width > 0 && size.height > 0).then_some(size))
}

fn remember(app: &AppHandle) {
    if let Ok(Some(size)) = free_size(app) {
        app.state::<FreeSize>().set(size);
    }
}

/// Stores the size of the window when it closes. A size that is lost is not worth a message.
fn save(app: &AppHandle) {
    remember(app);
    let Some(size) = app.state::<FreeSize>().get() else {
        return;
    };
    let setting = Setting::Window(WindowSize {
        width: size.width,
        height: size.height,
        maximized: fills(app).unwrap_or(false),
    });
    let data = app.state::<App>();
    if let Err(error) = tauri::async_runtime::block_on(data.save_setting(setting)) {
        eprintln!("The size of the window was not stored: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_closes_by_itself_only_without_an_answer() {
        let closing = Closing::new();
        let first = Instant::now();
        assert_eq!(closing.ask(first), Answer::Close);
        tauri::async_runtime::block_on(async {
            let waiting = closing.wait();
            let asking = async { closing.ask(first) };
            assert_eq!(tokio::join!(biased; waiting, asking).1, Answer::Wait(first));
        });
        assert_eq!(closing.ask(first), Answer::Waits);
        assert!(closing.is_silent(first));
        closing.stay();
        assert!(!closing.is_silent(first));
        // The person closes it again, and the first wait does not count for the second.
        let second = first + Duration::from_secs(1);
        assert_eq!(closing.ask(second), Answer::Wait(second));
        assert!(!closing.is_silent(first));
        assert!(closing.is_silent(second));
    }

    #[test]
    fn a_stored_size_fits_the_screen_of_today() {
        let size = WindowSize {
            width: 2400,
            height: 300,
            maximized: false,
        };
        let least = (Some(800.0), Some(560.0));
        assert_eq!(fitting(size, Some((1280.0, 800.0)), least), (1280.0, 560.0));
        assert_eq!(fitting(size, None, least), (2400.0, 560.0));
        assert_eq!(fitting(size, Some((640.0, 480.0)), least), (800.0, 560.0));
    }
}
