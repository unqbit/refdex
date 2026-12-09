/* `COMMANDS` — the shell blocks of every document in the project, each a row that runs,
   runs on its own, or copies. */

import { SHELL, copyButton, openDoc, sendButton } from "./doc.js";
import { goHeading } from "./history.js";
import { icon } from "./icons.js";
import { mdFences, mdWords } from "./refmark.js";
import { base, textOf } from "./paths.js";
import { $, S, hear } from "./state.js";
import { markRuns, ownKey, runOwn } from "./term.js";

/* The shell blocks of a document, each with the heading it sits under: a block that
   carries buttons in the pane is a row here, and nothing else is. */
function blocksIn(text){
  const out = mdFences(text).filter(f => SHELL[f.lang] && f.body);
  /* Blocks under one heading are the steps of one thing, and the heading alone would
     give them all the same row. Numbered, they read as the order they are written in. */
  const seen = {};
  out.forEach(b => { seen[b.head] = (seen[b.head] || 0) + 1; });
  const at = {};
  out.forEach(b => {
    if(seen[b.head] < 2) return;
    at[b.head] = (at[b.head] || 0) + 1;
    b.step = at[b.head];
  });
  return out;
}

/* A row for one block: what it is, where it is written, and the two buttons the block
   carries in the document. The label is the way to that place — a command about to run
   should be readable next to the words that explain it. */
function commandRow(d, b){
  const li = document.createElement("li");
  li.className = "cmd";
  const what = document.createElement("button");
  what.type = "button";
  what.className = "what bare";
  what.textContent = (b.head ? mdWords(b.head) : b.body.split("\n")[0]) + (b.step ? " · " + b.step : "");
  what.title = b.body;
  what.onclick = () => { openDoc(d).then(() => { if(b.head) goHeading(b.head); }); };
  const where = document.createElement("span");
  where.className = "where";
  where.textContent = base(d.path);
  where.title = d.path;
  /* The command rides on the button, not in a variable the next row overwrites. */
  const key = ownKey(b.body);
  li.setAttribute("data-shell", key);
  /* Which shell a command belongs in is not the writer's to say: the same line wants
     the terminal you have been working in one minute and a shell of its own the next.
     So it is asked at the press, and the document stays plain markdown. */
  const solo = document.createElement("button");
  solo.className = "own";
  solo.innerHTML = icon("play");
  solo.setAttribute("aria-label", "Run in the background");
  solo.onclick = () => { runOwn(b.body); };
  li.append(what, where, sendButton(b.body), solo, copyButton(b.body));
  return li;
}

/* The pane gathers the shell blocks of every document in the project, so a command is
   at hand wherever you are reading and no file has to carry a name this screen knows. */
async function renderCommands(){
  const box = $("dlist"), mine = S.cur;
  box.innerHTML = "<li class=\"empty\">Reading the documents…</li>";
  const texts = await Promise.all(mine.docs.map(d => textOf(d).catch(() => "")));
  /* Another project may have been picked while the documents were being read. */
  if(S.cur !== mine) return;
  box.innerHTML = "";
  mine.docs.forEach((d, k) => {
    blocksIn(texts[k]).forEach(b => { box.appendChild(commandRow(d, b)); });
  });
  if(!box.firstChild){
    box.innerHTML = "<li class=\"empty\">No shell block in this project.</li>";
  }
  /* The rows are new objects; which of them are running is read back from the shells. */
  markRuns();
}

/* A project picked, or the folder read again: the rows are drawn from its documents. */
hear("project", renderCommands);
