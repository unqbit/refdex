// The first form an AI is reached in: Anthropic's own Messages API. The conversation is
// held in this shape everywhere else, so going out it is sent as it is; what is this
// form's own is the request around it, the headers, and how its stream is read back.

use crate::round::{Round, Used, grow};
use serde_json::{Value, json};

const VERSION: &str = "2026-10-21";
const MOST_OUT: u32 = 64_000;

// The request: the briefing apart, the conversation as it is held, and the tools.
pub(crate) fn body(
    model: &str,
    system: &str,
    messages: &[Value],
    tools: &Value,
    effort: &str,
) -> Value {
    let mut body = json!({
        "model": model,
        "max_tokens": MOST_OUT,
        "stream": true,
        "system": system,
        "messages": messages,
        "output_config": { "effort": effort },
        // The conversation is sent whole every turn; this keeps the part already
        // sent in the provider's cache so it is billed at the cached rate.
        "cache_control": { "type": "ephemeral" },
    });
    // A summary is asked with no tools, and an empty list says nothing.
    if tools.as_array().is_some_and(|t| !t.is_empty()) {
        body["tools"] = tools.clone();
    }
    body
}

// The key and the version this form asks every request to carry.
pub(crate) fn sign(r: reqwest::RequestBuilder, key: &str) -> reqwest::RequestBuilder {
    r.header("x-api-key", key)
        .header("anthropic-version", VERSION)
}

impl Round {
    // Takes one event. What comes back is text for the screen, if the event carried any.
    pub(crate) fn take(&mut self, event: &str, data: &str) -> Result<String, String> {
        let v: Value = match serde_json::from_str(data) {
            Ok(v) => v,
            Err(_) => return Ok(String::new()),
        };
        let at = v["index"].as_u64().unwrap_or(0) as usize;
        match v["type"].as_str().unwrap_or(event) {
            "message_start" => {
                let u = &v["message"]["usage"];
                self.used = Used {
                    input: u["input_tokens"].as_u64().unwrap_or(0),
                    cached: u["cache_read_input_tokens"].as_u64().unwrap_or(0),
                    written: u["cache_creation_input_tokens"].as_u64().unwrap_or(0),
                    output: u["output_tokens"].as_u64().unwrap_or(0),
                };
            }
            "content_block_start" => {
                while self.blocks.len() <= at {
                    self.blocks.push(Value::Null);
                }
                self.blocks[at] = v["content_block"].clone();
                match v["content_block"]["type"].as_str() {
                    Some("tool_use") => {
                        self.partial.insert(at, String::new());
                    }
                    // A text block after text already shown starts on a line of its own.
                    Some("text") if self.spoke => {
                        return Ok("\n\n".into());
                    }
                    _ => {}
                }
            }
            "content_block_delta" => {
                let d = &v["delta"];
                let Some(block) = self.blocks.get_mut(at) else {
                    return Ok(String::new());
                };
                match d["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        let t = d["text"].as_str().unwrap_or("");
                        grow(&mut block["text"], t);
                        self.spoke |= !t.is_empty();
                        return Ok(t.to_string());
                    }
                    "thinking_delta" => {
                        grow(&mut block["thinking"], d["thinking"].as_str().unwrap_or(""));
                    }
                    "signature_delta" => block["signature"] = d["signature"].clone(),
                    "input_json_delta" => {
                        if let Some(p) = self.partial.get_mut(&at) {
                            p.push_str(d["partial_json"].as_str().unwrap_or(""));
                        }
                    }
                    _ => {}
                }
            }
            "content_block_stop" => self.close(at),
            "message_delta" => {
                self.stop = v["delta"]["stop_reason"]
                    .as_str()
                    .unwrap_or("end_turn")
                    .to_string();
                self.used.output = v["usage"]["output_tokens"]
                    .as_u64()
                    .unwrap_or(self.used.output);
            }
            "error" => {
                return Err(format!(
                    "{}: {}",
                    v["error"]["type"].as_str().unwrap_or("error"),
                    v["error"]["message"]
                        .as_str()
                        .unwrap_or("the provider ended the answer")
                ));
            }
            _ => {}
        }
        Ok(String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::round::drain_events;

    // Feeds a whole stream through one round and gives back the text it showed.
    fn run(round: &mut Round, stream: &str) -> Result<String, String> {
        let mut buf = stream.to_string();
        let mut text = String::new();
        for (e, d) in drain_events(&mut buf) {
            text.push_str(&round.take(&e, &d)?);
        }
        Ok(text)
    }

    fn ev(data: Value) -> String {
        format!(
            "event: {}\ndata: {}\n\n",
            data["type"].as_str().unwrap(),
            data
        )
    }

    #[test]
    fn a_stream_reads_as_text_usage_and_a_stop() {
        let stream = [
            ev(json!({"type":"message_start","message":{"usage":{"input_tokens":12,"cache_read_input_tokens":900,"cache_creation_input_tokens":30,"output_tokens":1}}})),
            ev(json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}})),
            ev(json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hm"}})),
            ev(json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig"}})),
            ev(json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}})),
            ev(json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"안녕"}})),
            ev(json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"하세요"}})),
            ev(json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":42}})),
            ev(json!({"type":"message_stop"})),
        ]
        .concat();
        let mut round = Round::default();
        assert_eq!(run(&mut round, &stream).unwrap(), "안녕하세요");
        assert_eq!(round.stop, "end_turn");
        assert_eq!(
            round.used,
            Used {
                input: 12,
                cached: 900,
                written: 30,
                output: 42,
            }
        );
        // The thinking goes back with its signature, unchanged.
        assert_eq!(
            round.echoed(),
            vec![
                json!({"type":"thinking","thinking":"hm","signature":"sig"}),
                json!({"type":"text","text":"안녕하세요"}),
            ]
        );
    }

    #[test]
    fn a_tool_call_is_put_together_and_a_broken_one_kept_as_sent() {
        let stream = [
            ev(json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"a","name":"read_file","input":{}}})),
            ev(json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"path\":"}})),
            ev(json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"\"a.md\"}"}})),
            ev(json!({"type":"content_block_stop","index":0})),
            ev(json!({"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"b","name":"list_dir","input":{}}})),
            ev(json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"path\":"}})),
            ev(json!({"type":"content_block_stop","index":1})),
            ev(json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":9}})),
        ]
        .concat();
        // Text already shown in an earlier round: a new text block starts apart.
        let mut round = Round {
            spoke: true,
            ..Round::default()
        };
        run(&mut round, &stream).unwrap();
        assert_eq!(round.stop, "tool_use");
        let calls = round.calls();
        assert_eq!(calls[0]["input"], json!({"path":"a.md"}));
        assert_eq!(calls[1]["refdex_raw"], "{\"path\":");
        // What goes back carries no mark of the app's own.
        assert!(round.echoed().iter().all(|b| b.get("refdex_raw").is_none()));
        let more = ev(
            json!({"type":"content_block_start","index":2,"content_block":{"type":"text","text":""}}),
        );
        assert_eq!(run(&mut round, &more).unwrap(), "\n\n");
    }

    #[test]
    fn an_error_mid_stream_says_why() {
        let mut round = Round::default();
        let e = run(
            &mut round,
            &ev(json!({"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}})),
        );
        assert_eq!(e, Err("overloaded_error: Overloaded".into()));
    }
}
