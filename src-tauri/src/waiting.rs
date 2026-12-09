// Messages the person sends while an answer is at work. Each waits here until the answer
// reaches a point where it can be read, and can be taken back until then.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::Manager;

// A message the person sent while an answer was still at work. It waits here until the
// answer reaches a point where it can be read, and can be taken back until then.
#[derive(Deserialize)]
pub(crate) struct Queued {
    k: u64,
    pub(crate) content: String,
    #[serde(default)]
    pub(crate) files: Vec<String>,
}

// The messages waiting for the answer in flight: which answer, what waits, and whether it
// still takes more. Once it has ended, a message sent is a question of its own.
#[derive(Default)]
pub(crate) struct Waiting(Mutex<(String, Vec<Queued>, bool)>);

#[derive(Clone, Serialize)]
struct AiTook {
    id: String,
    ks: Vec<u64>,
}

// The line's rules, kept apart from the app so they can be checked on their own.
impl Waiting {
    // Puts a message on the line for the answer named. False when that answer no longer
    // takes any, so the screen can send it as a question instead.
    fn wait(&self, id: &str, item: Queued) -> bool {
        let Ok(mut line) = self.0.lock() else {
            return false;
        };
        if line.0 != id || !line.2 {
            return false;
        }
        line.1.push(item);
        true
    }

    // Takes a message back if it has not been read yet.
    fn unwait(&self, id: &str, k: u64) -> bool {
        let Ok(mut line) = self.0.lock() else {
            return false;
        };
        if line.0 != id {
            return false;
        }
        let before = line.1.len();
        line.1.retain(|q| q.k != k);
        line.1.len() < before
    }

    // What waits for this answer, taken off the line to be read now. Asked as the answer
    // is about to end, an empty line is closed in the same breath, so nothing slips in
    // after the last look and goes unread.
    fn take(&self, id: &str, ending: bool) -> Vec<Queued> {
        let Ok(mut line) = self.0.lock() else {
            return Vec::new();
        };
        if line.0 != id {
            return Vec::new();
        }
        let taken = std::mem::take(&mut line.1);
        if taken.is_empty() && ending {
            line.2 = false;
        }
        taken
    }

    fn close(&self, id: &str) {
        if let Ok(mut line) = self.0.lock()
            && line.0 == id
        {
            line.2 = false;
        }
    }

    // A new answer starts with an empty line that takes messages.
    fn open(&self, id: &str) {
        if let Ok(mut line) = self.0.lock() {
            *line = (id.to_string(), Vec::new(), true);
        }
    }
}

#[tauri::command]
pub(crate) fn ai_wait(app: tauri::AppHandle, id: String, item: Queued) -> bool {
    app.try_state::<Waiting>()
        .is_some_and(|w| w.wait(&id, item))
}

#[tauri::command]
pub(crate) fn ai_unwait(app: tauri::AppHandle, id: String, k: u64) -> bool {
    app.try_state::<Waiting>().is_some_and(|w| w.unwait(&id, k))
}

pub(crate) fn take_waiting(app: &tauri::AppHandle, id: &str, ending: bool) -> Vec<Queued> {
    app.try_state::<Waiting>()
        .map(|w| w.take(id, ending))
        .unwrap_or_default()
}

pub(crate) fn close_waiting(app: &tauri::AppHandle, id: &str) {
    if let Some(w) = app.try_state::<Waiting>() {
        w.close(id);
    }
}

pub(crate) fn open_waiting(app: &tauri::AppHandle, id: &str) {
    if let Some(w) = app.try_state::<Waiting>() {
        w.open(id);
    }
}

// What waited is told to the screen as it is read, so the screen can put the message
// where the answer took it in.
pub(crate) fn told(sink: &tauri::AppHandle, id: &str, items: &[Queued]) {
    let _ = tauri::Emitter::emit(
        sink,
        "ai-took",
        AiTook {
            id: id.to_string(),
            ks: items.iter().map(|q| q.k).collect(),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(k: u64) -> Queued {
        Queued {
            k,
            content: format!("message {k}"),
            files: Vec::new(),
        }
    }

    #[test]
    fn a_message_waits_only_for_the_answer_at_work() {
        let w = Waiting::default();
        assert!(!w.wait("a", said(1)), "nothing is at work yet");
        w.open("a");
        assert!(w.wait("a", said(1)));
        assert!(!w.wait("b", said(2)), "another answer's line");
        w.close("a");
        assert!(!w.wait("a", said(3)), "the line is closed");
        let got: Vec<u64> = w.take("a", false).iter().map(|q| q.k).collect();
        assert_eq!(got, [1]);
    }

    #[test]
    fn a_message_can_be_taken_back_until_it_is_read() {
        let w = Waiting::default();
        w.open("a");
        w.wait("a", said(1));
        w.wait("a", said(2));
        assert!(w.unwait("a", 1));
        assert!(!w.unwait("a", 1), "already gone");
        assert!(!w.unwait("b", 2), "another answer's line");
        assert_eq!(w.take("a", false).len(), 1);
        assert!(!w.unwait("a", 2), "read already");
    }

    #[test]
    fn the_last_look_closes_an_empty_line_and_nothing_slips_in() {
        let w = Waiting::default();
        w.open("a");
        w.wait("a", said(1));
        assert_eq!(
            w.take("a", true).len(),
            1,
            "something waited, so it stays open"
        );
        assert!(w.wait("a", said(2)));
        assert_eq!(w.take("a", true).len(), 1);
        assert!(w.take("a", true).is_empty());
        assert!(!w.wait("a", said(3)), "closed by the empty last look");
        w.open("b");
        assert!(w.wait("b", said(4)), "a new answer opens a new line");
        assert!(
            w.take("a", false).is_empty(),
            "the old answer's line is gone"
        );
    }
}
