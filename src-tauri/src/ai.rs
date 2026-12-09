// The AI tab's one road out: a request to the provider with the person's key, the answer
// read back as it streams, the trips through the tools, and a way to stop it. The key
// never comes back to the screen. Each form's own wording is in its file (`anthropic`,
// `openai`), what one trip is made of in `round`, what the model is told first in
// `briefing`, what waits for the person in `answers`, and what the person sends meanwhile
// in `waiting`.

use crate::answers::{allowed, asked};
use crate::attach::file_block;
use crate::briefing::{SUMMARIZE, SUMMARY_ASK, briefing};
use crate::round::{Round, Used, drain_events};
use crate::settings::{address_ok, kept_key, on_this_machine, settings_of};
use crate::talks::{store_of, valid_id};
use crate::term::whole_utf8;
use crate::tools::{tools, use_tool};
use crate::waiting::{Queued, close_waiting, open_waiting, take_waiting, told};
use crate::{anthropic, openai, root_of};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::Manager;
use tauri::ipc::Channel;

// A question may take this many trips through the tools before it is ended. Enough for
// real work across a folder; a loop that never settles stops here instead of spending.
const MOST_ROUNDS: usize = 30;

// The request in flight, so it can be stopped. One at a time: the screen does not send
// again until the answer has ended.
#[derive(Default)]
pub(crate) struct Asking(Mutex<Option<(String, tauri::async_runtime::JoinHandle<()>)>>);

// One turn as the screen sends it. A question may carry files the person attached:
// their names in the conversation's own folder, read and sent again with every request.
#[derive(Deserialize)]
pub(crate) struct Turn {
    role: String,
    content: String,
    #[serde(default)]
    files: Vec<String>,
}

#[derive(Clone, Serialize)]
struct AiEnd {
    id: String,
    stop: String,
    error: Option<String>,
    used: Used,
}

// One client for the life of the app, so the certificate store is read once.
fn client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(c) = CLIENT.get() {
        return Ok(c);
    }
    // A redirect is not followed: it would carry the key to another address, past the
    // check that the connection's own address passed.
    //
    // A connection that goes silent this long is taken for dead and the answer ends with
    // an error; without a limit it would wait forever. The limit is long because some
    // models think for minutes before the first word and send nothing meanwhile, and an
    // answer cut off then is paid for and lost.
    let made = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(600))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    Ok(CLIENT.get_or_init(|| made))
}

// The answer's text goes to the screen on `on_out` as it streams, through every trip of
// this answer, including those that take in what the person sent meanwhile.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn ai_send(
    app: tauri::AppHandle,
    id: String,
    project: String,
    talk_id: String,
    link: String,
    model: String,
    talk: Vec<Turn>,
    on_out: Channel<String>,
    summarize: Option<bool>,
) -> Result<(), String> {
    if talk.is_empty()
        || talk
            .iter()
            .any(|t| t.role != "user" && t.role != "assistant")
    {
        return Err("A conversation is user and assistant turns, starting with the user.".into());
    }
    open_waiting(&app, &id);
    // The slot is held while the answer starts, so it is there before the answer can
    // look for it, even one that fails at once.
    let state = app.state::<Asking>();
    let mut slot = state.0.lock().map_err(|e| e.to_string())?;
    let sink = app.clone();
    let mine = id.clone();
    let task = tauri::async_runtime::spawn(async move {
        let asked = ask(
            &sink,
            &on_out,
            &mine,
            &project,
            &talk_id,
            &link,
            &model,
            &talk,
            summarize.unwrap_or(false),
        )
        .await;
        close_waiting(&sink, &mine);
        let end = match asked {
            Ok((stop, used)) => AiEnd {
                id: mine.clone(),
                stop,
                error: None,
                used,
            },
            // Refused as too long, the screen can make the conversation shorter and ask
            // again, so it is told apart from other failures.
            Err(e) => AiEnd {
                id: mine.clone(),
                stop: if too_long(&e) { "too_long" } else { "error" }.into(),
                error: Some(e),
                used: Used::default(),
            },
        };
        // The slot is emptied before the end is told, so a late stop finds nothing to end.
        // A stop that came first has emptied it and told the end itself.
        let mut mine_still = false;
        if let Some(state) = sink.try_state::<Asking>()
            && let Ok(mut slot) = state.0.lock()
            && slot.as_ref().is_some_and(|(held, _)| *held == mine)
        {
            *slot = None;
            mine_still = true;
        }
        if mine_still {
            let _ = tauri::Emitter::emit(&sink, "ai-end", end);
        }
    });
    if let Some((_, old)) = slot.replace((id, task)) {
        old.abort();
    }
    Ok(())
}

