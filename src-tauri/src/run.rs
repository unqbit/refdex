// Running one command for the AI: a shell per command, its output passed on as it comes,
// held together with what it starts so stopping it stops all of it.

use crate::settings::settings_of;
use crate::term::whole_utf8;
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tauri::Manager;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject,
};

// What a command hands back is cut at this size, so a chatty one does not fill the
// conversation by itself.
pub(crate) const MOST_SEEN: usize = 20_000;
// A command given no time of its own gets this, or the longest allowed if that is less.
const COMMAND_SECS: u64 = 120;

// The time a command is given: what the AI asked for, within the longest the person
// allows, or two minutes if it did not say.
pub(crate) fn seconds(app: &tauri::AppHandle, input: &Value) -> Result<u64, String> {
    seconds_within(settings_of(app).command_minutes, &input["timeout"])
}

fn seconds_within(minutes: u32, asked: &Value) -> Result<u64, String> {
    let most = u64::from(minutes.max(1)) * 60;
    match asked {
        Value::Null => Ok(COMMAND_SECS.min(most)),
        t => t
            .as_u64()
            .filter(|s| *s > 0)
            .map(|s| s.min(most))
            .ok_or_else(|| "`timeout` is a whole number of seconds.".into()),
    }
}

// What a running command's parts say, gathered into one line so one loop can answer.
enum Ran {
    Out(String),
    Done(Option<i32>),
    Cut,
    Late,
}

// The command running now, so the person can stop that one alone.
#[derive(Default)]
pub(crate) struct Running(Mutex<Option<(String, usize, tokio::sync::mpsc::UnboundedSender<Ran>)>>);

// Stops the command the screen names, if it is still the one running. The AI is told,
// and goes on with the answer.
#[tauri::command]
pub(crate) fn ai_cut(app: tauri::AppHandle, id: String, n: usize) {
    if let Some(state) = app.try_state::<Running>()
        && let Ok(slot) = state.0.lock()
        && let Some((held, at, tx)) = slot.as_ref()
        && *held == id
        && *at == n
    {
        let _ = tx.send(Ran::Cut);
    }
}

