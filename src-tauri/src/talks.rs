// What each project keeps in the app's own place: its conversations and its memory. The
// copies of what was attached sit beside them, kept by the attachments' own file.

use crate::paths::project_dir;
use crate::root_of;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tauri::Manager;

// How many conversations a project keeps. Past this the oldest go, so the store does not
// grow without anyone deciding that it should.
const KEEP: usize = 30;

// A conversation as the screen keeps it. The turns are the screen's own objects and are
// kept as they are: this side stores them and never reads inside them.
#[derive(Serialize, Deserialize)]
pub(crate) struct Talk {
    id: String,
    title: String,
    turns: Vec<Value>,
}

#[derive(Serialize)]
pub(crate) struct TalkInfo {
    id: String,
    title: String,
    turns: usize,
    at: u64,
}

fn folder_of(app: &tauri::AppHandle, project: &str) -> Result<PathBuf, String> {
    project_dir(&root_of(app)?, project).ok_or_else(|| "No such project.".to_string())
}

// One folder per project, named so a person opening the store can tell which is which:
// the project's folder name, then a short mark of its whole path, so two projects with
// one name in two places stay apart. The mark is taken from the resolved path in lower
// case, since this system does not tell C:\A from c:\a.
pub(crate) fn store_of(app: &tauri::AppHandle, project: &str) -> Result<PathBuf, String> {
    let dir = folder_of(app, project)?;
    let whole = fs::canonicalize(&dir)
        .unwrap_or_else(|_| dir.clone())
        .to_string_lossy()
        .to_lowercase();
    let name = readable(
        &dir.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
    );
    let store = app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?
        .join("talks")
        .join(format!("{name}-{:08x}", fnv(&whole) as u32));
    Ok(store)
}

// The project's folder is made the first time something is written into it, not when it
// is looked at: opening the app leaves nothing behind.
pub(crate) fn made(store: PathBuf) -> Result<PathBuf, String> {
    fs::create_dir_all(&store).map_err(|e| e.to_string())?;
    Ok(store)
}

// A project with nothing left in it leaves no folder behind, and the store none either.
// Removing a folder only succeeds when it is empty, so a failure here means "still in use".
pub(crate) fn tidy(store: &std::path::Path) {
    if fs::remove_dir(store).is_ok()
        && let Some(talks) = store.parent()
    {
        let _ = fs::remove_dir(talks);
    }
}

// A folder name made safe to be one: letters and digits of any script stay, the rest
// becomes an underscore, and it is kept short.
pub(crate) fn readable(name: &str) -> String {
    let kept: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    if kept.is_empty() {
        "folder".into()
    } else {
        kept
    }
}

// FNV-1a: the same path gives the same mark on every run and every build, which the
// standard library's hasher does not promise.
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

// A conversation's name is the time it began, digits and dashes only, so it cannot name
// a file anywhere but in its own store.
pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.chars().all(|c| c.is_ascii_digit() || c == '-')
}

// Written whole beside the old one and moved over it, so a crash or a full disk
// mid-write leaves the last good copy rather than half of a new one. The copy's name is
// the whole name with one more ending, so it cannot land on a neighbour of the same stem.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    // One write at a time: two saves of one file at once would write the same `.part`
    // over each other, and one would rename the other's half-written file into place.
    static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let mut name = path.file_name().ok_or("no file name")?.to_os_string();
    name.push(".part");
    let part = path.with_file_name(name);
    let done = fs::write(&part, bytes).and_then(|_| fs::rename(&part, path));
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done.map_err(|e| e.to_string())
}

// Last used first: a conversation begun long ago and still being added to is the one
// to come back to, and the last one to be let go.
fn talk_ids(store: &PathBuf) -> Vec<String> {
    let mut ids: Vec<(u64, String)> = fs::read_dir(store)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    let id = name.strip_suffix(".json")?.to_string();
                    valid_id(&id).then(|| (touched(&e.path()), id))
                })
                .collect()
        })
        .unwrap_or_default();
    ids.sort_unstable_by(|a, b| b.cmp(a));
    ids.into_iter().map(|(_, id)| id).collect()
}

fn touched(path: &PathBuf) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

