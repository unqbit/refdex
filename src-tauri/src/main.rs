// Without this the release build opens a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod answers;
mod anthropic;
mod attach;
mod briefing;
mod diff;
mod git;
mod keys;
mod openai;
mod paths;
mod round;
mod run;
mod scan;
mod serve;
mod settings;
mod talks;
mod term;
mod tools;
mod waiting;
mod window;

use crate::ai::{Asking, ai_send, ai_stop, models_list};
use crate::answers::{Asks, ai_reply};
use crate::attach::{attach, attach_drop, pick_files};
use crate::diff::doc_diff;
use crate::git::{branch, doc_at, doc_log, git_out};
use crate::keys::{key_set, open_store};
use crate::run::{Running, ai_cut};
use crate::serve::{UI_ORIGIN, serve};
use crate::settings::{
    fonts, key_held, settings_of, settings_read, settings_where, settings_write,
};
use crate::talks::{memory_read, talk_delete, talk_list, talk_load, talk_save};
use crate::term::{
    Seen, Term, pick_shell, stop, term_interrupt, term_open, term_resize, term_write,
};
use crate::waiting::{Waiting, ai_unwait, ai_wait};
use crate::window::{fail, frame_theme, paint_frame, trim_menus};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;
use tauri::http::Request;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

// The folder being read. Empty until someone picks one.
#[derive(Default)]
pub(crate) struct Root(Mutex<Option<PathBuf>>);

pub(crate) fn root_of(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.try_state::<Root>()
        .and_then(|s| s.0.lock().ok().and_then(|g| g.clone()))
        .ok_or_else(|| "No folder is open.".to_string())
}

// What this app is built from and what it is leaning on, asked rather than written down.
// A version copied into a document is right on the day it is typed and quietly wrong
// after that; the two below are stamped in at build time and the rest are asked for here.
#[derive(Serialize)]
struct About {
    app: &'static str,
    tauri: &'static str,
    os: &'static str,
    git: Option<String>,
    shell: String,
    webview: String,
}
#[tauri::command(async)]
fn about() -> About {
    About {
        app: env!("CARGO_PKG_VERSION"),
        tauri: tauri::VERSION,
        os: std::env::consts::OS,
        git: git_out(Path::new("."), &[std::ffi::OsStr::new("--version")])
            .map(|s| s.trim().replace("git version ", "")),
        shell: crate::term::DEFAULT_SHELL.to_string(),
        webview: tauri::webview_version().unwrap_or_else(|_| "unknown".to_string()),
    }
}
// A link that leaves the folder is handed to the machine's own browser instead of being
// followed here. This window has no address bar and no way back, and a page opened in it
// would run where this app's own page runs. Only `http` and `https` go, and never a
// `.localhost` host — that is this app's own doorway wearing a web address.
#[tauri::command(async)]
fn open_external(app: tauri::AppHandle, url: String) -> Result<(), String> {
    leaves_app(&url)?;
    // Handed to the system's own handler for the address. No shell reads it, so nothing
    // in it is a command, however it is spelled.
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

// The address is read the way a browser reads it, so a user name or a port in front of
// the host cannot hide which host it is.
fn leaves_app(url: &str) -> Result<(), String> {
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("that link has characters a browser would not take".into());
    }
    let parsed = tauri::Url::parse(url).map_err(|_| "that link is not an address".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("only http and https links open outside".into());
    }
    let host = parsed.host_str().unwrap_or("").trim_end_matches('.');
    if host == "localhost" || host.ends_with(".localhost") {
        return Err("that address belongs to this app".into());
    }
    Ok(())
}

