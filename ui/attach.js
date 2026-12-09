/* What goes with a question besides its words: files attached by the button, by a
   drop or by a pasted picture, and documents named with `@`. */

import { invoke, listen } from "./bridge.js";
import { icon } from "./icons.js";
import { $, S, tell } from "./state.js";
import { CUR, TALK, VIEW, ensureTalk } from "./talk.js";

/* ---------------------------------------------------------------- naming a file */

/* `@` and the start of a name offers the folder's documents that match, from the list
   the screen already holds. Picked, the path goes into the question as words: the AI
   reads the file itself if it needs to, so nothing is attached. Paths are written from
   the picked folder, the way the AI's own file tools take them. */
let MENTION = { from: -1, to: -1, hits: [], pick: 0 };
const MOST_HITS = 8;

export function mentions(){
  const box = $("asking");
  const upto = box.value.slice(0, box.selectionStart);
  const m = upto.match(/(^|\s)@([^\s@`]*)$/);
  if(!m){ closeMention(); return; }
  const word = m[2].toLowerCase();
  const all = S.projects.flatMap(p => p.docs.map(d => d.path));
  function rank(path){
    const name = path.split("/").pop().toLowerCase();
    return name.startsWith(word) ? 0 : name.indexOf(word) > 0 ? 1 : 2;
  }
  const hits = all.filter(p => p.toLowerCase().includes(word))
    .sort((a, b) => rank(a) - rank(b) || a.length - b.length || a.localeCompare(b))
    .slice(0, MOST_HITS);
  MENTION = { from: upto.length - m[2].length - 1, to: box.selectionStart, hits, pick: 0 };
  drawMention();
}

function drawMention(){
  const ul = $("atlist");
  ul.innerHTML = "";
  MENTION.hits.forEach((path, i) => {
    const li = document.createElement("li");
    li.className = "cmd" + (i === MENTION.pick ? " pick" : "");
    li.id = `at${i}`;
    li.setAttribute("role", "option");
    li.setAttribute("aria-selected", i === MENTION.pick);
    const cut = path.lastIndexOf("/");
    const name = document.createElement("span");
    name.className = "what";
    name.textContent = path.slice(cut + 1);
    const where = document.createElement("span");
    where.className = "where";
    where.textContent = cut > 0 ? path.slice(0, cut) : "";
    li.appendChild(name);
    li.appendChild(where);
    /* Taken before the box loses its focus, or the list would close under the press. */
    li.onmousedown = e => { e.preventDefault(); choose(i); };
    ul.appendChild(li);
  });
  /* A manual popover: the focus stays in the box, which opens and closes it, and the box
     names the marked row to whoever reads the screen aloud. */
  ul.togglePopover(MENTION.hits.length > 0);
  if(MENTION.hits.length) $("asking").setAttribute("aria-activedescendant", `at${MENTION.pick}`);
  else $("asking").removeAttribute("aria-activedescendant");
}

export function closeMention(){
  if(!MENTION.hits.length) return;
  MENTION.hits = [];
  drawMention();
}

/* A path with a space in it is quoted, so where it ends is not a guess. */
function choose(i){
  const box = $("asking");
  const path = MENTION.hits[i];
  const said = "@" + (/\s/.test(path) ? "`" + path + "`" : path) + " ";
  box.value = box.value.slice(0, MENTION.from) + said + box.value.slice(MENTION.to);
  const at = MENTION.from + said.length;
  box.setSelectionRange(at, at);
  closeMention();
  box.focus();
}

/* While the list is open the arrows move in it, Enter and Tab take the one marked, and
   Escape closes it — none of them reach the box. */
export function mentionKey(e){
  if(!MENTION.hits.length) return false;
  const n = MENTION.hits.length;
  if(e.key === "ArrowDown"){ MENTION.pick = (MENTION.pick + 1) % n; drawMention(); }
  else if(e.key === "ArrowUp"){ MENTION.pick = (MENTION.pick + n - 1) % n; drawMention(); }
  else if(e.key === "Enter" || e.key === "Tab"){ choose(MENTION.pick); }
  else if(e.key === "Escape"){ closeMention(); }
  else return false;
  e.preventDefault();
  e.stopPropagation();
  return true;
}

/* ---------------------------------------------------------------- attaching */

/* Files waiting for the next question. Each is copied beside the conversation the
   moment it is attached, so what goes is what was attached, even if the file changes. */
export let PEND = [];

/* The files waiting are these now. A copy of the list, so taking one off here never
   changes a turn that was sent with them. */
export function setPend(files){
  PEND = files.slice();
  drawPend();
}

export function chip(name, off){
  const c = document.createElement("span");
  c.className = "chip";
  const n = document.createElement("span");
  n.textContent = name;
  c.title = name;
  c.appendChild(n);
  if(off){
    const x = document.createElement("button");
    x.type = "button";
    x.setAttribute("aria-label", `Remove ${name}`);
    x.title = `Remove ${name}`;
    x.innerHTML = icon("x");
    x.onclick = off;
    c.appendChild(x);
  }
  return c;
}

function drawPend(said){
  const box = $("askfiles");
  box.innerHTML = "";
  PEND.forEach((f, i) => {
    box.appendChild(chip(f.name, () => {
      PEND.splice(i, 1);
      drawPend();
      tell("box");
      invoke("attach_drop", { project: CUR.project, talk: CUR.id, file: f.file }).catch(() => {});
    }));
  });
  if(said){
    const bad = chip(said, () => { drawPend(); });
    bad.classList.add("bad");
    box.appendChild(bad);
  }
  box.hidden = !box.childElementCount;
}

/* Leaving a conversation lets go of what was never sent. One rewound to nothing goes
   whole, as it would have without files waiting. */
export function dropPend(){
  if(!PEND.length) return;
  if(!TALK.length && CUR.id){
    invoke("talk_delete", { project: CUR.project, id: CUR.id }).catch(() => {});
  } else PEND.forEach(f => {
    invoke("attach_drop", { project: CUR.project, talk: CUR.id, file: f.file }).catch(() => {});
  });
  setPend([]);
}

/* A path from the system's window or a drop, or the bytes of a pasted picture. One that
   cannot go says why, in the row of files, and the rest still go. */
function attach(name, path, data){
  ensureTalk();
  return invoke("attach", { project: CUR.project, talk: CUR.id, name,
                            path: path || null, data: data || null })
    .then(f => { PEND.push(f); drawPend(); tell("box"); })
    .catch(e => { drawPend(String(e)); });
}

function baseName(p){ return p.split(/[\\/]/).pop(); }

/* One after another, in the order given. */
async function attachPaths(paths){
  for(const p of paths) await attach(baseName(p), p);
}

$("aifile").innerHTML = icon("paperclip");
$("aifile").onclick = () => {
  invoke("pick_files").then(attachPaths).then(() => { $("asking").focus(); });
};

/* A picture on the clipboard goes as a file; text pastes as text, as it always did. */
$("asking").addEventListener("paste", e => {
  const pics = [...e.clipboardData.files].filter(f => /^image\//.test(f.type));
  if(!pics.length) return;
  e.preventDefault();
  pics.forEach(f => {
    f.bytes().then(b => { attach(f.name || "pasted.png", null, b.toBase64()); });
  });
});

/* Files dropped on the window come here when the AI tab is the one showing. The window
   takes drops itself and hands over paths, so a file is read from where it lies. */
listen("tauri://drag-drop", p => {
  if($("ai").hidden || VIEW !== "said" || !p?.paths?.length) return;
  attachPaths(p.paths);
});
