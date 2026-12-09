// The shells behind the terminal tab: one per project, and one more for a command
// that asked to stand on its own.

use crate::paths::project_dir;
use crate::root_of;
use crate::settings::settings_of;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::ipc::Channel;
use tauri::{Manager, State};
use windows_sys::Win32::System::Console::{
    AttachConsole, CTRL_C_EVENT, FreeConsole, GenerateConsoleCtrlEvent, SetConsoleCtrlHandler,
};

// The shells behind the terminal tab, keyed by whatever the screen calls them. A project
// has one shell under its own folder, and a command that asked for its own gets another.
// A pseudo terminal is what makes a shell believe a screen is attached: without one it
// prints no prompt, offers no history and sends no colour.
//
// Keyed rather than one for the window, because everything else in the middle pane
// already belongs to the project being read. A single shell would start in the folder
// above the projects, so a command gathered from one project's documents would run
// somewhere that project's paths do not resolve.
#[derive(Default)]
pub(crate) struct Term(pub(crate) Mutex<std::collections::HashMap<String, Shell>>);
pub(crate) struct Shell {
    // What is typed goes to the shell's own writing thread, in the order it was typed. A
    // write straight into the pipe can stall while the shell is busy, and the window
    // would stall with it.
    writer: std::sync::mpsc::Sender<String>,
    master: Box<dyn portable_pty::MasterPty + Send>,
    killer: Box<dyn portable_pty::ChildKiller + Send + Sync>,
    pid: Option<u32>,
    // Set when this side replaces the shell on purpose, so its threads stay quiet
    // instead of reporting a death nobody caused.
    replaced: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
// What each shell printed lately, so the AI can be asked to read it. Kept apart from the
// shells: a command's own shell ends with its command, and what it printed is wanted most
// just then. Only the end is kept, enough for a command's result and not a day's work.
const MOST_KEPT: usize = 64 * 1024;

#[derive(Default)]
pub(crate) struct Seen(Mutex<HashMap<String, Printed>>);
pub(crate) struct Printed {
    pub(crate) project: String,
    // The command a shell of its own was started for; none for the project's shell.
    pub(crate) run: Option<String>,
    pub(crate) up: bool,
    pub(crate) at: u64,
    pub(crate) text: String,
}

// The whole letters at the front of what was read, taken off it. A letter cut in two by
// a read stays for its other half; bytes that can never be a letter come out as the
// replacement mark rather than holding everything behind them.
pub(crate) fn whole_utf8(rest: &mut Vec<u8>) -> String {
    let whole = match std::str::from_utf8(rest) {
        Ok(_) => rest.len(),
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        Err(_) => rest.len(),
    };
    let text = String::from_utf8_lossy(&rest[..whole]).into_owned();
    rest.drain(..whole);
    text
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn keep_printed(app: &tauri::AppHandle, shell: &str, data: &str) {
    if let Some(state) = app.try_state::<Seen>()
        && let Ok(mut map) = state.0.lock()
        && let Some(p) = map.get_mut(shell)
    {
        p.text.push_str(data);
        p.at = now_ms();
        if p.text.len() > MOST_KEPT {
            let mut cut = p.text.len() - MOST_KEPT;
            while !p.text.is_char_boundary(cut) {
                cut += 1;
            }
            p.text.drain(..cut);
        }
    }
}

fn mark_ended(app: &tauri::AppHandle, shell: &str) {
    if let Some(state) = app.try_state::<Seen>()
        && let Ok(mut map) = state.0.lock()
        && let Some(p) = map.get_mut(shell)
    {
        p.up = false;
    }
}

// The shells of one project, the project's own first and then the latest, as plain text.
pub(crate) fn printed(
    app: &tauri::AppHandle,
    project: &str,
) -> Vec<(Option<String>, bool, String)> {
    let Some(state) = app.try_state::<Seen>() else {
        return Vec::new();
    };
    let Ok(map) = state.0.lock() else {
        return Vec::new();
    };
    let mut mine: Vec<&Printed> = map.values().filter(|p| p.project == project).collect();
    mine.sort_by_key(|p| (p.run.is_some(), std::cmp::Reverse(p.at)));
    mine.into_iter()
        .map(|p| (p.run.clone(), p.up, plain(&p.text)))
        .collect()
}

// A terminal's stream as words: colour and cursor codes dropped, a line rewritten in
// place kept as it last stood, and long runs of empty lines folded. What a full-screen
// program draws by moving the cursor around does not come out as it looked.
pub(crate) fn plain(raw: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut it = raw.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\u{1b}' => match it.next() {
                Some('[') => {
                    for d in it.by_ref() {
                        if ('@'..='~').contains(&d) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(d) = it.next() {
                        if d == '\u{7}' {
                            break;
                        }
                        if d == '\u{1b}' {
                            it.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' => {
                if it.peek() != Some(&'\n') {
                    line.clear();
                }
            }
            '\n' => lines.push(std::mem::take(&mut line).trim_end().to_string()),
            '\u{8}' => {
                line.pop();
            }
            c if c.is_control() && c != '\t' => {}
            c => line.push(c),
        }
    }
    lines.push(line.trim_end().to_string());
    let mut out = String::new();
    let mut blank = 0;
    for l in lines {
        blank = if l.is_empty() { blank + 1 } else { 0 };
        if blank <= 1 {
            out.push_str(&l);
            out.push('\n');
        }
    }
    out.trim().to_string()
}

// The shell a terminal opens when the person has not picked one.
pub(crate) const DEFAULT_SHELL: &str = "powershell.exe";

// The shell the person already uses, not one of our choosing. Given a command, the shell
// is that command: it carries it out and ends, so nothing is left standing afterwards.
fn shell_command(run: Option<&str>, program: &str) -> portable_pty::CommandBuilder {
    let program = if program.trim().is_empty() {
        DEFAULT_SHELL
    } else {
        program.trim()
    };
    let mut c = portable_pty::CommandBuilder::new(program);
    // Only PowerShell understands this; another shell would take it for a file to run.
    if matches!(stem(program).as_str(), "powershell" | "pwsh") {
        c.arg("-NoLogo");
    }
    if let Some(line) = run {
        c.arg(run_flag(program));
        c.arg(line);
    }
    c
}
// The program's own name, without its folder or `.exe`, in lower case.
fn stem(program: &str) -> String {
    std::path::Path::new(program)
        .file_stem()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

// How a shell is told to carry out one line and end. Each family spells it its own way,
// and a spelling it does not know is read as a file to run.
fn run_flag(program: &str) -> &'static str {
    match stem(program).as_str() {
        "cmd" => "/C",
        "bash" | "sh" | "zsh" | "fish" | "dash" | "ksh" | "nu" => "-c",
        _ => "-Command",
    }
}

// The shell to start, chosen in the system's own window. Only programs are offered: a
// file picked by mistake would leave a terminal that never starts.
#[tauri::command]
pub(crate) async fn pick_shell(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Programs", &["exe"])
        .pick_file(move |picked| {
            let _ = tx.send(picked);
        });
    let path = rx.await.ok()??.into_path().ok()?;
    Some(path.to_string_lossy().to_string())
}

pub(crate) fn size(cols: u16, rows: u16) -> portable_pty::PtySize {
    portable_pty::PtySize {
        rows: rows.max(1),
        cols: cols.max(1),
        pixel_width: 0,
        pixel_height: 0,
    }
}
// What the shell prints goes to the screen on `on_out`, the channel of the screen that
// opened it, so it needs no name to tell it from another shell's.
#[tauri::command(async)]
pub(crate) fn term_open(
    app: tauri::AppHandle,
    project: String,
    shell: String,
    run: Option<String>,
    cols: u16,
    rows: u16,
    on_out: Channel<String>,
) -> Result<(), String> {
    let root = root_of(&app)?;
    // The project says where the shell starts; the key says which screen it reports to.
    // They are the same string for a project's own shell and differ for a command's.
    let dir = project_dir(&root, &project).ok_or("no such project")?;

    // Asked for one that is already running: leave it alone. The screen keeps its own
    // copy of what was printed, so replacing the shell would throw away a session the
    // person can still see.
    if let Some(state) = app.try_state::<Term>()
        && let Ok(guard) = state.0.lock()
        && guard.contains_key(&shell)
    {
        return Ok(());
    }

    let pair = portable_pty::native_pty_system()
        .openpty(size(cols, rows))
        .map_err(|e| e.to_string())?;

    // The shell the person named in the settings panel, or the one this system picks.
    let mut cmd = shell_command(run.as_deref(), &settings_of(&app).shell);
    cmd.cwd(&dir);

    let mut child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);

    let pid = child.process_id();
    let killer = child.clone_killer();
    let replaced = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

    // What this shell prints is kept from here on, after what the last shell under this
    // name printed, the way the screen keeps it.
    if let Some(state) = app.try_state::<Seen>()
        && let Ok(mut map) = state.0.lock()
    {
        let p = map.entry(shell.clone()).or_insert_with(|| Printed {
            project: project.clone(),
            run: run.clone(),
            up: true,
            at: now_ms(),
            text: String::new(),
        });
        p.up = true;
        p.at = now_ms();
    }

    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let mut pipe = pair.master.take_writer().map_err(|e| e.to_string())?;
    let (writer, typed) = std::sync::mpsc::channel::<String>();
    // Ends when the shell is dropped from the map and its sender with it.
    std::thread::spawn(move || {
        use std::io::Write;
        for data in typed {
            if pipe
                .write_all(data.as_bytes())
                .and_then(|_| pipe.flush())
                .is_err()
            {
                break;
            }
        }
    });

    // One thread does nothing but carry bytes from the shell to the screen.
    let sink = app.clone();
    let quiet = replaced.clone();
    let whose = shell.clone();
    std::thread::spawn(move || {
        use std::io::Read;
        let mut buf = [0u8; 8192];
        let mut rest = Vec::new();
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    rest.extend_from_slice(&buf[..n]);
                    let data = whole_utf8(&mut rest);
                    if data.is_empty() {
                        continue;
                    }
                    keep_printed(&sink, &whose, &data);
                    if on_out.send(data).is_err() {
                        break;
                    }
                }
            }
        }
        if !quiet.load(std::sync::atomic::Ordering::Relaxed) {
            forget(&sink, &whose, pid);
            let _ = tauri::Emitter::emit(&sink, "term-end", TermEnd { shell: whose });
        }
    });

    // The output pipe never reaches its end while this side holds the master, so the
    // read above cannot tell that the shell quit. Waiting on the shell itself can.
    let gone = app.clone();
    let quiet = replaced.clone();
    let whose = shell.clone();
    std::thread::spawn(move || {
        let _ = child.wait();
        if !quiet.load(std::sync::atomic::Ordering::Relaxed) {
            mark_ended(&gone, &whose);
            forget(&gone, &whose, pid);
            let _ = tauri::Emitter::emit(&gone, "term-end", TermEnd { shell: whose });
        }
    });

    if let Some(state) = app.try_state::<Term>()
        && let Ok(mut guard) = state.0.lock()
        && let Some(old) = guard.insert(
            shell,
            Shell {
                writer,
                master: pair.master,
                killer,
                pid,
                replaced,
            },
        )
    {
        stop(old);
    }
    Ok(())
}
// A shell that ended on its own is dropped from the map, because term_open treats a
// present key as a running shell and returns without starting one. Left behind, the tab
// would hand back an entry whose shell is gone and the pane would swallow everything
// typed into it. The pid is compared so a shell started since is never thrown away.
fn forget(app: &tauri::AppHandle, shell: &str, pid: Option<u32>) {
    if let Some(state) = app.try_state::<Term>()
        && let Ok(mut guard) = state.0.lock()
    {
        let same = guard.get(shell).map(|sh| sh.pid == pid).unwrap_or(false);
        if same {
            guard.remove(shell);
        }
    }
}
pub(crate) fn stop(mut old: Shell) {
    old.replaced
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = old.killer.kill();
}
// Called once at start. The event a stop raises in a shell's console reaches this
// process too, on a thread Windows starts whenever it likes, so the answer has to be in
// place for good rather than switched on around the call — or a stop can close the app.
// A handler, unlike the ignore flag, is not passed on to the shells started later, so
// they still stop for Ctrl+C. The flag is cleared for the same reason: a shell inherits
// it at birth, and one that ignores Ctrl+C can never be stopped.
pub(crate) fn keep_ctrl_c() {
    unsafe extern "system" fn answer(event: u32) -> i32 {
        // Ctrl+C and Ctrl+Break are answered here; closing and logging off are not.
        i32::from(event <= 1)
    }
    unsafe {
        SetConsoleCtrlHandler(None, 0);
        SetConsoleCtrlHandler(Some(answer), 1);
    }
}
// A command already running hears no byte on its input. It stops for a console
// control event and nothing else, and that event can only be raised from inside
// the shell's own console, so we step into that console for one call and leave.
#[tauri::command]
pub(crate) fn term_interrupt(term: State<Term>, shell: String) -> Result<(), String> {
    let pid = {
        let guard = term.0.lock().map_err(|_| "terminal is busy".to_string())?;
        guard
            .get(&shell)
            .and_then(|sh| sh.pid)
            .ok_or_else(|| "no shell".to_string())?
    };

    unsafe {
        // The event also reaches this process while it is attached; `keep_ctrl_c`
        // has already made it answer that event instead of closing.
        if AttachConsole(pid) == 0 {
            // A debug build already owns a console and has to give it up first.
            FreeConsole();
            if AttachConsole(pid) == 0 {
                return Err("the shell console is out of reach".to_string());
            }
        }
        let sent = GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0) != 0;
        FreeConsole();
        if !sent {
            return Err("the console refused the event".to_string());
        }
    }

    Ok(())
}
// What the screen is told when a shell ends. The key travels with it because several
// shells report at once and each screen keeps its own.
#[derive(Clone, Serialize)]
struct TermEnd {
    shell: String,
}
#[tauri::command]
pub(crate) fn term_write(term: State<Term>, shell: String, data: String) {
    if let Ok(guard) = term.0.lock()
        && let Some(sh) = guard.get(&shell)
    {
        let _ = sh.writer.send(data);
    }
}
#[tauri::command]
pub(crate) fn term_resize(term: State<Term>, shell: String, cols: u16, rows: u16) {
    if let Ok(guard) = term.0.lock()
        && let Some(sh) = guard.get(&shell)
    {
        let _ = sh.master.resize(size(cols, rows));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_shell_is_told_to_run_a_line_its_own_way() {
        assert_eq!(run_flag("powershell.exe"), "-Command");
        assert_eq!(
            run_flag(r"C:\Program Files\PowerShell\7\pwsh.exe"),
            "-Command"
        );
        assert_eq!(run_flag(r"C:\Program Files\Git\bin\bash.exe"), "-c");
        assert_eq!(run_flag(r"C:\Windows\System32\CMD.EXE"), "/C");
    }

    #[test]
    fn a_letter_cut_by_a_read_waits_for_its_other_half() {
        let han = "한".as_bytes();
        let mut rest = vec![b'a', han[0], han[1]];
        assert_eq!(whole_utf8(&mut rest), "a");
        rest.push(han[2]);
        assert_eq!(whole_utf8(&mut rest), "한");
        assert!(rest.is_empty());
        let mut bad = vec![0xff, b'b'];
        assert_eq!(whole_utf8(&mut bad), "\u{fffd}b");
    }

    #[test]
    fn a_terminal_stream_reads_as_words() {
        let raw = "\u{1b}[?25l\u{1b}[32mPS C:\\p>\u{1b}[0m cargo test\r\n\
\u{1b}]0;title\u{7}running 3 tests\r\n\r\n\r\n\r\n\
 10%\r 50%\r100%\r\nab\u{8}c\r\n";
        assert_eq!(
            plain(raw),
            "PS C:\\p> cargo test\nrunning 3 tests\n\n100%\nac"
        );
        assert_eq!(plain("한글\r\n"), "한글");
    }
}
