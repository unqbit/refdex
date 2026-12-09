// What the person chose, kept in one file they can open and read. Not the AI key:
// that is in `keys`.

use crate::keys::{key_drop, key_get, valid_link};
use crate::talks::write_whole;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::Manager;

// What the app remembers between runs. The folder is wanted before the window is drawn,
// which is why this is a file the back end reads at startup and not something the screen
// keeps: the screen does not exist yet.
//
// Panel widths stay where they were, in the window's own storage. The split is between
// how the window looks and what the app remembers.
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub(crate) struct Settings {
    // The folder to open at start. Only ever written while `remember` is on.
    pub(crate) folder: String,
    pub(crate) remember: bool,
    // The screen reads these three itself; nothing here acts on them.
    pub(crate) theme: String,
    pub(crate) font: String,
    pub(crate) size: u16,
    // The program the terminal starts. Empty means the one this system would pick.
    pub(crate) shell: String,
    // The terminal's text size and font, apart from the documents'. Zero and empty mean
    // the screen's own.
    pub(crate) term_size: u16,
    pub(crate) term_font: String,
    // The ways to reach an AI, and the one the AI tab uses now.
    pub(crate) links: Vec<Link>,
    pub(crate) link: String,
    pub(crate) model: String,
    // The longest a command the AI runs may take. It picks less for each command.
    pub(crate) command_minutes: u32,
    // How hard the AI works at an answer: low, medium, high or max.
    pub(crate) effort: String,
    // Whether the AI may read what the terminal tab printed.
    pub(crate) read_terminal: bool,
    // Whether each command the AI wants to run waits for the person's yes.
    pub(crate) ask_first: bool,
}

pub(crate) const EFFORTS: &[&str] = &["low", "medium", "high", "max"];

// One way to reach an AI: what to call it, the form it speaks, where it is, and the
// models to offer from it. Its key is kept apart, under its id, and goes only here.
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub(crate) struct Link {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) format: String,
    pub(crate) base: String,
    pub(crate) models: Vec<String>,
}
impl Default for Link {
    fn default() -> Self {
        Link {
            id: "ai".into(),
            name: "Claude".into(),
            format: "anthropic".into(),
            base: "https://api.anthropic.com".into(),
            models: vec!["claude-opus-5-5".into()],
        }
    }
}