#[tauri::command]
async fn pick(app: tauri::AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |picked| {
        let _ = tx.send(picked);
    });
    let chosen = rx.await.ok()??.into_path().ok()?;
    let state = app.try_state::<Root>()?;
    match state.0.lock() {
        Ok(mut guard) => *guard = Some(chosen.clone()),
        Err(_) => return None,
    }
    Some(chosen.to_string_lossy().to_string())
}
fn main() {
    // A panic anywhere — a command, the thread reading the shell, the setup — otherwise
    // either dies quietly in its own thread or tears the process down with no word at
    // all. Either way the person is left with a window that no longer answers.
    std::panic::set_hook(Box::new(|info| {
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "Something went wrong inside the app.".to_string());
        let place = info
            .location()
            .map(|l| format!("\n{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        fail(&format!("{what}{place}"));
    }));

    // Only in a debug build: a way to see the box above without waiting for a real fault.
    #[cfg(debug_assertions)]
    if std::env::args().any(|a| a == "--fail-now") {
        panic!("this is the warning you get when something breaks");
    }

    crate::term::keep_ctrl_c();
    open_store();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Links are opened from the commands above alone, through their checks. The
        // plugin's own click handler would send them past those checks.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .manage(Root::default())
        .manage(Term::default())
        .manage(Seen::default())
        .manage(Asking::default())
        .manage(Asks::default())
        .manage(Running::default())
        .manage(Waiting::default())
        .invoke_handler(tauri::generate_handler![
            about,
            open_external,
            pick,
            pick_shell,
            branch,
            doc_log,
            doc_at,
            doc_diff,
            term_open,
            term_write,
            term_interrupt,
            term_resize,
            settings_read,
            settings_write,
            settings_where,
            fonts,
            frame_theme,
            key_set,
            key_held,
            ai_send,
            ai_stop,
            ai_reply,
            models_list,
            ai_cut,
            ai_wait,
            ai_unwait,
            pick_files,
            attach,
            attach_drop,
            talk_list,
            talk_load,
            talk_save,
            talk_delete,
            memory_read
        ])
        // The file is read on a worker thread: read on the window's own thread, a large
        // file or a slow disk would freeze the window until it was done.
        .register_asynchronous_uri_scheme_protocol(
            "refdex",
            |ctx, request: Request<Vec<u8>>, responder| {
                let root = root_of(ctx.app_handle()).ok();
                let path = request.uri().path().trim_start_matches('/').to_string();
                tauri::async_runtime::spawn_blocking(move || {
                    responder.respond(serve(root, &path));
                });
            },
        )
        .setup(|app| {
            // The folder is the one remembered, and nothing else: there is one way in. If
            // it has since been moved or deleted the start screen comes up as before
            // rather than an error about a folder the person did not ask for this time.
            let start = {
                let kept = settings_of(app.handle());
                let dir = PathBuf::from(&kept.folder);
                (kept.remember && !kept.folder.is_empty() && dir.is_dir()).then_some(dir)
            };
            if let Some(given) = start
                && let Ok(mut guard) = app.state::<Root>().0.lock()
            {
                *guard = Some(given);
            }
            // The window is built here rather than described in the config, because the
            // latch below can only be tied on while it is being built. Nothing takes this
            // window off its own page: there is no address bar and no way back, so a page
            // it wandered onto would be the end of the session — and a page from the
            // chosen folder would run where this app's own page runs.
            // The window it wants and the floor it keeps, both held inside the screen it
            // opens on. A window wider than the monitor hangs off the edge with no way to
            // pull it back, and a floor taller than the monitor cannot be met at all.
            let (want_w, want_h, least_w, least_h) = app
                .primary_monitor()
                .ok()
                .flatten()
                .map(|m| {
                    let a = m.work_area().size.to_logical::<f64>(m.scale_factor());
                    let w = (a.width - 40.0).max(360.0);
                    let h = (a.height - 60.0).max(300.0);
                    (w.min(1400.0), h.min(900.0), w.min(820.0), h.min(520.0))
                })
                .unwrap_or((1400.0, 900.0, 820.0, 520.0));
            let window =
                tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
                    .title("Refdex")
                    .inner_size(want_w, want_h)
                    .min_inner_size(least_w, least_h)
                    .resizable(true)
                    .on_navigation(|url| url.as_str().starts_with(UI_ORIGIN))
                    .build()?;
            // The frame takes the system's light or dark until the page has read the
            // person's choice and says which; from then on only the page repaints it, or a
            // system change would undo a light or dark the person fixed.
            let dark = window.theme().map(|t| matches!(t, tauri::Theme::Dark));
            paint_frame(&window, dark.unwrap_or(true));
            trim_menus(&window);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start the refdex window")
        // The shell is a child of this process, and a child does not always go when its
        // parent does. Closing the window must not leave one behind holding the folder.
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event
                && let Some(state) = app.try_state::<Term>()
                && let Ok(mut guard) = state.0.lock()
            {
                for (_, old) in guard.drain() {
                    stop(old);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_outside_this_app_open_outside() {
        assert!(leaves_app("https://example.com/a?b#c").is_ok());
        assert!(leaves_app("HTTP://Example.com").is_ok());
        for refused in [
            "http://tauri.localhost:80/",
            "http://x@localhost/",
            "https://LOCALHOST./",
            "http://refdex.localhost/docs",
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "https://example.com/a b",
            "not a link",
        ] {
            assert!(leaves_app(refused).is_err(), "{refused} must not open");
        }
    }
}
