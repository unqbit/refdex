// The native window itself — the colour of its frame, and the one box shown when
// the app cannot go on.

use tauri::Manager;
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_OK, MB_SYSTEMMODAL, MessageBoxW,
};

#[tauri::command]
pub(crate) fn frame_theme(app: tauri::AppHandle, dark: bool) {
    if let Some(window) = app.get_webview_window("main") {
        paint_frame(&window, dark);
    }
}
// The bar above the panes is drawn by the window manager, not by the page, so it keeps
// the system colour unless it is handed one. Without this the top of the window is a
// different grey from everything under it.
pub(crate) fn paint_frame(window: &tauri::WebviewWindow, dark: bool) {
    // The pane colour, not the page colour: the panes cover the whole client area, so
    // what the bar actually sits against is `--panel`. A colour here is 0x00BBGGRR, the
    // reverse of what CSS writes, but every one of these is grey, so the three bytes are
    // the same either way.
    let paint = if dark {
        [0x0018_1818u32, 0x00d4_d4d4, 0x002b_2b2b]
    } else {
        [0x00ff_ffffu32, 0x001f_1f1f, 0x00dc_dcdc]
    };
    let Ok(handle) = window.hwnd() else { return };
    let attrs = [DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_BORDER_COLOR];
    for (attr, value) in attrs.iter().zip(paint.iter()) {
        // Windows 10 refuses these three; the window then keeps the system colour, which
        // is the same as not asking. Nothing to recover from, so the answer is dropped.
        unsafe { DwmSetWindowAttribute(handle.0, *attr as u32, (value as *const u32).cast(), 4) };
    }
}
// The right-button menu is the webview's own, and most of it belongs to a browser:
// emoji, importing passwords, writing direction, printing, copying a link to a
// highlight. The page lets it open only in a box being typed into and over selected
// text; there only what edits or copies text is kept. A menu left with nothing in it is
// not shown at all.
const MENU_KEEPS: &[&str] = &["undo", "redo", "cut", "copy", "paste", "selectAll"];

pub(crate) fn trim_menus(window: &tauri::WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_11;
    use webview2_com::{ContextMenuRequestedEventHandler, take_pwstr};
    use windows_core::{Interface, PWSTR};
    let _ = window.with_webview(|w| unsafe {
        let Ok(core) = w.controller().CoreWebView2() else {
            return;
        };
        let Ok(core) = core.cast::<ICoreWebView2_11>() else {
            return;
        };
        let keep = ContextMenuRequestedEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else { return Ok(()) };
            let items = args.MenuItems()?;
            let mut count = 0u32;
            items.Count(&mut count)?;
            // From the end, so removing one does not move the ones still to be looked at.
            for at in (0..count).rev() {
                let mut name = PWSTR::null();
                items.GetValueAtIndex(at)?.Name(&mut name)?;
                if !MENU_KEEPS.contains(&take_pwstr(name).as_str()) {
                    items.RemoveValueAtIndex(at)?;
                }
            }
            items.Count(&mut count)?;
            if count == 0 {
                args.SetHandled(true)?;
            }
            Ok(())
        }));
        let mut token = 0i64;
        let _ = core.add_ContextMenuRequested(&keep, &mut token);
    });
}
// When something inside breaks, the window is already unusable: its one page is drawn by
// code that just stopped halfway, and a half-drawn screen that still takes clicks is
// worse than no screen. So the app says what broke, in a box the person has to answer,
// and then ends. Every file the app or the AI writes is written whole and then moved into
// place, so ending here leaves each one as it was before or as it was meant to be.
pub(crate) fn fail(what: &str) -> ! {
    let wide = |s: &str| {
        s.encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
    };
    let body = wide(&format!(
        "Refdex has to close.\n\n{what}\n\nNo file was left half-written."
    ));
    // System modal, so it is seen even with no window left.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            wide("Refdex").as_ptr(),
            MB_OK | MB_ICONERROR | MB_SYSTEMMODAL,
        )
    };
    std::process::exit(1);
}
