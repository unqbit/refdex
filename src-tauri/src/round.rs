// One trip to the provider as both forms read it: the stream cut into its events, the
// blocks put back together, and what the trip cost. Each form fills it in its own file
// (`anthropic`, `openai`); `ai` sends the trips and hands the blocks back.

use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Clone, Serialize, Default, Debug, PartialEq)]
pub(crate) struct Used {
    pub(crate) input: u64,
    pub(crate) cached: u64,
    pub(crate) written: u64,
    pub(crate) output: u64,
}

impl Used {
    pub(crate) fn add(&mut self, other: &Used) {
        self.input += other.input;
        self.cached += other.cached;
        self.written += other.written;
        self.output += other.output;
    }
}

// One trip to the provider, put back together from the stream: every content block as
// it was sent — text, thinking with its signature, tool calls — because the next trip
// must hand them back unchanged.
#[derive(Default)]
pub(crate) struct Round {
    pub(crate) spoke: bool,
    pub(crate) blocks: Vec<Value>,
    pub(crate) partial: HashMap<usize, String>,
    pub(crate) stop: String,
    pub(crate) used: Used,
    // Where the other form's text and calls are being put together, since its pieces
    // name no block of their own.
    pub(crate) text_at: Option<usize>,
    pub(crate) slots: HashMap<u64, usize>,
}

impl Round {
    // A tool's input is read strictly once it is whole. What does not parse is kept as
    // written, so the model can be told exactly what it sent.
    pub(crate) fn close(&mut self, at: usize) {
        if let Some(raw) = self.partial.remove(&at)
            && let Some(block) = self.blocks.get_mut(at)
        {
            match serde_json::from_str::<Value>(if raw.trim().is_empty() { "{}" } else { &raw }) {
                Ok(input) if input.is_object() => block["input"] = input,
                _ => {
                    block["input"] = json!({});
                    block["refdex_raw"] = Value::String(raw);
                }
            }
        }
    }

    // The blocks as they go back, without what this app noted on them for itself.
    pub(crate) fn echoed(&self) -> Vec<Value> {
        self.blocks
            .iter()
            .filter(|b| !b.is_null())
            .map(|b| {
                let mut b = b.clone();
                if let Some(o) = b.as_object_mut() {
                    o.remove("refdex_raw");
                }
                b
            })
            .collect()
    }

    // The calls to run, with what was sent.
    pub(crate) fn calls(&self) -> Vec<Value> {
        self.blocks
            .iter()
            .filter(|b| b["type"] == "tool_use")
            .cloned()
            .collect()
    }
}

// A piece of streamed text added to the end of the block's own. Rebuilt whole for each
// piece instead, a long answer would be copied again for every word that arrives.
pub(crate) fn grow(text: &mut Value, piece: &str) {
    match text {
        Value::String(s) => s.push_str(piece),
        other => *other = Value::String(piece.to_string()),
    }
}

// Server-sent events are separated by a blank line, and a line ends with `\r\n`, `\n` or
// a lone `\r`. Whole events are taken out of the buffer; a half-arrived one stays for the
// next chunk. A `\r` at the very end waits too: it may be the first half of `\r\n`.
pub(crate) fn drain_events(buf: &mut String) -> Vec<(String, String)> {
    if buf.contains('\r') {
        let held = buf.ends_with('\r');
        let body = buf.strip_suffix('\r').unwrap_or(buf);
        let mut fixed = body.replace("\r\n", "\n").replace('\r', "\n");
        if held {
            fixed.push('\r');
        }
        *buf = fixed;
    }
    let mut out = Vec::new();
    while let Some(end) = buf.find("\n\n") {
        let block: String = buf.drain(..end + 2).collect();
        let mut event = String::new();
        let mut data = Vec::new();
        for line in block.lines() {
            if let Some(v) = line.strip_prefix("event:") {
                event = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("data:") {
                data.push(v.strip_prefix(' ').unwrap_or(v).to_string());
            }
        }
        if !event.is_empty() || !data.is_empty() {
            out.push((event, data.join("\n")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_taken_whole_and_a_half_one_waits() {
        let mut buf = String::from(
            "event: ping\ndata: {\"type\":\"ping\"}\n\nevent: content_block_delta\ndata: {\"ty",
        );
        let got = drain_events(&mut buf);
        assert_eq!(
            got,
            vec![("ping".to_string(), "{\"type\":\"ping\"}".to_string())]
        );
        assert_eq!(buf, "event: content_block_delta\ndata: {\"ty");
        buf.push_str("pe\":\"x\"}\r\n\r\n");
        let got = drain_events(&mut buf);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, "content_block_delta");
        assert!(buf.is_empty());
    }

    #[test]
    fn a_lone_cr_ends_a_line_and_one_space_is_taken_after_data() {
        let mut buf = String::from("data:  two spaces\r\rdata:none\r");
        assert_eq!(
            drain_events(&mut buf),
            vec![(String::new(), " two spaces".to_string())]
        );
        // The last `\r` may still be the first half of `\r\n`.
        assert_eq!(buf, "data:none\r");
        buf.push_str("\n\r\n");
        assert_eq!(
            drain_events(&mut buf),
            vec![(String::new(), "none".to_string())]
        );
        assert!(buf.is_empty());
    }

    #[test]
    fn what_each_request_cost_adds_up() {
        let mut used = Used::default();
        used.add(&Used {
            input: 10,
            cached: 1000,
            written: 50,
            output: 7,
        });
        used.add(&Used {
            input: 20,
            cached: 1100,
            written: 0,
            output: 9,
        });
        assert_eq!(
            (used.input, used.cached, used.written, used.output),
            (30, 2100, 50, 16)
        );
    }
}
