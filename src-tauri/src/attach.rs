// Files attached to a conversation: what can go, the copy kept beside the conversation,
// and the block the provider reads it as.

use crate::talks::{made, readable, store_of, tidy, valid_id};
use crate::tools::MOST_READ;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Serialize;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

// What can be attached, and how much of it. Pictures and PDFs go as the provider's own
// blocks; anything else is sent as text, so it has to be text.
const MOST_PICTURE: u64 = 5 * 1024 * 1024;
const MOST_PDF: u64 = 32 * 1024 * 1024;

fn kind_of(name: &str) -> (&'static str, Option<&'static str>) {
    let ext = Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => ("image", Some("image/png")),
        "jpg" | "jpeg" => ("image", Some("image/jpeg")),
        "gif" => ("image", Some("image/gif")),
        "webp" => ("image", Some("image/webp")),
        "pdf" => ("pdf", Some("application/pdf")),
        _ => ("text", None),
    }
}

// Whether these bytes can go as what their name says they are.
fn fits(name: &str, bytes: &[u8]) -> Result<&'static str, String> {
    let n = bytes.len() as u64;
    let (kind, _) = kind_of(name);
    let most = match kind {
        "image" => MOST_PICTURE,
        "pdf" => MOST_PDF,
        _ => MOST_READ,
    };
    if n > most {
        return Err(format!(
            "`{name}` is {n} bytes; a {kind} attachment can be {most}."
        ));
    }
    if kind == "text" && std::str::from_utf8(bytes).is_err() {
        return Err(format!(
            "`{name}` is not text, a picture (png, jpg, gif, webp) or a PDF."
        ));
    }
    Ok(kind)
}

// A name the app gave a copy: no folder in it, nothing hidden.
fn valid_copy(file: &str) -> bool {
    !file.is_empty()
        && !file.starts_with('.')
        && Path::new(file).file_name().is_some_and(|f| f == file)
}

// One attachment as the provider reads it.
pub(crate) fn file_block(dir: &Path, file: &str) -> Result<Value, String> {
    if !valid_copy(file) {
        return Err("No such attachment.".into());
    }
    let bytes = fs::read(dir.join(file))
        .map_err(|_| format!("`{file}` is no longer kept with this conversation."))?;
    let shown = file.split_once('-').map_or(file, |(_, rest)| rest);
    Ok(match kind_of(file) {
        ("image", Some(mime)) => json!({
            "type": "image",
            "source": { "type": "base64", "media_type": mime, "data": BASE64.encode(&bytes) },
        }),
        ("pdf", Some(mime)) => json!({
            "type": "document",
            "title": shown,
            "source": { "type": "base64", "media_type": mime, "data": BASE64.encode(&bytes) },
        }),
        _ => json!({
            "type": "document",
            "title": shown,
            "source": {
                "type": "text",
                "media_type": "text/plain",
                "data": String::from_utf8_lossy(&bytes),
            },
        }),
    })
}

#[derive(Serialize)]
pub(crate) struct Attached {
    file: String,
    name: String,
    kind: String,
}

// Files to attach, chosen in the system's own window. Any file anywhere: the person
// picked it, which is the whole of the permission it needs.
#[tauri::command]
pub(crate) async fn pick_files(app: tauri::AppHandle) -> Vec<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_files(move |picked| {
        let _ = tx.send(picked);
    });
    rx.await
        .ok()
        .flatten()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().to_string())
        .collect()
}

// A copy kept beside the conversation, made when the file is attached: a pasted picture
// has no path to go back to, and a file on disk may change or go before the next
// question. Given either a path or the bytes of a paste.
#[tauri::command(async)]
pub(crate) fn attach(
    app: tauri::AppHandle,
    project: String,
    talk: String,
    name: String,
    path: Option<String>,
    data: Option<String>,
) -> Result<Attached, String> {
    if !valid_id(&talk) {
        return Err("No such conversation.".into());
    }
    let bytes = match (path, data) {
        (Some(p), _) => {
            let size = fs::metadata(&p)
                .map_err(|_| format!("`{p}` is not there."))?
                .len();
            if size > MOST_PDF {
                return Err(format!(
                    "`{name}` is {size} bytes, more than anything attached can be."
                ));
            }
            fs::read(&p).map_err(|e| e.to_string())?
        }
        (None, Some(d)) => BASE64.decode(d.as_bytes()).map_err(|e| e.to_string())?,
        (None, None) => return Err("Nothing to attach.".into()),
    };
    let kind = fits(&name, &bytes)?;
    let stem = readable(
        &Path::new(&name)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default(),
    );
    let ext = Path::new(&name)
        .extension()
        .map(|e| format!(".{}", readable(&e.to_string_lossy().to_lowercase())))
        .unwrap_or_default();
    let at = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let file = format!("{at}-{stem}{ext}");
    let dir = made(store_of(&app, &project)?.join(&talk))?;
    fs::write(dir.join(&file), &bytes).map_err(|e| e.to_string())?;
    Ok(Attached {
        file,
        name,
        kind: kind.into(),
    })
}

// Taken off before it was sent: the copy goes, and the folder if it was the last.
#[tauri::command(async)]
pub(crate) fn attach_drop(
    app: tauri::AppHandle,
    project: String,
    talk: String,
    file: String,
) -> Result<(), String> {
    if !valid_id(&talk) || !valid_copy(&file) {
        return Err("No such attachment.".into());
    }
    let store = store_of(&app, &project)?;
    let dir = store.join(&talk);
    match fs::remove_file(dir.join(&file)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
        _ => {}
    }
    let _ = fs::remove_dir(&dir);
    tidy(&store);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attachment_is_sent_as_what_it_is() {
        assert_eq!(fits("a.PNG", b"x"), Ok("image"));
        assert_eq!(fits("doc.pdf", b"%PDF"), Ok("pdf"));
        assert_eq!(fits("notes.md", "한글".as_bytes()), Ok("text"));
        assert!(fits("tool.exe", &[0xff, 0xfe, 0x00]).is_err());
        assert!(fits("big.png", &vec![0; MOST_PICTURE as usize + 1]).is_err());
        assert!(valid_copy("1700000000000-shot.png"));
        assert!(!valid_copy("../settings.json"));
        assert!(!valid_copy("a/b.png"));
        assert!(!valid_copy(".hidden"));
        let dir = std::env::temp_dir().join(format!("refdex-attach-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("1-shot.png"), [1, 2, 3]).unwrap();
        fs::write(dir.join("2-notes.md"), "hi").unwrap();
        let pic = file_block(&dir, "1-shot.png").unwrap();
        assert_eq!(pic["source"]["data"], "AQID");
        assert_eq!(pic["source"]["media_type"], "image/png");
        let text = file_block(&dir, "2-notes.md").unwrap();
        assert_eq!(text["title"], "notes.md");
        assert_eq!(text["source"]["data"], "hi");
        fs::write(dir.join("4-paper.pdf"), b"%PDF").unwrap();
        let pdf = file_block(&dir, "4-paper.pdf").unwrap();
        assert_eq!(pdf["type"], "document");
        assert_eq!(pdf["title"], "paper.pdf");
        assert_eq!(pdf["source"]["media_type"], "application/pdf");
        assert_eq!(pdf["source"]["data"], "JVBERg==");
        assert!(file_block(&dir, "3-gone.png").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