// Stopping drops the connection; the provider ends the answer there and bills what it
// had sent. What already reached the screen stays on it.
#[tauri::command]
pub(crate) fn ai_stop(app: tauri::AppHandle) {
    let held = app
        .try_state::<Asking>()
        .and_then(|s| s.0.lock().ok().and_then(|mut g| g.take()));
    if let Some((id, task)) = held {
        task.abort();
        let end = AiEnd {
            id,
            stop: "stopped".into(),
            error: None,
            used: Used::default(),
        };
        let _ = tauri::Emitter::emit(&app, "ai-end", end);
    }
}

#[allow(clippy::too_many_arguments)]
async fn ask(
    sink: &tauri::AppHandle,
    out: &Channel<String>,
    id: &str,
    project: &str,
    talk_id: &str,
    link: &str,
    model: &str,
    talk: &[Turn],
    summarize: bool,
) -> Result<(String, Used), String> {
    // The address and key come from the settings file, never from the screen: the screen
    // names a connection, and the key goes only to that connection's own address.
    let prefs = settings_of(sink);
    let link = prefs
        .links
        .iter()
        .find(|l| l.id == link)
        .ok_or("That connection is no longer in Settings. Pick another under the box.")?;
    // Anthropic's own form, or OpenAI's Chat Completions that most other providers take.
    // The address of the second is written down to its version, the way its providers
    // print it: `https://api.openai.com/v1`, `http://localhost:11434/v1`.
    let chat = match link.format.as_str() {
        "anthropic" => false,
        "openai" => true,
        other => return Err(format!("`{other}` is not a form this app speaks yet.")),
    };
    address_ok(&link.base)?;
    if model.trim().is_empty() {
        return Err("No model is picked.".into());
    }
    let base = link.base.trim().trim_end_matches('/');
    let url = if chat {
        format!("{base}/chat/completions")
    } else {
        format!("{base}/v1/messages")
    };
    // A model on this machine usually needs no key; anywhere else one is required.
    let key = match kept_key(sink, &link.id) {
        Ok(k) => k,
        Err(_) if on_this_machine(&link.base) => String::new(),
        Err(e) => return Err(e),
    };
    // Asked to summarize, the model is given the conversation and nothing to work with.
    let system = if summarize {
        SUMMARIZE.to_string()
    } else {
        briefing(sink, project)
    };
    let root = root_of(sink)?;
    // The terminal is offered only while the person allows it to be read.
    let mut kit = if summarize { json!([]) } else { tools() };
    if !prefs.read_terminal
        && let Some(all) = kit.as_array_mut()
    {
        all.retain(|t| t["name"] != "read_terminal");
    }
    let blocks = |content: &str, files: &[String]| -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        if !files.is_empty() {
            if !valid_id(talk_id) {
                return Err("No such conversation.".into());
            }
            let dir = store_of(sink, project)?.join(talk_id);
            // What is looked at comes before what is asked about it.
            for f in files {
                out.push(file_block(&dir, f)?);
            }
        }
        // Files may go without a word; an empty text block would be refused.
        if !content.is_empty() {
            out.push(json!({ "type": "text", "text": content }));
        }
        Ok(out)
    };
    let mut messages = Vec::new();
    for t in talk {
        if t.files.is_empty() {
            messages.push(json!({ "role": t.role, "content": t.content }));
        } else {
            messages.push(json!({ "role": t.role, "content": blocks(&t.content, &t.files)? }));
        }
    }
    if summarize {
        let ask = json!({ "type": "text", "text": SUMMARY_ASK });
        match messages.last_mut() {
            Some(last) if last["role"] == "user" => {
                if let Some(s) = last["content"].as_str().map(str::to_string) {
                    last["content"] = json!([{ "type": "text", "text": s }]);
                }
                if let Some(all) = last["content"].as_array_mut() {
                    all.push(ask);
                }
            }
            _ => messages.push(json!({ "role": "user", "content": [ask] })),
        }
    }
    let took = |items: &[Queued]| told(sink, id, items);
    let mut used = Used::default();
    let mut spoke = false;
    let mut n = 0;
    for _ in 0..MOST_ROUNDS {
        let body = if chat {
            openai::body(model.trim(), &system, &messages, &kit, &prefs.effort)
        } else {
            anthropic::body(model.trim(), &system, &messages, &kit, &prefs.effort)
        };
        // Refused as too long partway through, what the tools brought in earlier gives way
        // and the same step is asked again; with nothing left to clear the refusal stands.
        let round = match trip(out, &url, &key, &body, spoke, chat).await {
            Ok(r) => r,
            Err(e) if too_long(&e) && clear_old_results(&mut messages) => continue,
            Err(e) => return Err(e),
        };
        spoke = round.spoke;
        used.add(&round.used);
        // A summary is one answer: nothing waits on it and nothing is run.
        if summarize {
            return Ok((round.stop, used));
        }
        // Only a turn that ended asking for tools has tools to run. One cut off at the
        // length limit or declined may carry a call that is not whole: it is not run.
        if round.stop != "tool_use" {
            // An answer done in the ordinary way does not end while the person has more to
            // say: what waited goes in as the next message, in this same turn. One cut off
            // or declined ends; what waited goes back to the screen.
            let echoed = round.echoed();
            if round.stop != "end_turn" || echoed.is_empty() {
                return Ok((round.stop, used));
            }
            let more = take_waiting(sink, id, true);
            if more.is_empty() {
                return Ok((round.stop, used));
            }
            let mut said = Vec::new();
            for q in &more {
                said.extend(blocks(&q.content, &q.files)?);
            }
            messages.push(json!({ "role": "assistant", "content": echoed }));
            messages.push(json!({ "role": "user", "content": said }));
            took(&more);
            continue;
        }
        let calls = round.calls();
        messages.push(json!({ "role": "assistant", "content": round.echoed() }));
        let mut results = Vec::new();
        for call in calls {
            n += 1;
            let (said, ok) = if call["name"] == "read_terminal" && !prefs.read_terminal {
                (
                    "Reading the terminal is turned off in Settings.".to_string(),
                    false,
                )
            } else if call["name"] == "ask_person" {
                asked(sink, id, n, &call).await
            } else if call["name"] == "run_command"
                && prefs.ask_first
                && !allowed(sink, id, n, &call).await
            {
                (
                    "The person declined to run this command.".to_string(),
                    false,
                )
            } else {
                use_tool(sink, id, n, &root, project, &call).await
            };
            let mut result = json!({
                "type": "tool_result",
                "tool_use_id": call["id"],
                "content": said,
            });
            if !ok {
                result["is_error"] = Value::Bool(true);
            }
            results.push(result);
        }
        // What the person sent meanwhile rides behind the results: the answer reads it
        // before its next step, without stopping the one it was on.
        let more = take_waiting(sink, id, false);
        for q in &more {
            results.extend(blocks(&q.content, &q.files)?);
        }
        if !more.is_empty() {
            took(&more);
        }
        // Every result goes back together, in one message, after the call they answer.
        messages.push(json!({ "role": "user", "content": results }));
    }
    Ok(("rounds".into(), used))
}

