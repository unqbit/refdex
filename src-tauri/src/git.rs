// Asking git about the folder: which branch, what changed, and how a document read
// at some commit.

use crate::paths::inside;
use crate::root_of;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

#[derive(Serialize)]
pub(crate) struct Commit {
    sha: String,
    when: String,
    subject: String,
    body: String,
    // The trailer lines of the message, kept apart from the reason above.
    marks: Vec<String>,
    // What the document was called at that commit. A renamed document keeps its history,
    // and an older change can only be read back under the name it had then.
    name: String,
    // Every document the change touched, and what it did to each. Filled only when the
    // whole project was asked for; one document's own record does not need it.
    touched: Vec<Touch>,
    // When it was made, as a plain number. Only used to put two answers in one order.
    at: u64,
}
// `how` is git's own letter: A put in, D taken out, M altered, R moved. `from` carries
// the old name of a move, which is the only place the two names stand together.
#[derive(Serialize)]
struct Touch {
    how: String,
    name: String,
    from: String,
}
// Splits a path the page asked for into the folder to run git in and the file name to
// hand it. The name never reaches a shell line: it goes as its own argument.
pub(crate) fn locate(app: &tauri::AppHandle, path: &str) -> Option<(PathBuf, std::ffi::OsString)> {
    use std::ffi::OsStr;
    let root = root_of(app).ok()?;
    let full = inside(&root, path)?;
    let dir = full.parent()?.to_path_buf();
    let name = full.file_name()?.to_os_string();
    // git is run where the repository starts, so the names it prints and the names it
    // is handed are the same kind: both counted from the top. Run it in the document's
    // own folder instead and a renamed file answers with a name this side cannot use.
    let prefix = match git_out(
        &dir,
        &[OsStr::new("rev-parse"), OsStr::new("--show-prefix")],
    ) {
        Some(p) => p.trim().to_string(),
        None => return Some((dir, name)),
    };
    let mut top = dir.clone();
    for _ in prefix.split('/').filter(|s| !s.is_empty()) {
        top = match top.parent() {
            Some(t) => t.to_path_buf(),
            None => return Some((dir, name)),
        };
    }
    let rel = format!("{}{}", prefix, name.to_string_lossy());
    Some((top, std::ffi::OsString::from(rel)))
}
// A commit and the name a document had there, as the History pane asks for them. Neither
// touches disk, so only their shape is checked: a commit is its hash, and a name has no
// root and does not climb out. No name, or the one it has now, is the one it has now.
pub(crate) fn at_commit(
    app: &tauri::AppHandle,
    path: &str,
    sha: &str,
    was: Option<&str>,
) -> Option<(PathBuf, String)> {
    if sha.is_empty() || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let (dir, now) = locate(app, path)?;
    let now = now.to_string_lossy().to_string();
    let name = match was.filter(|w| !w.is_empty() && *w != now) {
        None => now,
        Some(w)
            if Path::new(w)
                .components()
                .all(|c| matches!(c, Component::Normal(_))) =>
        {
            w.to_string()
        }
        Some(_) => return None,
    };
    Some((dir, name))
}
pub(crate) fn git_out(dir: &Path, args: &[&std::ffi::OsStr]) -> Option<String> {
    let mut cmd = std::process::Command::new("git");
    // Document names are taken as plain names. Without this a file whose name holds
    // `*` or `?` would be read as a pattern and answer for other files than itself.
    cmd.arg("-C").arg(dir).arg("--literal-pathspecs");
    // A repository's own config can name a program for git to run while it reads the
    // index or shows a change. Without these, opening a folder that holds someone else's
    // repository runs whatever that repository asks for, with no click.
    cmd.args(["-c", "core.fsmonitor=false"]);
    match args.split_first() {
        Some((first, rest)) if *first == "show" || *first == "log" => {
            cmd.arg(first)
                .args(["--no-textconv", "--no-ext-diff"])
                .args(rest);
        }
        _ => {
            cmd.args(args);
        }
    }
    #[cfg(windows)]
    {
        // A window app owns no console. Without this every call flashes one open.
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    // The messages are written in the same language as the documents, so a byte that is
    // not valid here must not throw the whole history away.
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}
// The documents keep only what is true now, so the reasons behind what they used to say
// live in the commit messages and nowhere else. The whole message body is carried back,
// not the subject alone, because the body is the part that holds the reason.
// `skip` is how many of the newest commits to pass over, so the pane can ask for the
// next page instead of holding the whole history in one answer.
// `whole` asks for the project's own record rather than one document's: every change,
// including the ones that took a document away. A document that is gone from disk can
// be reached no other way — there is nothing left to open and ask about.
// Which line of work the record below belongs to. `--show-current` is used rather
// than `rev-parse`, because on a repository whose first commit is not made yet the
// latter has no HEAD to resolve while this still names the branch being started.
#[tauri::command(async)]
pub(crate) fn branch(app: tauri::AppHandle, path: String) -> Option<String> {
    use std::ffi::OsStr;
    let (dir, _) = locate(&app, &path)?;
    let out = git_out(&dir, &[OsStr::new("branch"), OsStr::new("--show-current")])?;
    let name = out.trim().to_string();
    // Empty means the work is not on a branch at all: a commit checked out by its own
    // name. Saying so is better than printing nothing, because the record below is
    // still real and still has to belong to something.
    Some(if name.is_empty() {
        String::from("detached")
    } else {
        name
    })
}
#[tauri::command(async)]
pub(crate) fn doc_log(
    app: tauri::AppHandle,
    path: String,
    skip: Option<u32>,
    whole: Option<bool>,
    find: Option<String>,
    page: u32,
) -> Option<Vec<Commit>> {
    use std::ffi::OsStr;
    let (dir, name) = locate(&app, &path)?;
    // How many one ask brings back is the pane's to say; it is held to a size git
    // answers quickly.
    let page = page.clamp(1, 200);
    let count = page.to_string();
    let all = whole.unwrap_or(false);
    // A word, with the whole project asked for, is put to the record two ways: as
    // something a message might say, and as a document the project once had. The second
    // is the one that reaches a document no longer on disk — a name git no longer finds
    // on disk is still a name it knows. The two answers are put together by hash.
    if let Some(word) = find.as_deref().filter(|w| all && !w.trim().is_empty()) {
        let word = word.trim();
        let said = format!("--grep={}", word);
        let mut found: Vec<Commit> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for run in 0..2 {
            let mut args: Vec<&OsStr> = vec![
                OsStr::new("log"),
                OsStr::new("--name-status"),
                OsStr::new("-M"),
                OsStr::new("-n"),
                OsStr::new(count.as_str()),
                OsStr::new(FMT),
            ];
            if run == 0 {
                args.push(OsStr::new("-i"));
                args.push(OsStr::new(said.as_str()));
            } else {
                args.push(OsStr::new("--"));
                args.push(OsStr::new(word));
            }
            if let Some(out) = git_out(&dir, &args) {
                for c in read_log(&out, &name.to_string_lossy()) {
                    if !seen.contains(&c.sha) {
                        seen.push(c.sha.clone());
                        found.push(c);
                    }
                }
            }
        }
        // Newest first, the way every other list here stands.
        found.sort_by_key(|c| std::cmp::Reverse(c.at));
        found.truncate(page as usize);
        return Some(found);
    }
    // git drops `--skip` when it follows a rename, so the newer pages are asked for too
    // and passed over here.
    let skip = skip.unwrap_or(0) as usize;
    let upto = (skip + page as usize).to_string();
    let mut args: Vec<&OsStr> = vec![OsStr::new("log")];
    if all {
        // What each change did to each document: put in, taken out, moved, altered.
        args.push(OsStr::new("--name-status"));
        args.push(OsStr::new("-M"));
    } else {
        // A renamed document keeps the history it had under its old name, and
        // --name-only prints the name it carried at each of those commits.
        args.push(OsStr::new("--follow"));
        args.push(OsStr::new("--name-only"));
    }
    args.extend_from_slice(&[OsStr::new("-n"), OsStr::new(upto.as_str()), OsStr::new(FMT)]);
    if !all {
        args.push(OsStr::new("--"));
        args.push(&name);
    }
    let out = git_out(&dir, &args)?;
    Some(
        read_log(&out, &name.to_string_lossy())
            .into_iter()
            .skip(skip)
            .collect(),
    )
}
// Unit and record separators, so a message holding newlines survives the parse. The
// stamp at the end is only for putting two answers in one order.
const FMT: &str = "--format=%h%x1f%ar%x1f%s%x1f%b%x1f%ct%x1e";
fn read_log(out: &str, now: &str) -> Vec<Commit> {
    // That name is printed after the record it belongs to, so every piece of the split
    // holds the tail of one commit and the head of the next.
    let mut list: Vec<Commit> = Vec::new();
    let mut held: Option<(String, String, String, String, Vec<String>, u64)> = None;
    for piece in out.split('\u{1e}') {
        // A record always opens with the hash and a unit separator on one line, and a
        // name never holds one. So the record begins at the line carrying the first
        // separator, and whatever stands above that line is the name of the commit
        // before it. Splitting on a blank line instead would cut inside a message.
        let (names, rec) = match piece.find('\u{1f}') {
            Some(u) => {
                let head = piece[..u].rfind('\n').map(|n| n + 1).unwrap_or(0);
                (&piece[..head], &piece[head..])
            }
            None => (piece, ""),
        };
        if let Some((sha, when, subject, body, marks, at)) = held.take() {
            let (was, touched) = read_names(names, now);
            list.push(Commit {
                sha,
                when,
                subject,
                body,
                marks,
                name: was,
                touched,
                at,
            });
        }
        let rec = rec.trim_start_matches(['\n', '\r']);
        if rec.trim().is_empty() {
            continue;
        }
        let mut f = rec.split('\u{1f}');
        let sha = f.next().unwrap_or("").to_string();
        let when = f.next().unwrap_or("").to_string();
        let subject = f.next().unwrap_or("").to_string();
        let (body, marks) = split_trailers(f.next().unwrap_or(""));
        let at = f.next().unwrap_or("").trim().parse::<u64>().unwrap_or(0);
        if !sha.is_empty() {
            held = Some((sha, when, subject, body, marks, at));
        }
    }
    if let Some((sha, when, subject, body, marks, at)) = held.take() {
        list.push(Commit {
            sha,
            when,
            subject,
            body,
            marks,
            name: now.to_string(),
            touched: Vec::new(),
            at,
        });
    }
    list
}
// The lines git prints under a commit. Without a status letter they are plain names and
// the first one is the name the followed document carried; with one they say what the
// change did to each document it touched.
fn read_names(block: &str, now: &str) -> (String, Vec<Touch>) {
    let mut was = String::new();
    let mut touched = Vec::new();
    for line in block.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        let mut cut = line.split('\t');
        let head = cut.next().unwrap_or("");
        match cut.next() {
            Some(first) => {
                let how = head.chars().next().unwrap_or('M').to_string();
                // A move prints the old name and then the new one.
                let (name, from) = match cut.next() {
                    Some(second) => (second.to_string(), first.to_string()),
                    None => (first.to_string(), String::new()),
                };
                if was.is_empty() {
                    was = name.clone();
                }
                touched.push(Touch { how, name, from });
            }
            None => {
                if was.is_empty() {
                    was = head.to_string();
                }
            }
        }
    }
    if was.is_empty() {
        was = now.to_string();
    }
    (was, touched)
}
// A document as it stood at one change. This is the only way to a document that is no
// longer on disk: there is nothing to open and ask about, so the record is asked instead.
// A change that took the document away has nothing under its own hash, and the version
// wanted is the one just before it — so that is tried next, and the answer says which
// of the two it came from.
#[derive(Serialize)]
pub(crate) struct Past {
    text: String,
    gone: bool,
}
#[tauri::command(async)]
pub(crate) fn doc_at(
    app: tauri::AppHandle,
    path: String,
    sha: String,
    was: String,
) -> Option<Past> {
    use std::ffi::OsStr;
    let (dir, name) = at_commit(&app, &path, &sha, Some(&was))?;
    for (spec, gone) in [
        (format!("{sha}:{name}"), false),
        (format!("{sha}~1:{name}"), true),
    ] {
        if let Some(text) = git_out(&dir, &[OsStr::new("show"), OsStr::new(spec.as_str())]) {
            return Some(Past { text, gone });
        }
    }
    None
}
// Git's trailers are bookkeeping that every commit carries. The reader is here for the
// reason the document changed, and a signature line is not it — so the two are handed
// over apart, and the screen gives each the weight it is due. Only a key of plain
// letters counts as one, so a sentence that happens to hold a colon stays in the reason.
fn split_trailers(body: &str) -> (String, Vec<String>) {
    let mut lines: Vec<&str> = body.lines().collect();
    let mut marks: Vec<String> = Vec::new();
    while let Some(last) = lines.last() {
        let t = last.trim();
        if t.is_empty() {
            lines.pop();
            continue;
        }
        let is_mark = t.split_once(": ").is_some_and(|(key, _)| {
            !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });
        if !is_mark {
            break;
        }
        marks.push(t.to_string());
        lines.pop();
    }
    // Popped from the bottom, so they come back in the order they were written.
    marks.reverse();
    (
        lines
            .join(
                "
",
            )
            .trim_end()
            .to_string(),
        marks,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signature_line_is_kept_apart_from_the_reason() {
        let body =
            "Why this was done.\n\nSigned-off-by: Someone <a@b.c>\nCo-Authored-By: X <y@z>\n";
        let (reason, marks) = split_trailers(body);
        assert_eq!(reason, "Why this was done.");
        assert_eq!(
            marks,
            vec!["Signed-off-by: Someone <a@b.c>", "Co-Authored-By: X <y@z>"]
        );
        // A line that merely holds a colon is prose, not a trailer.
        let keep = "It broke here: the second call.";
        assert_eq!(split_trailers(keep), (keep.to_string(), Vec::new()));
    }
}
