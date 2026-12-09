// Two texts paired into rows a screen can draw. Nothing here runs a program.

use crate::git::{at_commit, git_out};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct Hunk {
    head: String,
    rows: Vec<Row>,
}
// A line split into the part it shares with the line that replaced it, the part that is
// its own, and the shared tail. The page draws the middle differently, so the eye lands on
// the words that changed without having to read both lines through.
#[derive(Serialize)]
struct Row {
    add: bool,
    pre: String,
    mid: String,
    post: String,
}
impl Row {
    fn whole(add: bool, text: &str) -> Row {
        Row {
            add,
            pre: String::new(),
            mid: text.to_string(),
            post: String::new(),
        }
    }

    fn split(add: bool, text: &str, pre: usize, post: usize) -> Row {
        let v: Vec<char> = text.chars().collect();
        let cut = v.len() - post;
        Row {
            add,
            pre: v[..pre].iter().collect(),
            mid: v[pre..cut].iter().collect(),
            post: v[cut..].iter().collect(),
        }
    }
}
// How much two lines share at each end. Backed off to whitespace, so a word is never cut
// in half and what is marked is whole words.
fn common_edges(a: &[char], b: &[char]) -> (usize, usize) {
    let lim = a.len().min(b.len());
    let mut pre = 0;
    while pre < lim && a[pre] == b[pre] {
        pre += 1;
    }
    let mut post = 0;
    while post < lim - pre && a[a.len() - 1 - post] == b[b.len() - 1 - post] {
        post += 1;
    }
    while pre > 0 && !a[pre - 1].is_whitespace() {
        pre -= 1;
    }
    while post > 0 && a.len() > post && !a[a.len() - post - 1].is_whitespace() {
        post -= 1;
    }
    if pre + post > lim {
        post = lim - pre;
    }
    (pre, post)
}
// One stretch of the diff: the lines taken out, then the lines put in. Git lists them in
// that order, so the first out pairs with the first in, and so on down.
fn pair_rows(out: &[String], into: &[String], rows: &mut Vec<Row>) {
    let pairs: Vec<(usize, usize)> = (0..out.len().min(into.len()))
        .map(|i| {
            let a: Vec<char> = out[i].chars().collect();
            let b: Vec<char> = into[i].chars().collect();
            common_edges(&a, &b)
        })
        .collect();
    for (i, text) in out.iter().enumerate() {
        match pairs.get(i) {
            Some(&(pre, post)) => rows.push(Row::split(false, text, pre, post)),
            None => rows.push(Row::whole(false, text)),
        }
    }
    for (i, text) in into.iter().enumerate() {
        match pairs.get(i) {
            Some(&(pre, post)) => rows.push(Row::split(true, text, pre, post)),
            None => rows.push(Row::whole(true, text)),
        }
    }
}
// The lines one commit took out of this document and the lines it put in, gathered under
// the heading each change sits beneath. A line number says nothing to someone reading a
// rendered document — there are no numbers on screen to match it to — but a heading is
// written in the document itself, so it names the place and the page can go there.
#[tauri::command(async)]
pub(crate) fn doc_diff(
    app: tauri::AppHandle,
    path: String,
    sha: String,
    was: Option<String>,
) -> Option<Vec<Hunk>> {
    use std::ffi::OsStr;
    // The name the document had at that commit, when the pane knows a different one.
    let (dir, name) = at_commit(&app, &path, &sha, was.as_deref())?;
    let diff = git_out(
        &dir,
        &[
            OsStr::new("show"),
            // The message is already on screen; only the change is wanted here.
            OsStr::new("--format="),
            OsStr::new("--no-color"),
            // No surrounding lines. A paragraph is a line here, so a line of context is a
            // whole paragraph that did not change.
            OsStr::new("-U0"),
            OsStr::new(sha.as_str()),
            OsStr::new("--"),
            OsStr::new(&name),
        ],
    )?;
    // The document as this commit left it, read only to find the heading above each hunk.
    let spec = format!("{sha}:{name}");
    let after = git_out(&dir, &[OsStr::new("show"), OsStr::new(&spec)]).unwrap_or_default();
    let lines: Vec<&str> = after.lines().collect();
    let mut hunks: Vec<Hunk> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    let mut into: Vec<String> = Vec::new();
    for l in diff.lines() {
        if l.starts_with("@@") {
            if let Some(h) = hunks.last_mut() {
                pair_rows(&out, &into, &mut h.rows);
            }
            out.clear();
            into.clear();
            let at = l
                .split(" +")
                .nth(1)
                .and_then(|r| r.split([',', ' ']).next())
                .and_then(|n| n.parse::<usize>().ok())
                .unwrap_or(0);
            let head = heading_above(&lines, at);
            // Two changes under one heading are one place to go, so they are one entry.
            if hunks.last().is_none_or(|h| h.head != head) {
                hunks.push(Hunk {
                    head,
                    rows: Vec::new(),
                });
            }
        } else if !hunks.is_empty() {
            // Before the first hunk sit git's own --- and +++ lines, which these two
            // arms would otherwise read as a removal and an addition.
            if let Some(rest) = l.strip_prefix('+') {
                into.push(rest.to_string());
            } else if let Some(rest) = l.strip_prefix('-') {
                out.push(rest.to_string());
            }
        }
    }
    if let Some(h) = hunks.last_mut() {
        pair_rows(&out, &into, &mut h.rows);
    }
    hunks.retain(|h| !h.rows.is_empty());
    Some(hunks)
}
// The nearest heading at or above a line. Empty when the change sits before the first one.
fn heading_above(lines: &[&str], line: usize) -> String {
    let mut i = line.min(lines.len());
    while i > 0 {
        let t = lines[i - 1].trim_start();
        if t.starts_with('#') {
            return t.trim_start_matches('#').trim().to_string();
        }
        i -= 1;
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heading_a_line_sits_under_is_the_one_above_it() {
        let lines = vec!["# Top", "a", "## Second", "b", "c"];
        assert_eq!(heading_above(&lines, 2), "Top");
        assert_eq!(heading_above(&lines, 5), "Second");
        assert_eq!(heading_above(&["no heading", "at all"], 2), "");
    }

    #[test]
    fn the_changed_part_of_a_line_stops_at_a_word_edge() {
        let a: Vec<char> = "the quick brown fox".chars().collect();
        let b: Vec<char> = "the slow brown fox".chars().collect();
        let (pre, post) = common_edges(&a, &b);
        assert_eq!(&a[..pre].iter().collect::<String>(), "the ");
        assert_eq!(&a[a.len() - post..].iter().collect::<String>(), "brown fox");
    }

    #[test]
    fn two_sides_of_a_change_are_paired_in_order() {
        let out = vec!["one".to_string(), "two".to_string()];
        let into = vec!["ONE".to_string()];
        let mut rows = Vec::new();
        pair_rows(&out, &into, &mut rows);
        // Every line on both sides stands, paired where there is a partner.
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().filter(|r| r.add).count() == 1);
    }
}
