/* Messages sent while an answer works: each waits under the box until the answer
   reaches the end of a step, can be taken back until then, or sent at once. */

import { PEND, chip, setPend } from "./attach.js";
import { invoke, listen } from "./bridge.js";
import { icon } from "./icons.js";
import { $, tell } from "./state.js";
import { CUR, NOW, readMidway } from "./talk.js";

/* ---------------------------------------------------------------- waiting to be read */

/* What is waiting, oldest first, and whether the person asked for it to go at once. */
export let WAIT = [];
let SEND_NOW = false;

/* Sending now stops the answer where it is — a command running ends with it — and sends
   what waited straight away. The AI reads the conversation again, its cut-off answer
   included, and picks up from there. */
export function sendNow(){
  if(!NOW || !WAIT.length) return;
  SEND_NOW = true;
  invoke("ai_stop").catch(() => { SEND_NOW = false; });
}

/* Asked once, as the answer ends. */
export function nowAsked(){
  const was = SEND_NOW;
  SEND_NOW = false;
  return was;
}

/* Several waiting messages as one: their words, and their files. */
function joined(list){
  return {
    what: list.map(w => w.what).filter(Boolean).join("\n\n"),
    files: list.flatMap(w => w.files || [])
  };
}

/* Everything that waited, taken out to go back to the box or to be sent. */
export function takeWait(){
  const all = joined(WAIT);
  WAIT = [];
  drawWait();
  return all;
}

/* `aside` is an answer written outside the box: the box and what is attached to it stay
   as they are. */
export function queueAsk(what, aside){
  const files = aside ? [] : PEND;
  const item = { k: Date.now(), what, files: files.length ? files : undefined };
  WAIT.push(item);
  drawWait();
  if(!aside){
    setPend([]);
    $("asking").value = "";
  }
  tell("box");
  /* If the answer ends before it reads this, ended() puts it back in the box. */
  return invoke("ai_wait", { id: NOW, item: { k: item.k, content: what,
                                         files: (item.files || []).map(f => f.file) } })
    .catch(() => {});
}

function drawWait(){
  const box = $("askwait");
  box.innerHTML = "";
  WAIT.forEach(w => {
    const files = (w.files || []).map(f => f.name);
    const said = [w.what, ...files].filter(Boolean).join(" · ");
    const c = chip(said, () => {
      invoke("ai_unwait", { id: NOW, k: w.k }).then(gone => {
        if(!gone) return;
        WAIT.splice(WAIT.indexOf(w), 1);
        drawWait();
        (w.files || []).forEach(f => {
          invoke("attach_drop", { project: CUR.project, talk: CUR.id, file: f.file }).catch(() => {});
        });
      }).catch(() => {});
    });
    c.classList.add("wait");
    c.title = `Waiting for the AI to read it — ${said}`;
    const now = document.createElement("button");
    now.type = "button";
    now.className = "now";
    now.title = "Send now";
    now.setAttribute("aria-label", "Send now");
    now.setAttribute("aria-keyshortcuts", "Control+Enter");
    now.innerHTML = icon("arrowup");
    now.onclick = sendNow;
    c.insertBefore(now, c.lastChild);
    box.appendChild(c);
  });
  box.hidden = !WAIT.length;
}

/* Read: the messages leave the row and stand in the conversation. */
listen("ai-took", p => {
  if(p.id !== NOW) return;
  const took = joined(WAIT.filter(w => p.ks.includes(w.k)));
  WAIT = WAIT.filter(w => !p.ks.includes(w.k));
  drawWait();
  readMidway(took.what, took.files);
  tell("talk");
});
