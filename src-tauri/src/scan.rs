// Walking the picked folder: what counts as a project, what counts as a document,
// and what is stepped over on the way down.

use crate::git::git_out;
use crate::paths::VCS;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

// Folders never worth walking into. Skipping before descending is what keeps a big
// folder fast to open. A repository's own workings (`VCS`) are left out wherever they are
// found; these only in a folder no repository speaks for. Inside one, git says what to
// leave out.
pub(crate) const SKIP: &[&str] = &[
    "node_modules",
    "target",
    "build",
    "dist",
    "bin",
    "obj",
    "vendor",
    "__pycache__",
    "venv",
];
#[derive(Serialize)]
struct Doc {
    path: String,
    stamp: u64,
}
#[derive(Serialize)]
pub(crate) struct Index {
    root: String,
    // The whole path, for the one place the screen has to say which folder this is.
    path: String,
    docs: Vec<Doc>,
}
// The one thing git is asked: which paths it would keep out of the way. `.gitignore` at
// every level, the one in the user's home and `.git/info/exclude` all apply, and none of
// that syntax has to be understood here. `-z` because git otherwise escapes any name
// that is not plain ASCII, and a document named in Korean would come back as digits.
// `--directory` so an ignored folder answers as itself instead of everything inside it.
//
// The answer is held for a short while. It changes only when a `.gitignore` does, while
// the folder is read every three seconds and each repository costs a process to ask —
// five of them measured at 395ms a round. What documents exist is still read from the
// folder itself, so one written a second ago is on screen at the next read.
fn ignored_in(dir: &Path) -> std::sync::Arc<std::collections::HashSet<String>> {
    use std::collections::HashSet;
    use std::ffi::OsStr;
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    // What one folder's answer costs to keep: when it was taken, and the names.
    type Held = HashMap<PathBuf, (Instant, Arc<HashSet<String>>)>;

    const HOLD: Duration = Duration::from_secs(10);
    static HELD: OnceLock<Mutex<Held>> = OnceLock::new();
    let held = HELD.get_or_init(|| Mutex::new(HashMap::new()));

    if let Ok(map) = held.lock()
        && let Some((since, got)) = map.get(dir)
        && since.elapsed() < HOLD
    {
        return got.clone();
    }
    let mut paths = HashSet::new();
    if let Some(out) = git_out(
        dir,
        &[
            OsStr::new("ls-files"),
            OsStr::new("-z"),
            OsStr::new("--others"),
            OsStr::new("--ignored"),
            OsStr::new("--exclude-standard"),
            OsStr::new("--directory"),
        ],
    ) {
        for p in out.split('\0') {
            if !p.is_empty() {
                paths.insert(p.to_string());
            }
        }
    }
    let got = Arc::new(paths);
    if let Ok(mut map) = held.lock() {
        map.insert(dir.to_path_buf(), (Instant::now(), got.clone()));
    }
    got
}
// Where a repository sits under the folder being read, and what it hides.
struct Repo {
    base: String,
    hidden: std::sync::Arc<std::collections::HashSet<String>>,
}
impl Repo {
    // True when this repository keeps the folder out of the way. Asked with the slash
    // git writes after a folder's name.
    //
    // Folders only. What the ignore file is for here is saying where not to look —
    // the trees of build output and fetched packages that would otherwise drown the
    // list. A single document named in it is a different matter: a working note is
    // kept out of a repository precisely because it is not for anyone else, and it is
    // still the writer's to read. Hiding it would take a document away from the one
    // person the app is for.
    fn hides(&self, rel: &str) -> bool {
        let inner = if self.base.is_empty() {
            Some(rel)
        } else {
            rel.strip_prefix(&self.base)
                .and_then(|r| r.strip_prefix('/'))
        };
        inner.is_some_and(|k| self.hidden.contains(&format!("{k}/")))
    }
}
pub(crate) fn walk(root: &Path) -> Index {
    let mut docs = Vec::new();
    // Depth is counted so a pathological tree cannot hold the walk forever. Nothing
    // anyone files by hand goes this deep.
    const DEEP: usize = 32;
    let mut repos: Vec<Repo> = Vec::new();
    // A repository found on the way says what to leave out until a nested one takes over.
    // Where there is none there is nothing to ask, and the names below stand in.
    let mut stack = vec![(root.to_path_buf(), 0usize, None::<usize>)];
    if root.join(".git").exists() {
        repos.push(Repo {
            base: String::new(),
            hidden: ignored_in(root),
        });
        stack[0].2 = Some(0);
    }
    while let Some((dir, depth, repo)) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let full = entry.path();
            let tail = match full.strip_prefix(root) {
                Ok(t) => t,
                Err(_) => continue,
            };
            let rel = tail.to_string_lossy().replace('\\', "/");
            let name = entry.file_name().to_string_lossy().to_string();
            // A link or junction leads somewhere the folder does not hold: what it points
            // at is not served, and one pointing back up turns the walk into a loop.
            if entry.file_type().is_ok_and(|t| t.is_symlink()) {
                continue;
            }
            if full.is_dir() {
                // A repository's own workings are never reading matter, and git does not
                // name them as hidden because to git they are not there at all.
                if VCS.contains(&name.as_str()) {
                    continue;
                }
                // What a tool generated is not the folder's reading matter, and walking
                // it would bury the documents under it. The page inside is still served
                // when a document links to it — that path does not come through here.
                if name == "graphify-out" {
                    continue;
                }
                let mine = if full.join(".git").exists() {
                    repos.push(Repo {
                        base: rel.clone(),
                        hidden: ignored_in(&full),
                    });
                    Some(repos.len() - 1)
                } else if let Some(i) = repo {
                    if repos[i].hides(&rel) {
                        continue;
                    }
                    repo
                } else {
                    // Outside a repository there is no one to ask. A folder whose name
                    // starts with a dot belongs to a tool rather than to a reader, and
                    // the rest are the names build output is piled under.
                    if name.starts_with('.') || SKIP.contains(&name.as_str()) {
                        continue;
                    }
                    repo
                };
                if depth < DEEP {
                    stack.push((full, depth + 1, mine));
                }
                continue;
            }
            if full
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("md"))
                != Some(true)
            {
                continue;
            }
            let stamp = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            docs.push(Doc { path: rel, stamp });
        }
    }
    docs.sort_by(|a, b| a.path.cmp(&b.path));
    Index {
        root: root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        path: root.to_string_lossy().to_string(),
        docs,
    }
}

#[cfg(test)]
mod tests {
    use super::walk;

    // A junction back to the top must not be walked: it would list every document again
    // under a path that is not served, once per level until the depth cap.
    #[cfg(windows)]
    #[test]
    fn walk_skips_a_junction() {
        let root = std::env::temp_dir().join("refdex-walk-test");
        std::fs::remove_dir_all(&root).ok();
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.md"), "x").unwrap();
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(root.join("back"))
            .arg(&root)
            .output()
            .unwrap();
        assert!(made.status.success());
        let paths: Vec<String> = walk(&root).docs.into_iter().map(|d| d.path).collect();
        // The junction goes first, so its target is not touched.
        std::fs::remove_dir(root.join("back")).ok();
        std::fs::remove_dir_all(&root).ok();
        assert_eq!(paths, vec!["a.md".to_string()]);
    }
}