const CLEARED: &str = "[Cleared to make room. Use the tool again if this is still needed.]";

// What the tools brought in, cleared in every message but the last, so the model keeps
// what it is working on now. The calls stay; only their results give way. Says whether
// anything was left to clear.
fn clear_old_results(messages: &mut [Value]) -> bool {
    let Some((_, before)) = messages.split_last_mut() else {
        return false;
    };
    let mut cleared = false;
    for m in before {
        for b in m["content"].as_array_mut().into_iter().flatten() {
            if b["type"] == "tool_result" && b["content"] != CLEARED {
                b["content"] = CLEARED.into();
                cleared = true;
            }
        }
    }
    cleared
}

// Whether a provider refused a request for being more than its model reads. No provider
// says so in a field of its own, so its words are read.
fn too_long(error: &str) -> bool {
    let e = error.to_lowercase();
    [
        "too long",
        "context length",
        "context_length",
        "context window",
        "maximum context",
        "too many tokens",
        "exceeds the maximum",
        "token limit",
    ]
    .iter()
    .any(|w| e.contains(w))
}

// One request, read to its end. Text is handed to the screen as it arrives.
async fn trip(
    out: &Channel<String>,
    url: &str,
    key: &str,
    body: &Value,
    spoke: bool,
    chat: bool,
) -> Result<Round, String> {
    let asking = client()?
        .post(url)
        .header("content-type", "application/json");
    let asking = if chat {
        openai::sign(asking, key)
    } else {
        anthropic::sign(asking, key)
    };
    let mut resp = asking
        .body(body.to_string())
        .send()
        .await
        .map_err(|e| format!("Could not reach the provider: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(refused(status.as_u16(), &text));
    }

    let mut round = Round {
        spoke,
        ..Round::default()
    };
    let mut buf = String::new();
    let mut rest = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("The answer broke off: {e}"))?
    {
        // A letter cut in two between pieces of the stream waits for its other half; read
        // piece by piece it would be broken, and could be written broken into a file.
        rest.extend_from_slice(&chunk);
        buf.push_str(&whole_utf8(&mut rest));
        let mut text = String::new();
        for (event, data) in drain_events(&mut buf) {
            text.push_str(&if chat {
                round.take_chat(&data)?
            } else {
                round.take(&event, &data)?
            });
        }
        // One message per network chunk, not per word: the screen redraws once for each.
        if !text.is_empty() {
            let _ = out.send(text);
        }
    }
    if chat {
        round.end_chat();
    }
    if round.stop.is_empty() {
        return Err("The answer broke off before it ended.".into());
    }
    Ok(round)
}