// Last used first.
#[tauri::command(async)]
pub(crate) fn talk_list(app: tauri::AppHandle, project: String) -> Result<Vec<TalkInfo>, String> {
    let store = store_of(&app, &project)?;
    Ok(talk_ids(&store)
        .into_iter()
        .filter_map(|id| {
            let path = store.join(format!("{id}.json"));
            let talk: Talk = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
            let at = touched(&path) / 1000;
            Some(TalkInfo {
                id,
                title: talk.title,
                turns: talk.turns.len(),
                at,
            })
        })
        .collect())
}

#[tauri::command(async)]
pub(crate) fn talk_load(
    app: tauri::AppHandle,
    project: String,
    id: String,
) -> Result<Talk, String> {
    if !valid_id(&id) {
        return Err("No such conversation.".into());
    }
    let path = store_of(&app, &project)?.join(format!("{id}.json"));
    let bytes = fs::read(&path).map_err(|_| "No such conversation.".to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

// Kept whole after every answer. Past `KEEP`, the oldest are let go.
#[tauri::command(async)]
pub(crate) fn talk_save(app: tauri::AppHandle, project: String, talk: Talk) -> Result<(), String> {
    if !valid_id(&talk.id) {
        return Err("A conversation is named by the time it began.".into());
    }
    let store = made(store_of(&app, &project)?)?;
    let bytes = serde_json::to_vec(&talk).map_err(|e| e.to_string())?;
    write_whole(&store.join(format!("{}.json", talk.id)), &bytes)?;
    for old in talk_ids(&store).into_iter().skip(KEEP) {
        let _ = fs::remove_file(store.join(format!("{old}.json")));
        let _ = fs::remove_dir_all(store.join(&old));
    }
    // Files attached to a conversation that was never sent have no conversation to go
    // with. Only this one can still be waiting for its first answer.
    if let Ok(rd) = fs::read_dir(&store) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if e.path().is_dir()
                && valid_id(&name)
                && name != talk.id
                && !store.join(format!("{name}.json")).exists()
            {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }
    Ok(())
}

// One conversation, or with no name every conversation of the project. The memory stays.
#[tauri::command(async)]
// With `keep_files`, a conversation's attachments stay: rewound to nothing with its files
// back in the box, they still belong to it.
pub(crate) fn talk_delete(
    app: tauri::AppHandle,
    project: String,
    id: Option<String>,
    keep_files: Option<bool>,
) -> Result<(), String> {
    let store = store_of(&app, &project)?;
    let ids = match id {
        Some(one) if valid_id(&one) => vec![one],
        Some(_) => return Err("No such conversation.".into()),
        None => {
            // Everything, including files attached to a conversation never sent.
            let mut all = talk_ids(&store);
            if let Ok(rd) = fs::read_dir(&store) {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if e.path().is_dir() && valid_id(&name) && !all.contains(&name) {
                        all.push(name);
                    }
                }
            }
            all
        }
    };
    for one in ids {
        match fs::remove_file(store.join(format!("{one}.json"))) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        if keep_files == Some(true) {
            continue;
        }
        match fs::remove_dir_all(store.join(&one)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    tidy(&store);
    Ok(())
}

#[tauri::command(async)]
pub(crate) fn memory_read(app: tauri::AppHandle, project: String) -> Result<String, String> {
    let path = store_of(&app, &project)?.join("memory.md");
    Ok(fs::read_to_string(path).unwrap_or_default())
}

// The model's `remember` writes the memory. Emptied, the file goes: no memory is the
// state asked for.
pub(crate) fn keep_memory(app: &tauri::AppHandle, project: &str, text: &str) -> Result<(), String> {
    let store = store_of(app, project)?;
    if text.trim().is_empty() {
        match fs::remove_file(store.join("memory.md")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
        tidy(&store);
        return Ok(());
    }
    write_whole(&made(store)?.join("memory.md"), text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_store_is_named_readably_and_the_same_every_time() {
        assert_eq!(readable("Refdex"), "Refdex");
        assert_eq!(readable("내 문서"), "내_문서");
        assert_eq!(readable("a/b\\c:d"), "a_b_c_d");
        assert_eq!(readable(""), "folder");
        // The published FNV-1a values, so the mark cannot drift between builds.
        assert_eq!(fnv(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv("a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn a_conversation_name_cannot_point_outside_its_store() {
        assert!(valid_id("20261201-143205"));
        assert!(!valid_id(""));
        assert!(!valid_id("../settings"));
        assert!(!valid_id("a.json"));
        assert!(!valid_id(&"1".repeat(33)));
    }
}
