// The `refdex:` protocol — the one road out of the folder. What may be asked for,
// what comes back, and the rules a framed page is given.

use crate::paths::inside;
use crate::scan::walk;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::http::{HeaderValue, Response, header::CONTENT_TYPE};

fn mime_of(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "md" => "text/markdown; charset=utf-8",
        // No charset: a page declares its own, and the one named here would win
        // over the one the page wrote. The browser reads it the way the web says —
        // the mark at the front, then what the page declares, then its own default.
        "html" | "htm" => "text/html",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    }
}
// What a page from the folder may reach. The frame it is drawn in has no origin of its
// own, which keeps it away from this app and this window — and says nothing at
// all about the network. A frame with no origin can still call out, and an address in a
// picture tag is a call. These rules name the two places anything may come from, and
// nowhere else: the folder may be asked for its own files, the way a page beside them
// expects, and there is no third place to send what is read.
//
// Inline script and style are let through. The graph is written that way, and a hash of
// every block would have to be made for pages this app did not write. They are not what
// is at stake here: the page's own script is going to run whatever this says. What is at
// stake is where it can send what it reads.
fn page_rules() -> String {
    format!(
        "default-src 'none'; \
         script-src {ui} {own} 'unsafe-inline'; \
         style-src {own} 'unsafe-inline'; \
         img-src {own} data: blob:; \
         font-src {own} data:; \
         connect-src {own}; frame-src 'none'; form-action 'none'; base-uri 'none'",
        ui = UI_ORIGIN,
        own = OWN_ORIGIN
    )
}
// A file of the folder, which the page framed from that same folder may also read.
// That frame has no origin of its own, so the one name in `reply` shuts it out, and a
// page beside a file it cannot read is a page missing half of itself.
//
// It is said here and not in `reply`, so it reaches the folder's files and nothing else.
// The list of documents is not one of them, and neither is the road that carries a whole
// path — that one reaches the rest of the machine, and no framed page may ask it.
// What is read this way cannot be sent anywhere: the rules handed to that page name the
// folder and no third place.
fn shared(mut answer: Response<Vec<u8>>) -> Response<Vec<u8>> {
    answer
        .headers_mut()
        .insert("Access-Control-Allow-Origin", HeaderValue::from_static("*"));
    answer
}
fn reply(status: u16, mime: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    let mut built = Response::builder()
        .status(status)
        .header(CONTENT_TYPE, mime);
    // Said here rather than where a page is read, so no road to a page can forget it.
    if mime.starts_with("text/html") {
        built = built.header("Content-Security-Policy", page_rules());
    }
    built
        // The page and this protocol are different origins, so without this the
        // window's own fetch is refused before it ever reaches the folder. Only that
        // one origin is named: a page framed from the folder gets an origin of its own,
        // and a wildcard here would let it read every file this protocol serves.
        .header("Access-Control-Allow-Origin", UI_ORIGIN)
        .header("Cache-Control", "no-store")
        .body(body)
        .unwrap()
}
fn not_here() -> Response<Vec<u8>> {
    reply(404, "text/plain; charset=utf-8", Vec::from("not here"))
}
// A file the screen refuses to hold is a different answer from one that is not there,
// and the pane says so in its own words.
fn too_big() -> Response<Vec<u8>> {
    reply(413, "text/plain; charset=utf-8", Vec::from("too big"))
}
// Letters this screen cannot read. Said out loud rather than handed over to be drawn
// as a row of question marks: a document half shown is worse than one that says why.
fn not_letters() -> Response<Vec<u8>> {
    reply(
        415,
        "text/plain; charset=utf-8",
        Vec::from("not letters this app can read"),
    )
}
// Letters are shown as one long run, and a window asked to lay out a hundred megabytes
// of them stops answering.
const MOST_TEXT: u64 = 1024 * 1024;
// A whole path, which a `file:` link may write for anywhere on the machine. Letters are
// all that come back and the only shape they come in: nothing is framed from here and no
// bytes go over raw, so what is reached cannot run. The single origin named in `reply`
// keeps this road shut to a framed page, which has an origin of its own.
fn letters_at(path: &str) -> Response<Vec<u8>> {
    let full = Path::new(path);
    if !full.is_absolute() || !full.is_file() {
        return not_here();
    }
    match fs::metadata(full) {
        Ok(m) if m.len() > MOST_TEXT => return too_big(),
        Ok(_) => {}
        Err(_) => return not_here(),
    }
    match fs::read(full) {
        Ok(bytes) => match plain_text(bytes) {
            Some(text) => reply(200, "text/plain; charset=utf-8", text),
            None => not_letters(),
        },
        Err(_) => not_here(),
    }
}
pub(crate) fn serve(root: Option<PathBuf>, raw: &str) -> Response<Vec<u8>> {
    let root = match root {
        Some(r) => r,
        None => return not_here(),
    };
    let path = percent_decode(raw);
    if path == "_index" {
        // A folder that is gone and a folder with nothing to read both walk to an empty
        // list, and the screen cannot tell them apart from the list alone. The first is
        // the end of the session and the second is a folder waiting for its first
        // document, so they must not answer the same.
        if !root.is_dir() {
            return not_here();
        }
        let body = serde_json::to_vec(&walk(&root)).unwrap_or_default();
        return reply(200, "application/json; charset=utf-8", body);
    }
    // Everything below is a place in the folder. A whole path is not one, and takes the
    // road that only carries letters.
    if let Some(whole) = path.strip_prefix("_letters/") {
        return letters_at(whole);
    }
    shared(from_folder(&root, &path))
}
fn from_folder(root: &Path, path: &str) -> Response<Vec<u8>> {
    let path = path.to_string();
    let full = match inside(root, &path) {
        Some(f) => f,
        None => return not_here(),
    };
    // What the screen draws by itself: documents, pictures, and pages.
    //
    // A page is handed over whole, and a page can hold script. It is never put on this
    // page: the screen only ever loads one into a frame with no origin of its own, so
    // the app bridge — which can open a shell in this very folder — is out of its
    // reach. That is the same treatment the graph has always had.
    let graph = Path::new(&path)
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("graph.html"));
    let page = {
        let low = path.to_lowercase();
        low.ends_with(".html") || low.ends_with(".htm")
    };
    let drawn = page || servable(&path);
    // Whatever is read lands in memory whole and is handed to the screen whole. A file
    // past this size is not a document anyone reads here, and reading it would take the
    // window down with it. Anything else in the folder is let through only as text,
    // where a smaller cap holds.
    const MOST: u64 = 64 * 1024 * 1024;
    let most = if drawn { MOST } else { MOST_TEXT };
    match fs::metadata(&full) {
        Ok(m) if m.len() > most => return too_big(),
        Ok(_) => {}
        Err(_) => return not_here(),
    }
    let bytes = match fs::read(&full) {
        Ok(b) => b,
        Err(_) => return not_here(),
    };
    if graph {
        return reply(200, mime_of(&path), offline_graph(bytes));
    }
    // A document is letters like any other, and the same test decides it. Handing over
    // bytes that are not UTF-8 under a label that says they are is what drew a document
    // as a row of question marks, and search then found nothing in it.
    if path.to_lowercase().ends_with(".md") {
        return match plain_text(bytes) {
            Some(text) => reply(200, mime_of(&path), text),
            None => not_letters(),
        };
    }
    if drawn {
        return reply(200, mime_of(&path), bytes);
    }
    // A file of another kind may still be reading matter, and what decides that is
    // what is in it rather than what it is called — a `.log` and a `.json` and a file
    // with no extension are all the same question. It goes over as plain text and the
    // screen shows it as letters, so nothing in it is run however it is spelled.
    //
    // Nothing lists these anywhere, so the only way to ask for one is a link
    // written in a document of the folder: what the folder's own documents point at is
    // the whole of what can be reached.
    match plain_text(bytes) {
        Some(text) => reply(200, "text/plain; charset=utf-8", text),
        None => not_letters(),
    }
}
// Windows still writes text two bytes to a letter — PowerShell's `>` does — and such a
// file is half zero bytes, so the plain test below would turn it away. A mark at the
// front says which way round each pair goes, and with that it reads without a table.
fn from_utf16(bytes: &[u8]) -> Option<String> {
    let (rest, big) = match bytes {
        [0xff, 0xfe, rest @ ..] => (rest, false),
        [0xfe, 0xff, rest @ ..] => (rest, true),
        _ => return None,
    };
    if rest.len() % 2 != 0 {
        return None;
    }
    let pairs: Vec<u16> = rest
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| {
            if big {
                u16::from_be_bytes([p[0], p[1]])
            } else {
                u16::from_le_bytes([p[0], p[1]])
            }
        })
        .collect();
    String::from_utf16(&pairs).ok()
}
// Text, as far as this can tell: either two bytes to a letter with the mark that says
// so, or no zero byte at all and the whole of it valid UTF-8. A zero byte is what
// separates a file of letters from one of anything else.
//
// An older Windows encoding — CP949 and the like — is not decoded here: its bytes are
// not valid UTF-8, so a file in one is turned away like any other that is not text.
fn plain_text(bytes: Vec<u8>) -> Option<Vec<u8>> {
    if let Some(wide) = from_utf16(&bytes) {
        return Some(wide.into_bytes());
    }
    if bytes.contains(&0) {
        return None;
    }
    String::from_utf8(bytes).ok().map(|t| t.into_bytes())
}
// What the screen can draw: a document, or a picture of a type named above.
fn servable(path: &str) -> bool {
    let mime = mime_of(path);
    mime.starts_with("text/markdown") || mime.starts_with("image/")
}
// The generated graph page asks a CDN for its drawing library, and this app does not go
// to the network. The copy kept beside the page is handed over instead, so the graph
// draws offline. Only what is sent changes; the file on disk is left as it is.
// The version is named in full on purpose. A page built against another version keeps
// its own tag rather than being handed a library it was not written for.
// Two spellings, because the page may ask the CDN for the library or ask for a copy laid
// beside itself. Only the first is handed over by this app, so the second is rewritten
// too: the folder's own files are not served, and a page left pointing at one would draw
// nothing here.
const GRAPH_LIB_TAGS: &[&str] = &[
    "<script src=\"https://unpkg.com/vis-network@9.1.6/standalone/umd/vis-network.min.js\"",
    "<script src=\"vis-network.min.js\"",
];
pub(crate) const UI_ORIGIN: &str = "http://tauri.localhost";
// Where the folder is served from. The screen builds the same spelling for itself.
const OWN_ORIGIN: &str = "http://refdex.localhost";
fn offline_graph(bytes: Vec<u8>) -> Vec<u8> {
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        // Not text this can rewrite. Hand it over exactly as it came.
        Err(e) => return e.into_bytes(),
    };
    offline_lib(text).into_bytes()
}
fn offline_lib(text: String) -> String {
    let open = match GRAPH_LIB_TAGS.iter().find_map(|tag| text.find(tag)) {
        Some(i) => i,
        None => return text,
    };
    let close = match text[open..].find("</script>") {
        Some(i) => open + i + "</script>".len(),
        None => return text,
    };
    // The whole tag goes, and its integrity and crossorigin attributes with it. That
    // hash belongs to the copy on the CDN, and asking for CORS on a file this app hands
    // over itself gets the request refused, so the library would never arrive.
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..open]);
    out.push_str("<script src=\"");
    out.push_str(UI_ORIGIN);
    out.push_str("/vis-network.min.js\"></script>");
    out.push_str(&text[close..]);
    out
}
fn percent_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_given_the_rules_and_letters_are_not() {
        let page = reply(200, "text/html", Vec::new());
        let rules = page
            .headers()
            .get("Content-Security-Policy")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        // It may ask the folder for a file beside it, and no one else. Were this
        // `'self'` the frame would be left with nothing: a frame with no origin of its
        // own is its own stranger, so `'self'` names nothing at all there.
        assert!(
            rules.contains(&format!("connect-src {OWN_ORIGIN}")),
            "{rules}"
        );
        assert!(!rules.contains("connect-src 'self'"), "{rules}");
        assert!(rules.contains(UI_ORIGIN), "{rules}");
        assert!(rules.contains(OWN_ORIGIN), "{rules}");
        // Letters are drawn by this app, not by a frame, and carry no rules of their own.
        assert!(
            reply(200, "text/plain; charset=utf-8", Vec::new())
                .headers()
                .get("Content-Security-Policy")
                .is_none()
        );
    }

    #[test]
    fn the_folder_is_opened_to_a_framed_page_and_the_machine_is_not() {
        let file = shared(reply(200, "text/plain; charset=utf-8", Vec::new()));
        assert_eq!(
            file.headers().get("Access-Control-Allow-Origin").unwrap(),
            "*"
        );
        // The road that carries a whole path reaches past the folder, so it keeps the
        // one name: a page with no origin of its own cannot ask it for anything.
        assert_eq!(
            letters_at("docs/USING.md")
                .headers()
                .get("Access-Control-Allow-Origin")
                .unwrap(),
            UI_ORIGIN
        );
    }

    #[test]
    fn letters_come_only_from_a_whole_path() {
        // Read against whatever folder the app happens to be standing in, a short path
        // is a different file on every machine. This road takes whole paths only.
        assert_eq!(letters_at("docs/USING.md").status(), 404);
        assert_eq!(letters_at("").status(), 404);
        assert_eq!(letters_at("..").status(), 404);
    }

    #[test]
    fn only_documents_and_pictures_are_drawn() {
        assert!(servable("docs/USING.md"));
        assert!(servable("DOCS/Using.MD"));
        assert!(servable("art/cover.png"));
        assert!(servable("art/cover.AVIF"));
        assert!(!servable("secrets/.env"));
        assert!(!servable("ui/index.html"));
        assert!(!servable("notes.md.txt"));
        assert!(!servable("no-extension"));
    }

    #[test]
    fn a_file_of_letters_goes_over_and_one_of_anything_else_does_not() {
        assert_eq!(
            plain_text(
                b"{ \"a\": 1 }
"
                .to_vec()
            ),
            Some(
                b"{ \"a\": 1 }
"
                .to_vec()
            )
        );
        // A name decides nothing; what is in it does.
        assert!(plain_text("한글도 글자다".as_bytes().to_vec()).is_some());
        // A zero byte is what a file of letters never holds.
        assert_eq!(plain_text(vec![0x4d, 0x5a, 0x00, 0x01]), None);
        // Bytes that are not valid UTF-8 are not letters this screen can show.
        assert_eq!(plain_text(vec![0x41, 0xc3, 0x28]), None);
    }

    #[test]
    fn two_bytes_to_a_letter_is_read_when_the_mark_says_so() {
        // The mark, then `hi` the way Windows writes it.
        let le = vec![0xff, 0xfe, 0x68, 0x00, 0x69, 0x00];
        assert_eq!(plain_text(le), Some("hi".as_bytes().to_vec()));
        let be = vec![0xfe, 0xff, 0x00, 0x68, 0x00, 0x69];
        assert_eq!(plain_text(be), Some("hi".as_bytes().to_vec()));
        // Without the mark those same zero bytes are not letters.
        assert_eq!(plain_text(vec![0x68, 0x00, 0x69, 0x00]), None);
    }

    #[test]
    fn percent_pairs_are_read_as_bytes() {
        assert_eq!(percent_decode("docs/a%20b.md"), "docs/a b.md");
        assert_eq!(percent_decode("%ED%95%9C"), "한");
        // A stray percent is a percent, and a half-written pair at the end stays as it is.
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("a%zz"), "a%zz");
        assert_eq!(percent_decode("a%2"), "a%2");
        // A `%` in front of a multi-byte letter is a percent, not a cut through the letter.
        assert_eq!(percent_decode("%한"), "%한");
    }

    #[test]
    fn the_graph_library_is_served_from_this_app() {
        let page = b"<script src=\"https://unpkg.com/vis-network@9.1.6/standalone/umd/vis-network.min.js\" integrity=\"sha384-x\"></script>".to_vec();
        let out = String::from_utf8(offline_graph(page)).unwrap();
        assert!(out.contains(UI_ORIGIN));
        assert!(!out.contains("unpkg.com"));
        // The integrity hash belongs to the copy on the CDN and goes with the tag.
        assert!(!out.contains("integrity"));
        // A page that names no such tag keeps its own tags.
        let plain = b"<p>no library here</p>".to_vec();
        assert_eq!(offline_graph(plain.clone()), plain);
    }

    #[test]
    fn mime_is_given_for_what_is_served_and_bytes_otherwise() {
        assert_eq!(mime_of("a.md"), "text/markdown; charset=utf-8");
        assert_eq!(mime_of("a.png"), "image/png");
        assert_eq!(mime_of("a.zip"), "application/octet-stream");
    }
}
