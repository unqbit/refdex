// The AI's tools: what the model is told it can do, and each one carried out here.
// Running a command is its own file.

use crate::paths::{VCS, within};
use crate::run::{MOST_SEEN, clipped, run_command, seconds};
use crate::scan::SKIP;
use crate::talks::{keep_memory, write_whole};
use crate::term::printed;
use serde::Serialize;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

// What a tool hands back is cut at these sizes, so one large file does not fill the
// conversation by itself.
pub(crate) const MOST_READ: u64 = 256 * 1024;
const MOST_FOUND: usize = 100;
const MOST_LISTED: usize = 500;

// One tool call as the screen sees it: its line as it starts and ends, and for a command
// what it prints as it prints it (`out` state), then the whole of what the AI was given.
#[derive(Clone, Serialize)]
struct AiTool {
    id: String,
    n: usize,
    tool: String,
    what: String,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    out: Option<String>,
    // The file a write or an edit changed, so its line can open it.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
}

// What the model is told it can do. Every tool streams its input as it is written, so a
// long file arrives without a silent wait; the input is checked here before it is used.
pub(crate) fn tools() -> Value {
    fn tool(name: &str, about: &str, props: Value, need: &[&str]) -> Value {
        json!({
            "name": name,
            "description": about,
            "input_schema": { "type": "object", "properties": props, "required": need },
            "eager_input_streaming": true,
        })
    }
    let path =
        json!({ "type": "string", "description": "Relative to the folder, `/` between parts." });
    json!([
        tool(
            "list_dir",
            "List what is in a folder. Folders end with `/`.",
            json!({ "path": path }),
            &["path"]
        ),
        tool(
            "read_file",
            "Read a text file whole.",
            json!({ "path": path }),
            &["path"]
        ),
        tool(
            "find_text",
            "Find lines containing some text, ignoring case, in the files under a folder.",
            json!({ "text": { "type": "string" }, "path": path }),
            &["text"]
        ),
        tool(
            "write_file",
            "Create a file, or replace one completely, with the given text.",
            json!({ "path": path, "content": { "type": "string" } }),
            &["path", "content"]
        ),
        tool(
            "edit_file",
            "Replace one exact piece of a file with another. The piece must occur exactly once.",
            json!({ "path": path, "old": { "type": "string" }, "new": { "type": "string" } }),
            &["path", "old", "new"]
        ),
        tool(
            "run_command",
            "Run a PowerShell command, starting in the folder. Not limited to the folder.",
            json!({
                "command": { "type": "string" },
                "timeout": {
                    "type": "integer",
                    "description": "Seconds to allow it, within the longest your instructions give.",
                },
            }),
            &["command"]
        ),
        tool(
            "read_terminal",
            "Read what this project's shells in the terminal tab printed lately: the project's own shell, and any command run in a shell of its own.",
            json!({}),
            &[],
        ),
        tool(
            "ask_person",
            "Ask the person to choose before you go on. They pick an option or answer in their own words.",
            json!({
                "question": { "type": "string" },
                "options": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Two to four short options.",
                },
            }),
            &["question", "options"]
        ),
        tool(
            "remember",
            "Replace this project's memory, which is sent before every question. Keep it short.",
            json!({ "text": { "type": "string" } }),
            &["text"]
        ),
    ])
}

fn text_of(path: &Path, shown: &str) -> Result<String, String> {
    let size = fs::metadata(path)
        .map_err(|_| format!("`{shown}` is not there."))?
        .len();
    if size > MOST_READ {
        return Err(format!(
            "`{shown}` is {size} bytes, more than this tool reads at once. Use find_text, or run_command to read part of it."
        ));
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|_| format!("`{shown}` is not text."))
}

fn want<'a>(input: &'a Value, key: &str) -> Result<&'a str, String> {
    input[key]
        .as_str()
        .ok_or_else(|| format!("`{key}` is missing or not text."))
}

