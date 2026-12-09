// What the answer waits on the person for: a command's yes, or the AI's question. The
// answer holds where it is until the screen sends the person's reply or the answer is
// stopped.

use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::Manager;

// What waits for the person, by the answer it belongs to and its number in that answer:
// a command for its yes, or a question for its answer. The number starts again with each
// answer, so without the answer's id a late reply could land on the next answer's ask.
// None is a question passed over. Dropped unanswered — the answer stopped — it counts as
// a no.
type Held = tokio::sync::oneshot::Sender<Option<String>>;
#[derive(Default)]
pub(crate) struct Asks(Mutex<HashMap<(String, usize), Held>>);

#[derive(Clone, Serialize)]
struct AiAsk {
    id: String,
    n: usize,
    command: String,
}

#[derive(Clone, Serialize)]
struct AiQuestion {
    id: String,
    n: usize,
    question: String,
    options: Vec<String>,
}

type Reply = Result<Option<String>, tokio::sync::oneshot::error::RecvError>;

impl Asks {
    // Put in place before the screen is told, so an answer cannot arrive with nowhere to
    // go. An error is the answer stopped while it waited.
    fn hold(&self, id: &str, n: usize) -> Option<tokio::sync::oneshot::Receiver<Option<String>>> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.0.lock().ok()?.insert((id.to_string(), n), tx);
        Some(rx)
    }

    fn answer(&self, id: String, n: usize, said: Option<String>) {
        if let Ok(mut waiting) = self.0.lock()
            && let Some(tx) = waiting.remove(&(id, n))
        {
            let _ = tx.send(said);
        }
    }
}

// The person's answer to whatever waits on them. For a question: the option picked, empty
// for their own words sent as a message of its own, None for the question passed over.
// For a command: `yes` lets it run; anything else leaves it unrun.
#[tauri::command]
pub(crate) fn ai_reply(app: tauri::AppHandle, id: String, n: usize, said: Option<String>) {
    if let Some(asks) = app.try_state::<Asks>() {
        asks.answer(id, n, said);
    }
}

fn wait_for(
    sink: &tauri::AppHandle,
    id: &str,
    n: usize,
) -> Option<tokio::sync::oneshot::Receiver<Option<String>>> {
    sink.try_state::<Asks>()?.hold(id, n)
}

// Only a yes runs the command. A no, a stop, or anything else leaves it unrun.
fn agreed(got: Reply) -> bool {
    matches!(got, Ok(Some(said)) if said == "yes")
}

pub(crate) async fn allowed(sink: &tauri::AppHandle, id: &str, n: usize, call: &Value) -> bool {
    let Some(held) = wait_for(sink, id, n) else {
        return false;
    };
    let _ = tauri::Emitter::emit(
        sink,
        "ai-ask",
        AiAsk {
            id: id.to_string(),
            n,
            command: call["input"]["command"].as_str().unwrap_or("").to_string(),
        },
    );
    agreed(held.await)
}

// The question and its options as the model wrote them, trimmed, or nothing when it is
// not one question with two to four options.
fn question_of(call: &Value) -> Option<(String, Vec<String>)> {
    let question = call["input"]["question"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();
    let options: Vec<String> = call["input"]["options"]
        .as_array()
        .map(|all| {
            all.iter()
                .filter_map(|o| o.as_str())
                .map(|o| o.trim().to_string())
                .filter(|o| !o.is_empty())
                .collect()
        })
        .unwrap_or_default();
    (!question.is_empty() && (2..=4).contains(&options.len())).then_some((question, options))
}

// What the model is told of the person's reply, and whether the question was answered.
fn told_back(got: Reply) -> (String, bool) {
    match got {
        Ok(Some(said)) if said.is_empty() => (
            "The person answered in their own words, in the message that follows.".into(),
            true,
        ),
        Ok(Some(said)) => (format!("The person chose: {said}"), true),
        Ok(None) => (
            "The person skipped the question. Go on with your best judgment, and say what you chose."
                .into(),
            true,
        ),
        Err(_) => ("No answer came.".into(), false),
    }
}

// A question for the person, with the options the model offered. The pick goes back as
// the tool's result; an answer in their own words follows it as a message, the way one
// sent during the work does.
pub(crate) async fn asked(
    sink: &tauri::AppHandle,
    id: &str,
    n: usize,
    call: &Value,
) -> (String, bool) {
    let Some((question, options)) = question_of(call) else {
        return ("Ask one question with two to four options.".into(), false);
    };
    let Some(held) = wait_for(sink, id, n) else {
        return ("The question could not be shown.".into(), false);
    };
    let _ = tauri::Emitter::emit(
        sink,
        "ai-question",
        AiQuestion {
            id: id.to_string(),
            n,
            question,
            options,
        },
    );
    told_back(held.await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_reply_reaches_only_the_one_it_answers() {
        let asks = Asks::default();
        let mut one = asks.hold("a", 1).unwrap();
        let mut two = asks.hold("a", 2).unwrap();
        let mut next = asks.hold("b", 1).unwrap();
        asks.answer("a".into(), 2, Some("yes".into()));
        asks.answer("a".into(), 9, Some("yes".into()));
        assert_eq!(two.try_recv(), Ok(Some("yes".into())));
        assert!(one.try_recv().is_err(), "still waiting");
        asks.answer("a".into(), 2, Some("again".into()));
        asks.answer("a".into(), 1, None);
        assert_eq!(one.try_recv(), Ok(None));
        // A late reply to the first answer does not reach the next answer's ask.
        asks.answer("a".into(), 1, Some("yes".into()));
        assert!(next.try_recv().is_err(), "still waiting");
        asks.answer("b".into(), 1, Some("yes".into()));
        assert_eq!(next.try_recv(), Ok(Some("yes".into())));
    }

    #[test]
    fn only_a_yes_runs_a_command_and_a_stop_is_a_no() {
        let asks = Asks::default();
        let held = asks.hold("a", 1).unwrap();
        drop(asks);
        let stopped = tauri::async_runtime::block_on(held);
        assert!(!agreed(stopped.clone()));
        assert_eq!(told_back(stopped), ("No answer came.".to_string(), false));
        assert!(agreed(Ok(Some("yes".into()))));
        assert!(!agreed(Ok(Some("no".into()))));
        assert!(!agreed(Ok(None)));
    }

    #[test]
    fn a_question_needs_two_to_four_options_and_is_trimmed() {
        let call = |q: &str, o: Value| json!({"input": {"question": q, "options": o}});
        assert_eq!(
            question_of(&call(" Which? ", json!([" a ", "b", "", 3]))),
            Some(("Which?".to_string(), vec!["a".to_string(), "b".to_string()]))
        );
        assert!(question_of(&call("Which?", json!(["only"]))).is_none());
        assert!(question_of(&call("Which?", json!(["a", "b", "c", "d", "e"]))).is_none());
        assert!(question_of(&call("  ", json!(["a", "b"]))).is_none());
        assert!(question_of(&json!({"input": {}})).is_none());
    }

    #[test]
    fn the_model_is_told_what_the_person_did() {
        assert_eq!(
            told_back(Ok(Some("README.md".into()))),
            ("The person chose: README.md".to_string(), true)
        );
        assert!(told_back(Ok(Some(String::new()))).0.contains("own words"));
        assert!(told_back(Ok(None)).0.contains("skipped"));
    }
}