// Where a key may be sent: over https anywhere, or in plain http only to this machine,
// where nothing on the way can read it.
// Whether an address is this machine, where plain http stays inside it.
pub(crate) fn on_this_machine(base: &str) -> bool {
    reqwest::Url::parse(base.trim())
        .is_ok_and(|u| matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
}

pub(crate) fn address_ok(base: &str) -> Result<(), String> {
    let url =
        reqwest::Url::parse(base.trim()).map_err(|_| format!("`{base}` is not an address."))?;
    let here = on_this_machine(base);
    match url.scheme() {
        "https" => Ok(()),
        "http" if here => Ok(()),
        _ => Err(format!(
            "`{base}` would carry the key unencrypted. Use https, or http only to this machine."
        )),
    }
}

// What a connection must have before it is kept. Two forms are spoken: Anthropic's own,
// and OpenAI's Chat Completions that most other providers take.
fn link_ok(l: &Link) -> Result<(), String> {
    if !valid_link(&l.id) {
        return Err(format!("`{}` cannot name a connection.", l.id));
    }
    if l.name.trim().is_empty() {
        return Err("A connection needs a name.".into());
    }
    if l.format != "anthropic" && l.format != "openai" {
        return Err(format!("`{}` is not a form this app speaks yet.", l.format));
    }
    address_ok(&l.base).map_err(|e| format!("{}: {e}", l.name))?;
    if l.models.iter().all(|m| m.trim().is_empty()) {
        return Err(format!("{}: name at least one model.", l.name));
    }
    Ok(())
}
impl Default for Settings {
    fn default() -> Self {
        let first = Link::default();
        Settings {
            folder: String::new(),
            remember: true,
            theme: "system".into(),
            font: String::new(),
            size: 0,
            shell: String::new(),
            term_size: 0,
            term_font: String::new(),
            link: first.id.clone(),
            model: first.models[0].clone(),
            links: vec![first],
            command_minutes: 2,
            effort: "medium".into(),
            read_terminal: true,
            ask_first: true,
        }
    }
}
fn settings_file(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("settings.json"))
}
// A file that is missing, unreadable or malformed is not an error worth stopping for:
// the app simply starts the way it did before there was a file.
//
// One thing is not taken from the defaults: the connections. A file that is there but
// cannot be read may have pointed the first connection's key at another address, and the
// default would send that key to the provider instead. With no connection, nothing goes.
pub(crate) fn settings_of(app: &tauri::AppHandle) -> Settings {
    match settings_file(app).and_then(|p| fs::read_to_string(p).ok()) {
        None => Settings::default(),
        Some(text) => serde_json::from_str(&text).unwrap_or_else(|_| Settings {
            links: Vec::new(),
            ..Settings::default()
        }),
    }
}
// A key is trusted only beside the file that says where it goes. With that file gone,
// a key still kept was given for an address nobody remembers, and the default
// connection would send it to the default provider.
fn settings_kept(app: &tauri::AppHandle) -> bool {
    settings_file(app).is_some_and(|p| p.exists())
}
pub(crate) fn kept_key(app: &tauri::AppHandle, link: &str) -> Result<String, String> {
    if !settings_kept(app) {
        return Err(
            "Settings were not found, so where this key belongs is not known. Enter it again in Settings."
                .into(),
        );
    }
    key_get(link)
}
// Whether a key is there, never the key. The screen has no business holding it: it draws
// documents from the folder, and anything it holds can be read by what it draws.
#[tauri::command(async)]
pub(crate) fn key_held(app: tauri::AppHandle, link: String) -> bool {
    kept_key(&app, &link).is_ok()
}
#[tauri::command(async)]
pub(crate) fn settings_read(app: tauri::AppHandle) -> Settings {
    settings_of(&app)
}
#[tauri::command(async)]
pub(crate) fn settings_write(app: tauri::AppHandle, next: Settings) -> Result<(), String> {
    if !(1..=1440).contains(&next.command_minutes) {
        return Err("A command's longest run is from 1 to 1440 minutes.".into());
    }
    if !EFFORTS.contains(&next.effort.as_str()) {
        return Err(format!("`{}` is not a level of effort.", next.effort));
    }
    for (i, l) in next.links.iter().enumerate() {
        link_ok(l)?;
        if next.links[..i].iter().any(|o| o.id == l.id) {
            return Err(format!("Two connections are named `{}`.", l.id));
        }
    }
    let path = settings_file(&app).ok_or("no place to keep settings")?;
    // A key goes only where it was given for: a connection that is gone or now points
    // elsewhere loses its key before the new address is written down. With no file yet,
    // no key's address is known, so every key named here goes; one typed in this save is
    // kept right after.
    if !settings_kept(&app) {
        for l in &next.links {
            key_drop(&l.id);
        }
    }
    for old in settings_of(&app).links {
        match next.links.iter().find(|l| l.id == old.id) {
            Some(l) if l.base.trim() == old.base.trim() => {}
            _ => key_drop(&old.id),
        }
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&next).map_err(|e| e.to_string())?;
    write_whole(&path, text.as_bytes())
}
#[tauri::command]
pub(crate) fn settings_where(app: tauri::AppHandle) -> String {
    settings_file(&app)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

// A font family installed on this machine, whether its letters all take one width, and
// whether its letters are pictures.
#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct Font {
    name: String,
    mono: bool,
    symbol: bool,
}

// The families the font boxes offer, read from the font files themselves: the screen can
// only ask for that list behind a browser's permission prompt.
#[tauri::command]
pub(crate) async fn fonts() -> Vec<Font> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        families(db.faces().filter_map(|f| {
            let symbol = db.with_face_data(f.id, symbol).unwrap_or(false);
            f.families
                .first()
                .map(|(n, _)| (n.clone(), f.monospaced, symbol))
        }))
    })
    .await
    .unwrap_or_default()
}

