/* The `AI` tab. What is said is read as markdown, both ways, and the answer is drawn as
   it arrives. Each project keeps its own conversations and its own memory, both managed
   from the row under the box, where the conversation is written.

   This file draws and sends, and is the top of the tab: it brings in the others and
   none of them brings it in. What they share sits in talk.js; the files waiting to go
   are attach.js's, the messages waiting to be read waiting.js's. */

import { PEND, chip, closeMention, mentionKey, mentions, setPend } from "./attach.js";
import { channel, invoke, listen } from "./bridge.js";
import { keep, syncTalk, titleOf, wearName } from "./conversations.js";
import { openInFile, openPath, wireLinks, wireTools } from "./doc.js";
import { icon } from "./icons.js";
import { mdToHtml } from "./refmark.js";
import { keepPrefs, PREFS } from "./prefs.js";
import { marked, wearQuestion } from "./question.js";
import { $, hear } from "./state.js";
import { CUR, NOW, TALK, VIEW, clockOf, dayOf, ensureTalk, setNow } from "./talk.js";
import { WAIT, nowAsked, queueAsk, sendNow, takeWait } from "./waiting.js";

export function drawTalk(){
  if(VIEW === "said") $("aititle").textContent = titleOf() || "New conversation";
  wearName();
  const box = $("said");
  if(!TALK.length){
    box.className = "empty";
    box.textContent = "Ask about the documents in this folder.";
    return;
  }
  box.className = "";
  box.innerHTML = "";
  unmeasured = [];
  /* A line with the date where the day changes. A turn kept before turns had times has
     none, and starts no day. */
  let day = "";
  const asked = [];
  TALK.forEach((turn, i) => {
    if(turn.who === "Summary"){
      box.appendChild(summaryRow(turn));
      return;
    }
    if(turn.at && dayOf(turn.at) !== day){
      day = dayOf(turn.at);
      const line = document.createElement("div");
      line.className = "day";
      line.textContent = day;
      box.appendChild(line);
    }
    const row = document.createElement("div");
    paint(row, turn);
    box.appendChild(row);
    if(turn.who === "You"){
      asked.push([row, turn]);
      again(row, i);
    }
  });
  foldLong(asked);
  box.scrollTop = box.scrollHeight;
}

/* Where the earlier conversation was summarized. Above this line the AI reads only the
   summary, which opens under it; the turns themselves stay on screen as they were said.
   While it is being written it says so. */
function summaryRow(turn){
  const row = document.createElement("details");
  row.className = "sum";
  const head = document.createElement("summary");
  head.textContent = turn.live ? "Summarizing earlier messages…" : "Earlier messages summarized";
  row.appendChild(head);
  if(turn.what){
    const md = document.createElement("div");
    md.className = "md";
    md.innerHTML = mdToHtml(turn.what);
    wireLinks("", md, true);
    row.appendChild(md);
  }
  return row;
}

/* A question keeps the lines it was typed in. Enter in the box means a new line, where
   in a document a single newline is only a space, so each line is given the break the
   standard writes as two trailing spaces. What sits inside a code fence is left alone. */