// One call, run and described. The screen is told as it starts and as it ends, in one
// short line, so the person sees what the model is doing while it does it.
pub(crate) async fn use_tool(
    sink: &tauri::AppHandle,
    id: &str,
    n: usize,
    root: &Path,
    project: &str,
    call: &Value,
) -> (String, bool) {
    let name = call["name"].as_str().unwrap_or("");
    let input = &call["input"];
    let changed = matches!(name, "write_file" | "edit_file")
        .then(|| input["path"].as_str().unwrap_or("").to_string())
        .filter(|p| !p.is_empty());
    let tell = |what: String, state: &'static str, out: Option<String>| {
        let _ = tauri::Emitter::emit(
            sink,
            "ai-tool",
            AiTool {
                id: id.to_string(),
                n,
                tool: name.to_string(),
                what,
                state,
                out,
                path: changed.clone(),
            },
        );
    };
    if let Some(raw) = call["refdex_raw"].as_str() {
        tell(
            format!("{name}: the request did not arrive whole"),
            "fail",
            None,
        );
        return (json!({ "INVALID_JSON": raw }).to_string(), false);
    }
    let label = match name {
        "list_dir" => format!("list /{}", input["path"].as_str().unwrap_or("")),
        "read_file" => format!("read {}", input["path"].as_str().unwrap_or("")),
        "find_text" => format!("find “{}”", input["text"].as_str().unwrap_or("")),
        "write_file" => format!("write {}", input["path"].as_str().unwrap_or("")),
        "edit_file" => format!("edit {}", input["path"].as_str().unwrap_or("")),
        "run_command" => format!("run `{}`", input["command"].as_str().unwrap_or("")),
        "remember" => "remember".to_string(),
        "read_terminal" => "read terminal".to_string(),
        other => other.to_string(),
    };
    tell(label.clone(), "run", None);
    let done = match name {
        // File work blocks, so it runs off the answer's own task: a stop then takes effect
        // at this wait instead of after the work.
        "list_dir" | "read_file" | "find_text" | "write_file" | "edit_file" => {
            let (root, name, input) = (root.to_path_buf(), name.to_string(), input.clone());
            tauri::async_runtime::spawn_blocking(move || file_tool(&root, &name, &input))
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
        }
        "run_command" => match (want(input, "command"), seconds(sink, input)) {
            (Ok(c), Ok(secs)) => {
                let show = |text: String| tell(text, "out", None);
                run_command(sink, id, n, root, c, secs, show).await
            }
            (Err(e), _) | (_, Err(e)) => Err(e),
        },
        "remember" => want(input, "text").and_then(|t| {
            keep_memory(sink, project, t)?;
            Ok(format!(
                "The memory now holds {} characters.",
                t.chars().count()
            ))
        }),
        "read_terminal" => Ok(read_terminal(sink, project)),
        other => Err(format!("There is no tool called `{other}`.")),
    };
    // A command's line keeps to its last line, how it ended; its output unfolds below it.
    let command = name == "run_command";
    match done {
        Ok(said) => {
            tell(label, "ok", command.then(|| said.clone()));
            (said, true)
        }
        Err(why) => {
            let short = if command {
                why.lines().last().unwrap_or("").to_string()
            } else {
                why.clone()
            };
            tell(
                format!("{label} — {short}"),
                "fail",
                command.then(|| why.clone()),
            );
            (why, false)
        }
    }
}

fn file_tool(root: &Path, name: &str, input: &Value) -> Result<String, String> {
    match name {
        "list_dir" => list_dir(root, input),
        "read_file" => want(input, "path").and_then(|p| text_of(&within(root, p)?, p)),
        "find_text" => find_text(root, input),
        "write_file" => write_file(root, input),
        _ => edit_file(root, input),
    }
}

// The end of what each of the project's shells printed, newest first after its own.
fn read_terminal(app: &tauri::AppHandle, project: &str) -> String {
    let shells = printed(app, project);
    if shells.is_empty() {
        return "Nothing has run in this project's terminal since the app started.".into();
    }
    let mut said = String::new();
    for (run, up, text) in shells {
        let whose = match run {
            None => "The project's shell".to_string(),
            Some(r) => format!("A shell of its own for `{r}`"),
        };
        let n = text.chars().count();
        let tail: String = text.chars().skip(n.saturating_sub(MOST_SEEN / 2)).collect();
        said.push_str(&format!(
            "## {whose} ({})\n\n{}\n\n",
            if up { "still running" } else { "ended" },
            if tail.is_empty() {
                "(nothing printed)"
            } else {
                &tail
            }
        ));
    }
    clipped(&said)
}