// One row per family, in name order. A family is fixed-width, or a symbol font, when any
// of its faces is. Names starting with a dot are the system's own hidden faces and are not
// offered.
fn families(faces: impl Iterator<Item = (String, bool, bool)>) -> Vec<Font> {
    let mut out: Vec<Font> = Vec::new();
    for (name, mono, symbol) in faces {
        let name = name.trim().to_string();
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        match out.iter_mut().find(|f| f.name == name) {
            Some(f) => {
                f.mono |= mono;
                f.symbol |= symbol;
            }
            None => out.push(Font { name, mono, symbol }),
        }
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

// Whether a font maps its letters as symbols: its character map has Windows' symbol
// encoding, platform 3 and encoding 0. Read from the font file's own tables, `index`
// naming the face inside a collection.
fn symbol(data: &[u8], index: u32) -> bool {
    let u16_at = |at: usize| {
        data.get(at..at + 2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
    };
    let u32_at = |at: usize| {
        data.get(at..at + 4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let face = if data.starts_with(b"ttcf") {
        match u32_at(12 + 4 * index as usize) {
            Some(at) => at,
            None => return false,
        }
    } else {
        0
    };
    let tables = u16_at(face + 4).unwrap_or(0) as usize;
    let Some(cmap) = (0..tables)
        .map(|i| face + 12 + 16 * i)
        .find(|&rec| data.get(rec..rec + 4) == Some(b"cmap"))
        .and_then(|rec| u32_at(rec + 8))
    else {
        return false;
    };
    let maps = u16_at(cmap + 2).unwrap_or(0) as usize;
    (0..maps).any(|i| u16_at(cmap + 4 + 8 * i) == Some(3) && u16_at(cmap + 6 + 8 * i) == Some(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_are_listed_once_per_family_in_name_order() {
        let got = families(
            [
                ("Consolas", true, false),
                ("arial", false, false),
                (".SF NS", false, false),
                ("Consolas", false, false),
                ("  ", false, false),
                ("Cascadia Mono", true, false),
                ("Wingdings", false, true),
            ]
            .into_iter()
            .map(|(n, m, s)| (n.to_string(), m, s)),
        );
        let names: Vec<(&str, bool, bool)> = got
            .iter()
            .map(|f| (f.name.as_str(), f.mono, f.symbol))
            .collect();
        assert_eq!(
            names,
            [
                ("arial", false, false),
                ("Cascadia Mono", true, false),
                ("Consolas", true, false),
                ("Wingdings", false, true)
            ]
        );
    }

    // A font file cut down to its table list and a character map with the encodings given.
    fn font_with(encodings: &[(u16, u16)]) -> Vec<u8> {
        let mut f = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        f.extend_from_slice(b"cmap");
        f.extend_from_slice(&[0; 4]);
        f.extend_from_slice(&28u32.to_be_bytes());
        f.extend_from_slice(&[0; 4]);
        f.extend_from_slice(&[0, 0]);
        f.extend_from_slice(&(encodings.len() as u16).to_be_bytes());
        for (platform, encoding) in encodings {
            f.extend_from_slice(&platform.to_be_bytes());
            f.extend_from_slice(&encoding.to_be_bytes());
            f.extend_from_slice(&[0; 4]);
        }
        f
    }

    #[test]
    fn a_symbol_font_is_told_by_its_character_map() {
        assert!(symbol(&font_with(&[(3, 0)]), 0));
        assert!(!symbol(&font_with(&[(0, 3), (3, 1)]), 0));
        assert!(!symbol(&[], 0), "not a font");
        assert!(!symbol(&font_with(&[(3, 0)])[..20], 0), "cut short");
        // The same face as the second in a collection.
        let one = font_with(&[(3, 0)]);
        let mut ttc = b"ttcf".to_vec();
        ttc.extend_from_slice(&[0, 1, 0, 0, 0, 0, 0, 2]);
        ttc.extend_from_slice(&20u32.to_be_bytes());
        ttc.extend_from_slice(&20u32.to_be_bytes());
        let mut moved = one.clone();
        let at = 12 + 8;
        moved[at..at + 4].copy_from_slice(&(28u32 + 20).to_be_bytes());
        ttc.extend_from_slice(&moved);
        assert!(symbol(&ttc, 1));
        assert!(!symbol(&ttc, 2), "no such face");
    }

    #[test]
    fn a_key_goes_out_encrypted_or_stays_on_this_machine() {
        assert!(address_ok("https://api.anthropic.com").is_ok());
        assert!(address_ok("https://gateway.example/anthropic/").is_ok());
        assert!(address_ok("http://127.0.0.1:8790").is_ok());
        assert!(address_ok("http://localhost:11434").is_ok());
        assert!(address_ok("http://[::1]:8080").is_ok());
        assert!(address_ok("http://api.anthropic.com").is_err());
        assert!(address_ok("http://127.0.0.1.example.com").is_err());
        assert!(address_ok("ftp://localhost").is_err());
        assert!(address_ok("api.anthropic.com").is_err());
    }

    #[test]
    fn a_connection_is_kept_only_whole() {
        assert!(link_ok(&Link::default()).is_ok());
        let bad = |f: fn(&mut Link)| {
            let mut l = Link::default();
            f(&mut l);
            link_ok(&l).is_err()
        };
        assert!(bad(|l| l.id = "../x".into()));
        assert!(bad(|l| l.name = " ".into()));
        assert!(bad(|l| l.format = "gemini".into()));
        assert!(bad(|l| l.base = "http://example.com".into()));
        assert!(bad(|l| l.models = vec![" ".into()]));
    }
}