// The models a provider offers, for the settings to pick from. A key typed in the
// settings is used as it is; otherwise the kept one, and only if the address is still the
// one it was kept for. An address on this machine may answer with no key at all.
#[tauri::command]
pub(crate) async fn models_list(
    app: tauri::AppHandle,
    link: String,
    format: String,
    base: String,
    key: Option<String>,
) -> Result<Vec<String>, String> {
    Ok(model_ids(
        &models_text(&app, &link, &format, &base, key).await?,
    ))
}

async fn models_text(
    app: &tauri::AppHandle,
    link: &str,
    format: &str,
    base: &str,
    key: Option<String>,
) -> Result<String, String> {
    address_ok(base)?;
    let key = match key.filter(|k| !k.trim().is_empty()) {
        Some(k) => k,
        None => {
            let kept = settings_of(app)
                .links
                .into_iter()
                .any(|l| l.id == link && l.base.trim() == base.trim());
            match kept.then(|| kept_key(app, link).ok()).flatten() {
                Some(k) => k,
                None if on_this_machine(base) => String::new(),
                None => return Err("Type the key first: the list comes from the provider.".into()),
            }
        }
    };
    let b = base.trim().trim_end_matches('/');
    let asking = if format == "openai" {
        openai::sign(client()?.get(format!("{b}/models")), &key)
    } else {
        anthropic::sign(client()?.get(format!("{b}/v1/models?limit=1000")), &key)
    };
    let resp = asking
        .send()
        .await
        .map_err(|e| format!("Could not reach the provider: {e}"))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(refused(status.as_u16(), &text));
    }
    Ok(text)
}

// The names in a model list, in the provider's own order, each once.
fn model_ids(text: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let mut out: Vec<String> = Vec::new();
    for m in v["data"].as_array().into_iter().flatten() {
        if let Some(id) = m["id"].as_str()
            && !out.iter().any(|o| o == id)
        {
            out.push(id.to_string());
        }
    }
    out
}

// The provider's own words about why it said no, with the status in front.
fn refused(status: u16, body: &str) -> String {
    let said: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    // Some providers wrap the error in a list of one.
    let said = if said.is_array() {
        said[0].clone()
    } else {
        said
    };
    let kind = said["error"]["type"].as_str().unwrap_or("");
    let why = said["error"]["message"].as_str().unwrap_or(body.trim());
    if kind.is_empty() {
        format!("{status}: {why}")
    } else {
        format!("{status} {kind}: {why}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_list_reads_as_names_in_order() {
        let text = r#"{"data":[{"id":"claude-opus-5-5","display_name":"Opus"},{"id":"gpt-5"},{"id":"gpt-5"},{"name":"no id"}]}"#;
        assert_eq!(model_ids(text), vec!["claude-opus-5-5", "gpt-5"]);
        assert!(model_ids("not json").is_empty());
    }

    #[test]
    fn old_tool_results_give_way_and_the_last_stays() {
        let mut m = vec![
            json!({"role":"user","content":"ask"}),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"1","content":"big"}]}),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"2","content":"now"}]}),
        ];
        assert!(clear_old_results(&mut m));
        assert!(!clear_old_results(&mut m));
        assert_eq!(m[0]["content"], "ask");
        assert!(
            m[1]["content"][0]["content"]
                .as_str()
                .unwrap()
                .starts_with("[Cleared")
        );
        assert_eq!(m[2]["content"][0]["content"], "now");
    }

    #[test]
    fn a_refused_request_says_why() {
        let r = refused(
            401,
            "{\"type\":\"error\",\"error\":{\"type\":\"authentication_error\",\"message\":\"invalid x-api-key\"}}",
        );
        assert_eq!(r, "401 authentication_error: invalid x-api-key");
        assert_eq!(refused(502, "Bad Gateway"), "502: Bad Gateway");
    }

    #[test]
    fn a_refusal_for_length_is_told_apart() {
        assert!(too_long(
            "400 invalid_request_error: prompt is too long: 210000 tokens"
        ));
        assert!(too_long(
            "400: This model's maximum context length is 128000 tokens."
        ));
        assert!(!too_long("401 authentication_error: invalid x-api-key"));
    }
}