function typed(text){
  let fenced = false;
  return text.split("\n").map((line, i, all) => {
    if(/^\s*(`{3,}|~{3,})/.test(line)){ fenced = !fenced; return line; }
    return fenced || i === all.length - 1 || !line.trim() ? line : line + "  ";
  }).join("\n");
}

/* One turn into its row. Both sides write markdown, so both sides are read as one. The
   same renderer the panel uses escapes the whole of it first, so what arrives from a
   provider reaches the page as letters, the way a document in the folder does. */
function paint(row, turn){
  row.className = `turn ${turn.who === "You" ? "me" : "ai"}`
                + (turn.live ? " live" : "") + (turn.bad ? " bad" : "");
  row.innerHTML = "";
  /* When I asked, in the corner the again button takes when pointed at. */
  if(turn.who === "You" && turn.at){
    const at = document.createElement("span");
    at.className = "at";
    at.textContent = clockOf(turn.at);
    row.appendChild(at);
  }
  if(turn.steps?.length){
    const steps = document.createElement("div");
    steps.className = "steps";
    turn.steps.forEach(s => {
      steps.appendChild(stepLine(row, turn, s));
      if(s.open && s.out !== undefined){
        const out = document.createElement("pre");
        out.className = "out";
        out.textContent = s.out || (s.state === "run" ? "Nothing printed yet." : "Nothing printed.");
        steps.appendChild(out);
        if(s.state === "run") requestAnimationFrame(() => { out.scrollTop = out.scrollHeight; });
      }
    });
    row.appendChild(steps);
  }
  const what = document.createElement("div");
  what.className = "md";
  what.innerHTML = mdToHtml(turn.who === "You" ? typed(turn.what) : turn.what);
  /* A link here is read from the picked folder, not from one project inside it: the
     AI is given the whole folder to talk about, and that is how the paths on this
     screen are written. */
  wireLinks("", what, true);
  /* Buttons only once the answer is whole: a block still arriving is half a command. */
  if(!turn.live) wireTools(what);
  row.appendChild(what);
  if(turn.files?.length){
    const files = document.createElement("div");
    files.className = "files";
    turn.files.forEach(f => { files.appendChild(chip(f.name)); });
    row.appendChild(files);
  }
  const under = [turn.who !== "You" && turn.at && !turn.live ? clockOf(turn.at) : "", turn.note, turn.model,
               used(turn.used)].filter(Boolean).join(" · ");
  if(under){
    const line = document.createElement("div");
    line.className = "under";
    line.textContent = under;
    row.appendChild(line);
  }
}

/* One thing the AI did. A command's line says how long it has run and, while it runs,
   offers to stop it alone; pressed, the line opens on what the command printed — the
   same words the AI is given. */
function stepLine(row, turn, s){
  const line = document.createElement("div");
  line.className = `step ${s.state}` + (s.out !== undefined ? " has" : "");
  /* A line that opens is pressed on its words, which are a button so the keys reach it.
     The press goes on up to the line. */
  const opens = s.tool !== "ask_person" && !(s.state === "ask" && turn.live)
    && (s.out !== undefined || (s.path && s.state === "ok"));
  const what = document.createElement(opens ? "button" : "span");
  what.className = opens ? "what bare" : "what";
  if(opens) what.type = "button";
  if(opens && s.out !== undefined) what.setAttribute("aria-expanded", !!s.open);
  what.textContent = s.what;
  what.title = s.what;
  line.appendChild(what);
  /* A question the AI put to the person. It is answered in the sheet that rises in place
     of the box; the line keeps the question and, once answered, the answer. */
  if(s.tool === "ask_person"){
    line.classList.add("quest");
    what.title = "";
    marked(what, s.what);
    if(s.answer){
      const under = document.createElement("div");
      under.className = "picks";
      marked(under, `→ ${s.answer}`);
      line.appendChild(under);
    }
    return line;
  }
  /* A command that waits for a yes. Run lets it go; the other leaves it unrun, and the
     AI is told so. */
  if(s.state === "ask" && turn.live){
    [["Run", true], ["Don't run", false]].forEach(b => {
      const go = document.createElement("button");
      go.type = "button";
      go.className = "allow" + (b[1] ? " yes" : "");
      go.textContent = b[0];
      go.onclick = e => {
        e.stopPropagation();
        invoke("ai_reply", { id: NOW, n: s.n, said: b[1] ? "yes" : null }).catch(() => {});
        if(b[1]){
          s.state = "run";
          s.t0 = Date.now();
        } else {
          s.state = "fail";
          s.what = `not run: ${s.what.replace(/^run /, "")}`;
          delete s.out;
        }
        ticking();
        paint(row, turn);
      };
      line.appendChild(go);
    });
    return line;
  }
  if(s.tool === "run_command"){
    const t = document.createElement("span");
    t.className = "time";
    t.textContent = `${s.state === "run" ? Math.round((Date.now() - s.t0) / 1000) : s.secs || 0}s`;
    if(s.state === "run") t.setAttribute("data-t0", s.t0);
    line.appendChild(t);
    if(s.state === "run" && turn.live){
      const cut = document.createElement("button");
      cut.type = "button";
      cut.className = "cut";
      cut.setAttribute("aria-label", "Stop this command");
      cut.title = "Stop this command";
      cut.innerHTML = icon("square");
      cut.onclick = e => {
        e.stopPropagation();
        invoke("ai_cut", { id: NOW, n: s.n }).catch(() => {});
      };
      line.appendChild(cut);
    }
  }
  if(s.out !== undefined){
    line.onclick = () => {
      s.open = !s.open;
      paint(row, turn);
    };
  }
  /* A file the AI wrote or changed opens from its line: a document beside the talk,
     anything else in the `File` tab. The AI writes only text, so there is always
     something to show. */
  if(s.path && s.state === "ok"){
    line.classList.add("has");
    line.onclick = () => { openChanged(s.path); };
  }
  return line;
}

/* A document opens in the right panel; the project on the left stays as it is, or the
   conversation would follow it away. A new document may not be listed yet: the folder
   is looked at again every few seconds, so it is waited for once. A file that is no
   document, or one that never turns up in a project, is shown as it is. */
function openChanged(path){
  if(!/\.md$/i.test(path)) return openInFile(path);
  if(openPath(path, null, true)) return;
  setTimeout(() => { if(!openPath(path, null, true)) openInFile(path); }, 3500);
}

/* What an answer cost, from the provider's own count. Words read from the cache cost a
   small part of the rest, so they are told apart. */
function used(u){
  if(!u) return "";
  const parts = [];
  function add(n, what){ if(n) parts.push(`${what} ${n.toLocaleString()}`); }
  add(u.input, "in");
  add(u.written, "cache write");
  add(u.cached, "cached");
  add(u.output, "out");
  return parts.join(" · ");
}

/* While an answer arrives only its own row is drawn again, at most once a frame — the
   rest of the talk keeps its place and anything selected in it stays selected. A long
   answer costs more to draw each time, so the next drawing waits twice as long as the
   last one took: the page stays free for scrolling and typing however long it grows. */
let queued = false, rest = 0;
function soon(){
  if(queued) return;
  queued = true;
  setTimeout(() => { requestAnimationFrame(() => {
    queued = false;
    const box = $("said");
    const row = box.lastElementChild;
    const turn = TALK.at(-1);
    if(!row || !turn) return;
    const began = performance.now();
    /* Follow the answer down only if the reader was already at the bottom. */
    const atEnd = box.scrollHeight - box.scrollTop - box.clientHeight < 30;
    paint(row, turn);
    if(atEnd) box.scrollTop = box.scrollHeight;
    rest = (performance.now() - began) * 2;
  }); }, rest);
}

/* Whether a question is long is asked of the page, not counted in characters: a short
   line of a wide table is tall, and a long sentence in a wide pane is one line. Every
   question is folded first, then all are read, then the short ones are let out: reading
   one between changes to the others would lay the page out once per question. */
let unmeasured = [];

function foldLong(rows){
  if(!rows.length) return;
  /* A pane out of sight reads every height as nothing, and every question would pass
     for a short one. They are measured once it is on screen. */
  if(!$("said").getClientRects().length){ unmeasured = unmeasured.concat(rows); return; }
  rows.forEach(r => { r[0].classList.add("fold"); });
  const long = rows.map(r => {
    const what = r[0].querySelector(".md");
    return what.scrollHeight > what.clientHeight + 1;
  });
  rows.forEach((r, i) => {
    if(long[i]) foldable(r[0], r[1]);
    else r[0].classList.remove("fold");
  });
}

/* A long question opens and closes with a press on it. */
function foldable(row, turn){
  row.classList.add("long");
  const hint = document.createElement("button");
  hint.type = "button";
  hint.className = "hint bare";
  row.appendChild(hint);
  function wear(){
    row.classList.toggle("fold", !turn.open);
    hint.setAttribute("aria-expanded", !!turn.open);
    hint.innerHTML = `<span>${turn.open ? "Collapse" : "Expand"}</span>`
                   + icon(turn.open ? "chevup" : "chevdown");
  }
  function flip(){ turn.open = !turn.open; wear(); }
  wear();
  hint.onclick = flip;
  row.addEventListener("click", e => {
    /* Selecting words to copy is not a press, and a link or button inside keeps its own. */
    if(String(window.getSelection()).trim()) return;
    if(e.target.closest("a, button")) return;
    flip();
  });
}

/* The pane coming into sight is when the questions drawn out of it are measured, and
   when the end of the conversation is brought into view, as drawing it would have. */
new ResizeObserver(() => {
  if(!unmeasured.length || !$("said").getClientRects().length) return;
  const rows = unmeasured;
  unmeasured = [];
  foldLong(rows);
  $("said").scrollTop = $("said").scrollHeight;
}).observe($("said"));

/* Each question can take the conversation back to just before it was asked: it and
   everything after go, and it returns to the box to be asked again, changed or not.
   Only the conversation goes back — a file the AI already changed stays changed. */
function again(row, i){
  const b = document.createElement("button");
  b.type = "button";
  b.className = "again";
  b.setAttribute("aria-label", "Ask again from here");
  b.title = "Ask again from here";
  b.innerHTML = icon("undo");
  b.addEventListener("click", e => {
    e.stopPropagation();
    rewind(i);
  });
  row.appendChild(b);
}

function rewind(i){
  if(NOW || !TALK[i]) return;
  const asked = TALK[i].what;
  setPend((TALK[i].files || []).concat(PEND));
  TALK.splice(i);
  drawTalk();
  keep();
  const box = $("asking");
  box.value = asked;
  box.focus();
}

/* While an answer arrives the send button stops it — until something is written or
   attached; then it sends, and what is sent waits for the answer to read it. */
function written(){ return !!$("asking").value.trim() || PEND.length > 0; }
function stopping(){ return !!NOW && !written(); }
function wearSend(){
  const b = $("asksend");
  const stop = stopping();
  wearQuestion();
  b.classList.toggle("stop", stop);
  b.innerHTML = icon(stop ? "square" : "arrowup");
  b.setAttribute("aria-label", stop ? "Stop" : "Send");
  b.title = stop ? "Stop" : "Send";
  wearPick();
}

/* Locked while an answer arrives, and when there is nothing to pick. */
function wearPick(){
  $("aiuse").disabled = !!NOW || !$("aiuse").options.length;
}

/* Which connection and model the next question goes to, under the box where it is
   asked. The list names both, since two connections may hold the same model under
   different keys; the one picked shows by its model alone, without the path some
   providers put in front of the name. A choice here is kept, so the next start asks
   the same one. */
function wearUse(){
  const pick = $("aiuse");
  pick.innerHTML = "";
  const face = document.createElement("button");
  face.appendChild(document.createElement("selectedcontent"));
  pick.appendChild(face);
  PREFS.links.forEach(l => {
    l.models.forEach(m => {
      const o = document.createElement("option");
      o.value = JSON.stringify([l.id, m]);
      const conn = document.createElement("span");
      conn.className = "conn";
      conn.textContent = `${l.name} · `;
      const model = document.createElement("span");
      model.className = "model";
      model.textContent = m;
      const short = document.createElement("span");
      short.className = "short";
      short.textContent = m.split("/").pop();
      o.append(conn, model, short);
      o.selected = l.id === PREFS.link && m === PREFS.model;
      pick.appendChild(o);
    });
  });
  wearPick();
}
$("aiuse").onchange = () => {
  const two = JSON.parse($("aiuse").value);
  PREFS.link = two[0];
  PREFS.model = two[1];
  wearUse();
  keepPrefs().catch(() => {});
};

/* The conversation as the provider wants it: turns that alternate, starting with the
   person. An exchange whose answer never came is left out whole — the question with it,
   or it would ride along on the next one and be answered twice, or asked twice. Any
   two neighbours of one side that remain are joined. */
function conversation(upto = TALK.length){
  const out = [];
  /* Past a summary, the turns before it are read as it. */
  const from = TALK.findLastIndex((t, i) => i < upto && t.who === "Summary" && !t.live && t.what);
  TALK.slice(0, upto).forEach((t, i) => {
    if(i < from || (t.who === "Summary" && i !== from)) return;
    if(i === from){
      out.push({ role: "user", content: `[Summary of the earlier conversation]\n\n${t.what}`, files: [] });
      return;
    }
    /* An answer stopped before it said a word still did things; it is told what, or it
       would not know it had started. */
    let what = t.what;
    if(!what && t.who !== "You" && t.steps?.length){
      what = `[Steps I took: ${t.steps.map(s => s.what).join("; ")}]`;
    }
    /* What it asked and the answer it got: a pick is said nowhere else, so without this
       the next question would find the choice gone. */
    const told = (t.steps || []).filter(s => s.tool === "ask_person" && s.answer)
      .map(s => `[I asked: ${s.what} — the answer was: ${s.answer}]`);
    if(told.length) what = told.concat(what ? [what] : []).join("\n\n");
    if(t.bad || (!what && !t.files?.length)) return;
    const next = TALK[i + 1];
    /* An answer that failed, or was stopped before it said or did anything, never came. */
    if(t.who === "You" && next && !next.live &&
       (next.bad || (!next.what && !next.steps?.length))) return;
    const role = t.who === "You" ? "user" : "assistant";
    const files = (t.files || []).map(f => f.file);
    const last = out.at(-1);
    if(last && last.role === role){
      last.content = [last.content, what].filter(Boolean).join("\n\n");
      last.files = last.files.concat(files);
    }
    else out.push({ role, content: what, files });
  });
  while(out.length && out[0].role !== "user") out.shift();
  return out;
}

/* What is in the box goes, or waits for the answer being written to read it. */
function sendAsk(){
  const box = $("asking");
  const what = box.value.trim();
  /* Files may go on their own: a picture can be the whole question. */
  if(!what && !PEND.length) return;
  if(NOW){ queueAsk(what); return; }
  const files = PEND;
  setPend([]);
  box.value = "";
  ask(what, files);
}

/* A question joins the conversation and is answered. */
function ask(what, files){
  ensureTalk();
  TALK.push({ who: "You", what, files: files.length ? files : undefined, at: Date.now() });
  answer();
}

/* What waited and was never read goes back to the box, ahead of anything written since. */
function giveBack(){
  if(!WAIT.length) return;
  const back = takeWait(), box = $("asking");
  box.value = [back.what, box.value].filter(Boolean).join("\n\n");
  setPend(back.files.concat(PEND));
}

/* The last question, answered. */
function answer(){
  const talk = conversation();
  const id = String(Date.now());
  setNow(id);
  TALK.push({ who: "Refdex", what: "", live: true, model: PREFS.model });
  drawTalk();
  wearSend();
  /* The answer comes down a channel of this call's own. One left over from an answer
     already stopped still speaks, so it is heard only while it is the one asked now. */
  const onOut = channel(text => {
    if(id !== NOW) return;
    TALK.at(-1).what += text;
    soon();
  });
  invoke("ai_send", { id, project: CUR.project, talkId: CUR.id, link: PREFS.link,
                      model: PREFS.model, talk, onOut }).catch(e => {
    ended({ id, stop: "error", error: String(e) });
  });
}

const STOPS = {
  stopped: "Stopped.",
  max_tokens: "Cut off at the length limit.",
  refusal: "The model declined to answer.",
  rounds: "Stopped after the most steps one answer may take."
};

function ended(p){
  if(p.id !== NOW) return;
  if(SUMMING && p.id === SUMMING.id){ summed(p); return; }
  setNow(null);
  const turn = TALK.at(-1);
  turn.live = false;
  turn.at = Date.now();
  (turn.steps || []).forEach(s => {
    if(s.state !== "run" && s.state !== "ask") return;
    s.state = "fail";
    s.secs = Math.round((Date.now() - s.t0) / 1000);
  });
  ticking();
  if(p.error){
    turn.bad = !turn.what && !turn.steps;
    turn.note = p.error;
    if(p.stop === "too_long" && squeeze()){ keep(); return; }
  } else {
    turn.note = STOPS[p.stop] || "";
    if(p.used && (p.used.input || p.used.output)) turn.used = p.used;
  }
  soon();
  /* Stopped to say something now: what waited goes at once, as the next question, and a
     draft still in the box stays in it. Read already, it has gone; nothing more is sent. */
  if(nowAsked() && WAIT.length){
    const sent = takeWait();
    keep();
    ask(sent.what, sent.files);
    return;
  }
  giveBack();
  wearSend();
  keep();
  /* The project may have been changed while the answer was arriving. */
  syncTalk();
}

/* ---------------------------------------------------------------- when it is too long */

/* Every question sends the whole conversation again, and nothing says ahead how much a
   model reads. So the provider is asked, and when it refuses the conversation as too
   long, the earlier part is summarized and the question goes again. Partway through an
   answer the backend first clears what the tools brought in. */

/* Everything before the last question is written down short, in its place, and then the
   question is answered, even if the summary failed: the provider says so if it is
   still too long. With nothing older to put down it does nothing. */
let SUMMING = null;
function summarize(){
  const last = TALK.findLastIndex(t => t.who === "Summary" && !t.live);
  const at = TALK.findLastIndex(t => t.who === "You" && !t.queued);
  if(at <= last + 1) return false;
  const id = `s${Date.now()}`;
  const turn = { who: "Summary", what: "", live: true };
  TALK.splice(at, 0, turn);
  const talk = conversation(at);
  SUMMING = { id, turn };
  setNow(id);
  drawTalk();
  wearSend();
  const onOut = channel(text => { if(id === NOW) turn.what += text; });
  invoke("ai_send", { id, project: CUR.project, talkId: CUR.id, link: PREFS.link,
                      model: PREFS.model, talk, onOut, summarize: true }).catch(e => {
    ended({ id, stop: "error", error: String(e) });
  });
  return true;
}

function summed(p){
  const { turn } = SUMMING;
  SUMMING = null;
  setNow(null);
  turn.live = false;
  turn.at = Date.now();
  if(p.error || p.stop !== "end_turn" || !turn.what.trim()) TALK.splice(TALK.indexOf(turn), 1);
  /* What was written meanwhile was meant for the answer, which has not begun. */
  giveBack();
  if(p.stop === "stopped"){
    TALK.push({ who: "Refdex", what: "", at: Date.now(), note: STOPS.stopped });
    drawTalk();
    wearSend();
    keep();
    return;
  }
  keep();
  answer();
}

/* Refused as too long before it did anything: everything before the question is
   summarized and the question goes again, once. */
function squeeze(){
  const q = TALK.findLastIndex(t => t.who === "You");
  const failed = TALK.at(-1);
  if(q !== TALK.length - 2 || TALK[q].squeezed || failed.what || failed.steps?.length) return false;
  TALK.pop();
  TALK[q].squeezed = true;
  if(summarize()) return true;
  TALK.push(failed);
  return false;
}

/* What the model is doing in the folder, told as it starts and again as it ends: one
   line per call, changed in place from running to done or failed. */
listen("ai-tool", p => {
  if(p.id !== NOW) return;
  const turn = TALK.at(-1);
  const steps = turn.steps ??= [];
  let had = steps.find(s => s.n === p.n);
  /* What a command prints, as it prints it. Only the end is kept on screen; the whole
     of what the AI was given replaces it when the command ends. */
  if(p.state === "out"){
    if(had) had.out = ((had.out || "") + p.what).slice(-20000);
    soon();
    return;
  }
  if(!had){
    had = { n: p.n, tool: p.tool, t0: Date.now() };
    if(p.tool === "run_command") had.out = "";
    steps.push(had);
  }
  had.what = p.what;
  had.state = p.state;
  if(p.out !== undefined) had.out = p.out;
  if(p.path) had.path = p.path;
  if(p.state !== "run") had.secs = Math.round((Date.now() - had.t0) / 1000);
  ticking();
  soon();
});

/* A running command's time is counted on screen, once a second, only while one runs.
   Only the times change: drawing the whole answer again would take back what is
   selected in it every second. */
let TICK = null;
function tick(){
  $("said").querySelectorAll(".time[data-t0]").forEach(t => {
    t.textContent = `${Math.round((Date.now() - t.getAttribute("data-t0")) / 1000)}s`;
  });
}
function ticking(){
  const turn = TALK.at(-1);
  const on = !!NOW && turn && (turn.steps || []).some(s => s.state === "run" && s.tool === "run_command");
  if(on && !TICK) TICK = setInterval(tick, 1000);
  if(!on && TICK){ clearInterval(TICK); TICK = null; }
}
listen("ai-end", ended);

/* What the tab's other files change, and the settings, are told; this draws them. */
hear("talk", drawTalk);
hear("turn", soon);
hear("box", wearSend);
hear("prefs", wearUse);
hear("tab", t => { if(t.name === "ai") $("asking").focus(); });

/* A command the AI wants to run, held until the person says yes. */
listen("ai-ask", p => {
  if(p.id !== NOW) return;
  const turn = TALK.at(-1);
  const steps = turn.steps ??= [];
  steps.push({ n: p.n, tool: "run_command", what: "run `" + p.command + "`", state: "ask",
               t0: Date.now(), out: "" });
  soon();
});
wearSend();

$("ask").addEventListener("submit", e => {
  e.preventDefault();
  if(stopping()) invoke("ai_stop").catch(() => {});
  else sendAsk();
});

$("asking").addEventListener("input", () => { mentions(); wearSend(); });
$("asking").addEventListener("click", mentions);
$("asking").addEventListener("blur", () => { closeMention(); });

/* Enter sends, Shift+Enter makes a line. The same hands that write a document here
   expect that, and the box is a textarea only so a long question can be read back.
   Enter never stops an answer: that is the button's, so a hurried key cannot end one. */
$("asking").addEventListener("keydown", e => {
  if(mentionKey(e)) return;
  /* Ctrl+Enter while an answer works: what is written, and what waited, goes now. */
  if(e.key === "Enter" && (e.ctrlKey || e.metaKey) && NOW){
    e.preventDefault();
    if(written()) sendAsk();
    sendNow();
    return;
  }
  if(e.key === "Enter" && !e.shiftKey){
    e.preventDefault();
    sendAsk();
  }
});
