// The second form an AI is reached in: OpenAI's Chat Completions, which most providers
// other than Anthropic also take — OpenAI, Gemini, OpenRouter, Ollama, LM Studio and the
// like. Everywhere else the conversation keeps Anthropic's shape; this turns it into
// this form on the way out and reads the answer back into the same rounds, so the tools,
// the queue and the screen do not know which form carried it.

use crate::round::{Round, Used, grow};
use serde_json::{Value, json};

// The request: the briefing as the first message, the conversation, and the tools in
// this form's wrapping. No length limit is sent — providers disagree on its name, and
// their own default is the one their models are tuned to.
pub(crate) fn body(
    model: &str,
    system: &str,
    messages: &[Value],
    tools: &Value,
    effort: &str,
) -> Value {
    let mut out = vec![json!({ "role": "system", "content": system })];
    for m in messages {
        out.extend(message(m));
    }
    let tools: Vec<Value> = tools
        .as_array()
        .map(|all| {
            all.iter()
                .map(|t| {
                    json!({
                        "type": "function",
                        "function": {
                            "name": t["name"],
                            "description": t["description"],
                            "parameters": t["input_schema"],
                        },
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let mut body = json!({
        "model": model,
        "stream": true,
        // Without this the stream carries no count of what was read and written.
        "stream_options": { "include_usage": true },
        "messages": out,
    });
    // An empty list of tools is refused by some providers; a summary is asked with none.
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
    }
    // Only a model that reasons knows this, and some refuse a request that carries it.
    // The middle level is every provider's own default, so it is not sent at all.
    match effort {
        "low" => body["reasoning_effort"] = "low".into(),
        "high" | "max" => body["reasoning_effort"] = "high".into(),
        _ => {}
    }
    body
}

// One turn, rewritten. A turn of tool results becomes one message per result, each
// naming the call it answers, ahead of anything the person sent with them. Thinking has
// no place in this form and is left out.
fn message(m: &Value) -> Vec<Value> {
    let role = m["role"].as_str().unwrap_or("user");
    let Some(blocks) = m["content"].as_array() else {
        return vec![json!({ "role": role, "content": m["content"] })];
    };
    if role == "assistant" {
        let text = blocks
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n\n");
        let calls: Vec<Value> = blocks
            .iter()
            .filter(|b| b["type"] == "tool_use")
            .map(|b| {
                let mut call = json!({
                    "id": b["id"],
                    "type": "function",
                    "function": { "name": b["name"], "arguments": b["input"].to_string() },
                });
                if b["extra_content"].is_object() {
                    call["extra_content"] = b["extra_content"].clone();
                }
                call
            })
            .collect();
        let mut said = json!({
            "role": "assistant",
            "content": if text.is_empty() { Value::Null } else { Value::String(text) },
        });
        if !calls.is_empty() {
            said["tool_calls"] = Value::Array(calls);
        }
        return vec![said];
    }
    let mut out = Vec::new();
    let mut parts = Vec::new();
    for b in blocks {
        match b["type"].as_str() {
            Some("tool_result") => {
                let said = b["content"].as_str().unwrap_or("");
                out.push(json!({
                    "role": "tool",
                    "tool_call_id": b["tool_use_id"],
                    "content": if b["is_error"] == true {
                        format!("Error: {said}")
                    } else {
                        said.to_string()
                    },
                }));
            }
            Some("text") => parts.push(json!({ "type": "text", "text": b["text"] })),
            Some("image") => parts.push(json!({
                "type": "image_url",
                "image_url": { "url": data_url(&b["source"]) },
            })),
            // A text file goes as text with its name in front; this form has no block for it.
            Some("document") if b["source"]["type"] == "text" => parts.push(json!({
                "type": "text",
                "text": format!(
                    "File `{}`:\n\n{}",
                    b["title"].as_str().unwrap_or("file"),
                    b["source"]["data"].as_str().unwrap_or("")
                ),
            })),
            Some("document") => parts.push(json!({
                "type": "file",
                "file": { "filename": b["title"], "file_data": data_url(&b["source"]) },
            })),
            _ => {}
        }
    }
    if !parts.is_empty() {
        out.push(json!({ "role": "user", "content": parts }));
    }
    out
}

fn data_url(source: &Value) -> String {
    format!(
        "data:{};base64,{}",
        source["media_type"]
            .as_str()
            .unwrap_or("application/octet-stream"),
        source["data"].as_str().unwrap_or("")
    )
}

// The key, when there is one: a model on this machine usually takes none.
pub(crate) fn sign(r: reqwest::RequestBuilder, key: &str) -> reqwest::RequestBuilder {
    if key.is_empty() {
        r
    } else {
        r.bearer_auth(key)
    }
}

impl Round {
    // Takes one event of this form's stream. What comes back is text for the screen.
    pub(crate) fn take_chat(&mut self, data: &str) -> Result<String, String> {
        let v: Value = match serde_json::from_str(data) {
            Ok(v) => v,
            Err(_) => return Ok(String::new()),
        };
        if v["error"].is_object() {
            let e = &v["error"];
            return Err(format!(
                "{}: {}",
                e["type"].as_str().or(e["code"].as_str()).unwrap_or("error"),
                e["message"]
                    .as_str()
                    .unwrap_or("the provider ended the answer")
            ));
        }
        if v["usage"].is_object() {
            let u = &v["usage"];
            let read = u["prompt_tokens"].as_u64().unwrap_or(0);
            let cached = u["prompt_tokens_details"]["cached_tokens"]
                .as_u64()
                .unwrap_or(0);
            self.used = Used {
                input: read.saturating_sub(cached),
                cached,
                written: 0,
                output: u["completion_tokens"].as_u64().unwrap_or(0),
            };
        }
        let choice = &v["choices"][0];
        let delta = &choice["delta"];
        let mut said = String::new();
        if let Some(t) = delta["content"].as_str()
            && !t.is_empty()
        {
            let at = match self.text_at {
                Some(at) => at,
                None => {
                    // A text after text already shown starts on a line of its own.
                    if self.spoke {
                        said.push_str("\n\n");
                    }
                    self.blocks.push(json!({ "type": "text", "text": "" }));
                    self.text_at = Some(self.blocks.len() - 1);
                    self.blocks.len() - 1
                }
            };
            grow(&mut self.blocks[at]["text"], t);
            self.spoke = true;
            said.push_str(t);
        }
        // A call arrives in pieces under its index: its id and name once, its arguments
        // a few letters at a time. Some providers send each call whole and leave the
        // index out, so a new id under the same index is a new call.
        for call in delta["tool_calls"].as_array().into_iter().flatten() {
            let k = call["index"].as_u64().unwrap_or(0);
            let id = call["id"].as_str().filter(|s| !s.is_empty());
            let at = match self.slots.get(&k) {
                Some(&at) if id.is_none_or(|id| self.blocks[at]["id"] == id) => at,
                _ => {
                    self.blocks
                        .push(json!({ "type": "tool_use", "id": "", "name": "", "input": {} }));
                    self.slots.insert(k, self.blocks.len() - 1);
                    self.blocks.len() - 1
                }
            };
            if let Some(id) = id {
                self.blocks[at]["id"] = id.into();
            }
            // What the provider attaches to a call of its own, such as Gemini's thought
            // signature, has to come back with it, or the next request is refused.
            if call["extra_content"].is_object() {
                self.blocks[at]["extra_content"] = call["extra_content"].clone();
            }
            if let Some(name) = call["function"]["name"].as_str().filter(|s| !s.is_empty()) {
                self.blocks[at]["name"] = name.into();
            }
            let args = &call["function"]["arguments"];
            let piece = match args.as_str() {
                Some(s) => s.to_string(),
                None if args.is_object() => args.to_string(),
                None => String::new(),
            };
            self.partial.entry(at).or_default().push_str(&piece);
        }
        if let Some(why) = choice["finish_reason"].as_str() {
            self.stop = match why {
                "tool_calls" | "function_call" => "tool_use",
                "length" => "max_tokens",
                "content_filter" => "refusal",
                _ => "end_turn",
            }
            .into();
        }
        Ok(said)
    }

    // The stream has ended. Each call's arguments are read now that they are whole. Some
    // providers end a turn that asked for tools as an ordinary stop; the calls say what
    // it was. One without an id is given one, since its result has to name it.
    pub(crate) fn end_chat(&mut self) {
        let open: Vec<usize> = self.partial.keys().copied().collect();
        for at in open {
            self.close(at);
        }
        let mut asked = false;
        for (i, b) in self.blocks.iter_mut().enumerate() {
            if b["type"] == "tool_use" {
                asked = true;
                if b["id"].as_str().is_none_or(str::is_empty) {
                    b["id"] = Value::String(format!("call_{i}"));
                }
            }
        }
        if asked && self.stop == "end_turn" {
            self.stop = "tool_use".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_is_rewritten_into_chat_messages() {
        let messages = vec![
            json!({ "role": "user", "content": [
                { "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": "AAA" } },
                { "type": "document", "title": "a.txt", "source": { "type": "text", "media_type": "text/plain", "data": "hi" } },
                { "type": "text", "text": "look" },
            ] }),
            json!({ "role": "assistant", "content": [
                { "type": "thinking", "thinking": "hm", "signature": "s" },
                { "type": "text", "text": "Reading." },
                { "type": "tool_use", "id": "t1", "name": "read_file", "input": { "path": "a.md" } },
            ] }),
            json!({ "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": "t1", "content": "body", "is_error": true },
                { "type": "text", "text": "and this" },
            ] }),
        ];
        let tools = json!([{ "name": "read_file", "description": "d", "input_schema": { "type": "object" } }]);
        let b = body("m", "brief", &messages, &tools, "medium");
        assert!(b.get("reasoning_effort").is_none());
        assert_eq!(
            body("m", "b", &[], &tools, "max")["reasoning_effort"],
            "high"
        );
        let out = b["messages"].as_array().unwrap();
        assert_eq!(out[0], json!({ "role": "system", "content": "brief" }));
        assert_eq!(
            out[1]["content"][0]["image_url"]["url"],
            "data:image/png;base64,AAA"
        );
        assert_eq!(out[1]["content"][1]["text"], "File `a.txt`:\n\nhi");
        assert_eq!(out[2]["content"], "Reading.");
        assert_eq!(
            out[2]["tool_calls"][0]["function"]["arguments"],
            "{\"path\":\"a.md\"}"
        );
        assert_eq!(
            out[3],
            json!({ "role": "tool", "tool_call_id": "t1", "content": "Error: body" })
        );
        assert_eq!(out[4]["content"][0]["text"], "and this");
        assert_eq!(out.len(), 5);
        assert_eq!(b["tools"][0]["function"]["parameters"]["type"], "object");
    }

    #[test]
    fn a_chat_stream_reads_back_into_a_round() {
        let mut r = Round::default();
        let said = r
            .take_chat(r#"{"choices":[{"delta":{"content":"Hel"}}]}"#)
            .unwrap()
            + &r.take_chat(r#"{"choices":[{"delta":{"content":"lo"}}]}"#)
                .unwrap();
        assert_eq!(said, "Hello");
        r.take_chat(r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"read_file","arguments":"{\"pa"}}]}}]}"#).unwrap();
        r.take_chat(r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"th\":\"a.md\"}"}}]}}]}"#).unwrap();
        r.take_chat(r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#)
            .unwrap();
        r.take_chat(r#"{"choices":[],"usage":{"prompt_tokens":100,"completion_tokens":7,"prompt_tokens_details":{"cached_tokens":60}}}"#).unwrap();
        r.take_chat("[DONE]").unwrap();
        r.end_chat();
        assert_eq!(r.stop, "tool_use");
        assert_eq!(r.blocks[0]["text"], "Hello");
        assert_eq!(r.blocks[1]["input"], json!({ "path": "a.md" }));
        assert_eq!(r.calls().len(), 1);
        assert_eq!((r.used.input, r.used.cached, r.used.output), (40, 60, 7));
        let e = r.take_chat(r#"{"error":{"message":"slow down","type":"rate_limit"}}"#);
        assert_eq!(e, Err("rate_limit: slow down".to_string()));
    }

    #[test]
    fn whole_calls_without_an_index_stay_apart_and_keep_what_the_provider_attached() {
        let mut r = Round::default();
        r.take_chat(r#"{"choices":[{"index":0,"delta":{"tool_calls":[{"id":"a","type":"function","extra_content":{"google":{"thought_signature":"sig"}},"function":{"name":"read_file","arguments":"{\"path\":\"a.md\"}"}}]}}]}"#).unwrap();
        r.take_chat(r#"{"choices":[{"index":0,"delta":{"tool_calls":[{"id":"b","type":"function","function":{"name":"read_file","arguments":"{\"path\":\"b.md\"}"}}]}}]}"#).unwrap();
        r.take_chat(r#"{"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}"#)
            .unwrap();
        r.end_chat();
        let calls = r.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0]["input"], json!({ "path": "a.md" }));
        assert_eq!(calls[1]["input"], json!({ "path": "b.md" }));
        assert_eq!(r.stop, "tool_use");
        let sent = message(&json!({ "role": "assistant", "content": r.echoed() }));
        let back = sent[0]["tool_calls"].as_array().unwrap();
        assert_eq!(
            back[0]["extra_content"]["google"]["thought_signature"],
            "sig"
        );
        assert!(back[1].get("extra_content").is_none());
    }
}