// A command and everything it starts, held together, so stopping it stops all of it:
// without this only the shell ends and what it started keeps running. A command that
// finishes on its own lets go without ending anything — what it started to outlive it
// on purpose, it may. One still running when the app closes ends with it: the system
// closes the handle, and without the limit set below it would run on with no window
// left to stop it.
struct Job(HANDLE);
// A kernel handle, usable from any thread.
unsafe impl Send for Job {}
impl Job {
    fn around(child: &tokio::process::Child) -> Option<Job> {
        let process = child.raw_handle()?;
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return None;
        }
        let job = Job(job);
        job.limit(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE);
        (unsafe { AssignProcessToJobObject(job.0, process) } != 0).then_some(job)
    }
    fn limit(&self, flags: u32) {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = flags;
        unsafe {
            SetInformationJobObject(
                self.0,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
        }
    }
    // Finished on its own: what it left running is let go before the handle closes.
    fn let_go(&self) {
        self.limit(0);
    }
    fn end(&self) {
        unsafe {
            TerminateJobObject(self.0, 1);
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

// Holds a running command. Let go while still armed — the answer was stopped — it ends
// the command with everything it started; either way it stops the readers and clears the
// slot the stop button reads.
struct Hold {
    app: tauri::AppHandle,
    job: Option<Job>,
    readers: Vec<tauri::async_runtime::JoinHandle<()>>,
    tasks: Vec<tauri::async_runtime::JoinHandle<()>>,
    armed: bool,
}
impl Hold {
    fn end(&self) {
        if let Some(job) = &self.job {
            job.end();
        }
    }
}
impl Drop for Hold {
    fn drop(&mut self) {
        // Ended on purpose, the readers go too. Finished on its own, they read on and let
        // go of what they read: what the command left running may still write to them,
        // and a pipe closed under it could bring it down.
        if self.armed {
            self.end();
            for t in &self.readers {
                t.abort();
            }
        } else if let Some(job) = &self.job {
            job.let_go();
        }
        for t in &self.tasks {
            t.abort();
        }
        if let Some(state) = self.app.try_state::<Running>()
            && let Ok(mut slot) = state.0.lock()
        {
            *slot = None;
        }
    }
}

// Carries what a pipe prints into the line, a piece at a time. A letter cut in two by a
// read waits for its other half.
fn pour<R>(
    pipe: R,
    tx: tokio::sync::mpsc::UnboundedSender<Ran>,
) -> tauri::async_runtime::JoinHandle<()>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tauri::async_runtime::spawn(async move {
        use tokio::io::AsyncReadExt;
        let mut pipe = pipe;
        let mut buf = vec![0u8; 8192];
        let mut rest: Vec<u8> = Vec::new();
        loop {
            match pipe.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(k) => {
                    rest.extend_from_slice(&buf[..k]);
                    let text = whole_utf8(&mut rest);
                    if !text.is_empty() {
                        let _ = tx.send(Ran::Out(text));
                    }
                }
            }
        }
        if !rest.is_empty() {
            let _ = tx.send(Ran::Out(String::from_utf8_lossy(&rest).to_string()));
        }
    })
}

// The start and the end of what a command prints, without holding all of it: a command
// that prints without end is still only this much.
#[derive(Default)]
struct Printed {
    head: String,
    tail: String,
    left_out: bool,
}
impl Printed {
    const ROOM: usize = MOST_SEEN * 4;
    fn add(&mut self, text: &str) {
        if self.head.len() < Self::ROOM {
            self.head.push_str(text);
            return;
        }
        self.tail.push_str(text);
        if self.tail.len() > 2 * Self::ROOM {
            let mut cut = self.tail.len() - Self::ROOM;
            while !self.tail.is_char_boundary(cut) {
                cut += 1;
            }
            self.tail.drain(..cut);
            self.left_out = true;
        }
    }
    fn whole(&self) -> String {
        let gap = if self.left_out { "\n…\n" } else { "" };
        clipped(&format!("{}{gap}{}", self.head, self.tail))
    }
}

// PowerShell, in the folder, with nothing to read from and a time limit. Its output is
// asked for in UTF-8: left to itself it writes in the console's code page, and letters
// outside it come back broken. What it prints goes to the screen as it comes. It ends
// when it finishes, when its time is up, when the person stops it, or with the answer.
pub(crate) async fn run_command(
    sink: &tauri::AppHandle,
    id: &str,
    n: usize,
    root: &Path,
    command: &str,
    secs: u64,
    show: impl Fn(String),
) -> Result<String, String> {
    let mut cmd = {
        let mut c = tokio::process::Command::new("powershell");
        c.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; {command}"),
        ]);
        // No console window flashes up for each command.
        c.creation_flags(0x0800_0000);
        c
    };
    cmd.current_dir(root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| format!("Could not start: {e}"))?;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut hold = Hold {
        app: sink.clone(),
        job: Job::around(&child),
        readers: Vec::new(),
        tasks: Vec::new(),
        armed: true,
    };
    if let Some(state) = sink.try_state::<Running>()
        && let Ok(mut slot) = state.0.lock()
    {
        *slot = Some((id.to_string(), n, tx.clone()));
    }
    if let Some(out) = child.stdout.take() {
        hold.readers.push(pour(out, tx.clone()));
    }
    if let Some(err) = child.stderr.take() {
        hold.readers.push(pour(err, tx.clone()));
    }
    let done = tx.clone();
    hold.tasks.push(tauri::async_runtime::spawn(async move {
        let code = child.wait().await.ok().and_then(|s| s.code());
        let _ = done.send(Ran::Done(code));
    }));
    let late = tx;
    hold.tasks.push(tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(secs)).await;
        let _ = late.send(Ran::Late);
    }));

    let mut printed = Printed::default();
    let end = loop {
        match rx.recv().await {
            Some(Ran::Out(t)) => {
                printed.add(&t);
                show(t);
            }
            Some(Ran::Done(code)) => break Ok(code),
            Some(Ran::Cut) => break Err("stopped by the person".to_string()),
            Some(Ran::Late) => break Err(format!("stopped after {secs} seconds")),
            None => break Ok(None),
        }
    };
    match end {
        Err(_) => hold.end(),
        Ok(_) => hold.armed = false,
    }
    // What was printed last may still be on its way when the command ends. Something it
    // left running may hold the pipe open for good, so this waits only a moment.
    let until = tokio::time::Instant::now() + Duration::from_millis(300);
    while let Ok(Some(ev)) = tokio::time::timeout_at(until, rx.recv()).await {
        if let Ran::Out(t) = ev {
            printed.add(&t);
            show(t);
        }
    }
    drop(hold);
    let said = printed.whole();
    match end {
        Ok(Some(0)) => Ok(format!("{said}\n[exit 0]")),
        Ok(Some(code)) => Err(format!("{said}\n[exit {code}]")),
        Ok(None) => Err(format!("{said}\n[ended without an exit code]")),
        Err(why) => Err(format!("{said}\n[{why}]")),
    }
}

// The beginning and the end of a long output, where what matters usually is.
pub(crate) fn clipped(text: &str) -> String {
    let n = text.chars().count();
    if n <= MOST_SEEN {
        return text.trim_end().to_string();
    }
    let head: String = text.chars().take(MOST_SEEN / 2).collect();
    let tail: String = text.chars().skip(n - MOST_SEEN / 2).collect();
    format!(
        "{head}\n… {} characters left out …\n{}",
        n - MOST_SEEN,
        tail.trim_end()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_command_gets_the_time_it_asks_within_the_most() {
        assert_eq!(seconds_within(2, &Value::Null), Ok(120));
        assert_eq!(seconds_within(1, &Value::Null), Ok(60));
        assert_eq!(seconds_within(60, &json!(900)), Ok(900));
        assert_eq!(seconds_within(10, &json!(3600)), Ok(600));
        assert!(seconds_within(10, &json!(0)).is_err());
        assert!(seconds_within(10, &json!("90")).is_err());
        assert!(seconds_within(10, &json!(-5)).is_err());
    }

    #[test]
    fn what_a_command_prints_is_kept_at_both_ends() {
        let mut p = Printed::default();
        p.add(
            "start
",
        );
        assert_eq!(p.whole(), "start");
        let filler = "x".repeat(Printed::ROOM);
        for _ in 0..6 {
            p.add(&filler);
        }
        p.add("end");
        let w = p.whole();
        assert!(w.starts_with("start") && w.ends_with("end"));
        assert!(w.chars().count() < MOST_SEEN + 200);
    }

    #[test]
    fn a_long_output_keeps_its_beginning_and_end() {
        let long = format!("{}{}", "a".repeat(MOST_SEEN), "z".repeat(10));
        let cut = clipped(&long);
        assert!(cut.starts_with('a') && cut.ends_with('z'));
        assert!(cut.contains("10 characters left out"));
        assert_eq!(clipped("short\n"), "short");
    }
}
