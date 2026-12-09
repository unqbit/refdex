/* The AI's question to the person (`Question`). While it waits it rises in place of the
   box; the answer goes back from here, and the line above the answer keeps it. */

import { invoke, listen } from "./bridge.js";
import { icon } from "./icons.js";
import { mdInline } from "./refmark.js";
import { $, tell } from "./state.js";
import { NOW, TALK } from "./talk.js";
import { queueAsk } from "./waiting.js";

/* A question from the AI, held until the person picks or writes an answer. */
listen("ai-question", p => {
  if(p.id !== NOW) return;
  const turn = TALK.at(-1);
  const steps = turn.steps ??= [];
  steps.push({ n: p.n, tool: "ask_person", what: p.question, options: p.options, state: "ask",
               t0: Date.now() });
  tell("turn");
  tell("box");
});

function waitingQuestion(){
  const turn = TALK.at(-1);
  return (turn?.steps || []).find(s => s.tool === "ask_person" && s.state === "ask") || null;
}

/* `said` goes to the AI: the option itself, nothing for an answer that follows as a
   message, or null for a question passed over. `shown` is what the line keeps. */
function answerQuestion(s, said, shown){
  if(s.state !== "ask") return;
  invoke("ai_reply", { id: NOW, n: s.n, said }).catch(() => {});
  s.state = "ok";
  s.answer = shown;
  delete s.options;
  tell("box");
  tell("turn");
}

/* The question rises in place of the box while it waits, so it cannot be missed and the
   box cannot be mistaken for the way on. Options stand one under another; a pick only
   marks, and nothing goes until Confirm. The last row takes an answer in the person's
   own words, which goes the way a message sent during the work goes. */
let SHOWN = null;
export function wearQuestion(){
  const s = NOW ? waitingQuestion() : null;
  $("ask").hidden = !!s;
  $("quest").hidden = !s;
  if(s === SHOWN) return;
  SHOWN = s;
  if(s) drawQuestion(s);
}

/* Code and emphasis as the model wrote them. A link or a picture is left as its words:
   in a sheet that is answered by pressing, a link would be one more thing to press. */
export function marked(el, src){
  el.innerHTML = mdInline(src);
  el.querySelectorAll("a, img").forEach(x => {
    x.replaceWith(x.tagName === "IMG" ? x.alt : x.textContent);
  });
}

function drawQuestion(s){
  marked($("questwhat"), s.what);
  const box = $("questpicks");
  box.innerHTML = "";
  const go = $("questgo");
  let chosen = null;
  /* Each row is a radio of one group, so the page itself keeps one picked and the keys
     reach them the way they reach any choice. */
  function row(i){
    const r = document.createElement("label");
    r.className = "pick";
    r.dot = document.createElement("input");
    r.dot.type = "radio";
    r.dot.name = "questpick";
    r.dot.className = "dot";
    r.dot.onchange = () => { choose(r); };
    const key = document.createElement("span");
    key.className = "key";
    key.textContent = i + 1;
    r.append(r.dot, key);
    box.appendChild(r);
    return r;
  }
  const rows = s.options.map((o, i) => {
    const r = row(i);
    const text = document.createElement("span");
    text.className = "text";
    marked(text, o);
    r.appendChild(text);
    r.said = o;
    return r;
  });
  const other = row(rows.length);
  other.classList.add("other");
  const own = document.createElement("textarea");
  own.rows = 1;
  own.placeholder = "Answer in your own words";
  own.setAttribute("aria-label", "Answer in your own words");
  other.appendChild(own);
  other.own = own;
  other.onclick = () => { choose(other); own.focus(); };
  own.oninput = () => choose(other);
  rows.push(other);
  function ready(){ return !!chosen && (!chosen.own || !!chosen.own.value.trim()); }
  function choose(r){
    chosen = r;
    r.dot.checked = true;
    go.disabled = !ready();
  }
  function step(r){
    choose(r);
    (r.own || r.dot).focus();
  }
  go.disabled = true;
  go.onclick = () => {
    if(!ready() || s.state !== "ask") return;
    go.disabled = true;
    go.onclick = null;
    if(chosen.own){
      const said = chosen.own.value.trim();
      queueAsk(said, true).then(() => { answerQuestion(s, "", said); });
    } else {
      answerQuestion(s, chosen.said, chosen.said);
    }
  };
  $("questskip").onclick = () => { answerQuestion(s, null, "Skipped"); };
  $("queststop").onclick = () => { invoke("ai_stop").catch(() => {}); };
  /* Digits pick, arrows move, Enter confirms; inside the own-words row Shift+Enter is a
     new line and digits are its text. */
  $("quest").onkeydown = e => {
    const writing = e.target === own;
    const at = rows.indexOf(chosen);
    if(!writing && /^[1-9]$/.test(e.key) && rows[e.key - 1]){
      e.preventDefault();
      step(rows[e.key - 1]);
    } else if(e.key === "ArrowDown" || e.key === "ArrowUp"){
      if(writing && own.value.includes("\n")) return;
      e.preventDefault();
      const next = at < 0 ? 0 : at + (e.key === "ArrowDown" ? 1 : -1);
      step(rows[(next + rows.length) % rows.length]);
    } else if(e.key === "Enter" && !e.shiftKey && !e.isComposing){
      e.preventDefault();
      const r = e.target.closest(".pick");
      if(!writing && r && r !== chosen) choose(r);
      else go.click();
    }
  };
  $("queststop").innerHTML = icon("square");
  /* Into the sheet only when nothing else holds the keys. */
  const held = document.activeElement;
  if(!$("ai").hidden && (!held || held === document.body || held === $("asking"))) rows[0].dot.focus();
}