fn list_dir(root: &Path, input: &Value) -> Result<String, String> {
    let shown = input["path"].as_str().unwrap_or("");
    let dir = within(root, shown)?;
    if !dir.is_dir() {
        return Err(format!("`{shown}` is not a folder."));
    }
    let mut names: Vec<String> = fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if e.path().is_dir() {
                format!("{name}/")
            } else {
                name
            }
        })
        .collect();
    names.sort_unstable();
    let more = names.len().saturating_sub(MOST_LISTED);
    names.truncate(MOST_LISTED);
    if more > 0 {
        names.push(format!("… and {more} more"));
    }
    Ok(if names.is_empty() {
        "(empty)".into()
    } else {
        names.join("\n")
    })
}

// Lines that hold the text, ignoring case, walking down from a folder and stepping over
// the same folders the folder scan does. Links and junctions are not followed: one could
// lead out of the folder, or back into itself.
fn find_text(root: &Path, input: &Value) -> Result<String, String> {
    let text = want(input, "text")?.to_lowercase();
    if text.is_empty() {
        return Err("`text` is empty.".into());
    }
    let start = within(root, input["path"].as_str().unwrap_or(""))?;
    let mut found = Vec::new();
    let mut stack = vec![start];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let path = e.path();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                if !VCS.contains(&name.as_str()) && !SKIP.contains(&name.as_str()) {
                    stack.push(path);
                }
                continue;
            }
            if fs::metadata(&path)
                .map(|m| m.len() > MOST_READ)
                .unwrap_or(true)
            {
                continue;
            }
            let Ok(body) = fs::read_to_string(&path) else {
                continue;
            };
            let shown = path
                .strip_prefix(root)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or(name);
            for (i, line) in body.lines().enumerate() {
                if line.to_lowercase().contains(&text) {
                    let cut: String = line.trim().chars().take(200).collect();
                    found.push(format!("{shown}:{}: {cut}", i + 1));
                    if found.len() >= MOST_FOUND {
                        found.push("… stopped at the first hundred".into());
                        return Ok(found.join("\n"));
                    }
                }
            }
        }
    }
    Ok(if found.is_empty() {
        "Nothing found.".into()
    } else {
        found.join("\n")
    })
}

fn write_file(root: &Path, input: &Value) -> Result<String, String> {
    let shown = want(input, "path")?;
    let content = want(input, "content")?;
    let path = within(root, shown)?;
    if path.is_dir() {
        return Err(format!("`{shown}` is a folder."));
    }
    if let Some(up) = path.parent() {
        fs::create_dir_all(up).map_err(|e| e.to_string())?;
    }
    let was = path.exists();
    write_whole(&path, content.as_bytes())?;
    Ok(format!(
        "{} `{shown}`, {} lines.",
        if was { "Replaced" } else { "Created" },
        content.lines().count()
    ))
}

fn edit_file(root: &Path, input: &Value) -> Result<String, String> {
    let shown = want(input, "path")?;
    let old = want(input, "old")?;
    let new = want(input, "new")?;
    if old.is_empty() {
        return Err("`old` is empty.".into());
    }
    let path = within(root, shown)?;
    let body = text_of(&path, shown)?;
    match body.matches(old).count() {
        0 => Err(format!(
            "The piece to replace is not in `{shown}`. Read the file again."
        )),
        1 => {
            write_whole(&path, body.replacen(old, new, 1).as_bytes())?;
            Ok(format!("Edited `{shown}`."))
        }
        k => Err(format!(
            "The piece occurs {k} times in `{shown}`. Include more around it."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_replaces_one_exact_piece() {
        let root = std::env::temp_dir().join(format!("refdex-edit-{}", std::process::id()));
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(root.join("docs/a.md"), "one two one").unwrap();
        let edit =
            |old: &str| edit_file(&root, &json!({"path":"docs/a.md","old":old,"new":"three"}));
        assert!(edit("one").unwrap_err().contains("2 times"));
        assert!(edit("four").is_err());
        assert!(edit("two").is_ok());
        assert_eq!(
            fs::read_to_string(root.join("docs/a.md")).unwrap(),
            "one three one"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
