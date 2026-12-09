/* The conversations each project keeps, under the box: saving one after every answer,
   opening one, the menu with the last few, the whole list, its name, and the memory
   the project keeps beside them. */

import { PEND, dropPend, setPend } from "./attach.js";
import { invoke } from "./bridge.js";
import { icon } from "./icons.js";
import { $, hear, tell } from "./state.js";
import { CUR, NOW, TALK, VIEW, clockOf, dayOf, here, newId, setCur, setTalk, setView } from "./talk.js";

/* ---------------------------------------------------------------- keeping it */

export function titleOf(){
  if(CUR.title) return CUR.title;
  const first = TALK.find(t => t.who === "You");
  if(!first) return "";
  const line = first.what.split("\n")[0].trim()
          || (first.files?.length ? first.files[0].name : "");
  return line.length > 60 ? line.slice(0, 59) + "…" : line;
}

/* Kept after every answer, every rewind, and before a new one is begun. A conversation
   rewound to nothing is let go. */
export function keep(){
  if(CUR.project === null) return;
  const turns = TALK.filter(t => !t.live).map(t => {
    /* A step is kept as it ended; whether it was unfolded is how it was being read. */
    const steps = t.steps && t.steps.map(s => ({
      n: s.n, tool: s.tool, what: s.what, state: s.state, out: s.out, secs: s.secs,
      path: s.path, answer: s.answer
    }));
    return { who: t.who, what: t.what, files: t.files, model: t.model, steps, used: t.used,
             note: t.note, bad: t.bad, queued: t.queued, at: t.at };
  });
  if(!turns.length){
    CUR.title = null;
    /* Rewound to the start with its files back in the box: the record goes, the files
       stay, and the conversation keeps its name for when it is asked again. */
    if(PEND.length){
      if(CUR.id) invoke("talk_delete", { project: CUR.project, id: CUR.id, keepFiles: true }).catch(() => {});
      return;
    }
    if(CUR.id) invoke("talk_delete", { project: CUR.project, id: CUR.id }).catch(() => {});
    CUR.id = null;
    return;
  }
  if(!CUR.id) CUR.id = newId();
  invoke("talk_save", {
    project: CUR.project,
    talk: { id: CUR.id, title: titleOf(), turns }
  }).then(() => { $("unsaved").hidden = true; }, unsaved);
}

/* A conversation that could not be written says so where the next question is typed,
   until one is written again. Otherwise it is lost with no sign. */
function unsaved(e){
  const note = $("unsaved");
  note.textContent = `This conversation could not be saved: ${e}`;
  note.hidden = false;
}

async function openTalk(project, id){
  const talk = await invoke("talk_load", { project, id });
  /* An answer begun meanwhile keeps its own conversation, and so does a file attached
     meanwhile: its copy is kept under the conversation it was attached to. */
  if(CUR.project !== project || NOW || PEND.length) return;
  setTalk(talk.turns);
  CUR.id = talk.id;
  CUR.title = talk.title || null;
  tell("talk");
}

/* The conversation follows the project being read, the way the terminal does: picking
   another project brings back the last conversation held there. Not while an answer
   is arriving — that one finishes in the conversation it was asked in. */
/* What each project was in the middle of writing, while another one is in front. */
const DRAFTS = {};

export function syncTalk(){
  const project = here();
  if(NOW || project === CUR.project) return;
  /* What was being written, files and all, belongs to the project it was written in.
     It is set aside there and comes back with its conversation, or it would be sent to
     another project's conversation, and its files deleted. Only while the app is open. */
  const box = $("asking");
  if(CUR.project !== null && (box.value.trim() || PEND.length)){
    DRAFTS[CUR.project] = { text: box.value, pend: PEND, id: CUR.id,
                               title: CUR.title, talked: TALK.length > 0 };
  }
  const back = DRAFTS[project];
  delete DRAFTS[project];
  setPend([]);
  box.value = back ? back.text : "";
  setCur(project);
  setTalk([]);
  show("said");
  tell("talk");
  if(back){
    const again = () => {
      if(CUR.project !== project) return;
      setPend(back.pend);
      tell("box");
    };
    if(back.talked){
      openTalk(project, back.id).then(again, again);
    } else {
      CUR.id = back.id;
      CUR.title = back.title;
      again();
    }
    return;
  }
  invoke("talk_list", { project }).then(list => {
    if(CUR.project === project && list.length) return openTalk(project, list[0].id);
  }).catch(() => {});
}

/* A fresh conversation. The whole conversation is sent again with every question, so
   starting over is what keeps a long session from growing what each answer costs. */
function freshTalk(){
  if(NOW) return;
  dropPend();
  CUR.id = null;
  CUR.title = null;
  setTalk([]);
  show("said");
  tell("talk");
  $("asking").focus();
}

/* ---------------------------------------------------------------- the two views */

/* The pane shows the talk, the list of conversations, or the memory — one at a time. */
function show(view){
  setView(view);
  naming(false);
  $("said").hidden = view !== "said";
  $("ask").hidden = view !== "said";
  $("aiback").hidden = view === "said";
  $("talks").hidden = view !== "talks";
  $("mind").hidden = view !== "mind";
  if(view === "said") $("aititle").textContent = titleOf() || "New conversation";
  if(view === "talks") $("aititle").textContent = "Conversations";
  if(view === "mind") $("aititle").textContent = "Memory";
  wearName();
}

/* Renaming is offered only for a conversation that is there to be named. */
export function wearName(){
  menuItem("rename").disabled = VIEW !== "said" || !TALK.some(t => !t.live);
  menuItem("new").disabled = !!NOW;
}

function menuItem(name){ return $("aimenu").querySelector(`[data-do="${name}"]`); }

/* The conversations, opened upward from under the box: the last few are right there to
   go back to or let go of, and the whole list is one step further. The button opens it
   as a popover; it is filled each time it opens, and again after a row is let go. */
const RECENT = 6;
function fillMenu(){
  wearName();
  const project = here();
  const ul = $("airecent");
  ul.innerHTML = "";
  invoke("talk_list", { project }).then(list => {
    talkRows(ul, list.slice(0, RECENT), project, fillMenu);
    menuItem("talks").textContent = "All conversations" + (list.length ? ` (${list.length})` : "");
  }).catch(e => { ul.textContent = String(e); });
}

/* The name turns into a box in place; Enter keeps it, Escape leaves it as it was, and
   leaving it empty goes back to the first line of the first question. */
function naming(on){
  const box = $("ainame");
  if(!on){
    box.hidden = true;
    $("aititle").hidden = false;
    return;
  }
  box.value = titleOf();
  $("aititle").hidden = true;
  box.hidden = false;
  box.focus();
  box.select();
}

function rename(){
  const name = $("ainame").value.trim();
  CUR.title = name || null;
  naming(false);
  $("aititle").textContent = titleOf() || "New conversation";
  wearName();
  keep();
}

/* The year is left off while it is this year's. */
function when(ms){
  let day = dayOf(ms);
  if(day.slice(0, 4) === String(new Date().getFullYear())) day = day.slice(5);
  return `${day} ${clockOf(ms)}`;
}

/* When a conversation began is in its name. */
function begun(id){
  return new Date(+id.slice(0, 4), +id.slice(4, 6) - 1, +id.slice(6, 8),
                  +id.slice(9, 11), +id.slice(11, 13), +id.slice(13, 15)).getTime();
}

function listTalks(){
  const project = here();
  const ul = $("talklist");
  ul.innerHTML = "";
  invoke("talk_list", { project }).then(list => {
    talkRows(ul, list, project, listTalks);
  }).catch(e => { ul.textContent = String(e); });
}

/* One row per kept conversation, the same in the menu and in the whole list: open it,
   see when it was last used and how long it is, or let it go. */
function talkRows(ul, list, project, again){
  if(!list.length){
    const none = document.createElement("li");
    none.className = "empty";
    none.textContent = "No conversations kept in this project yet.";
    ul.appendChild(none);
    return;
  }
  list.forEach(t => {
    const li = document.createElement("li");
    li.className = "cmd" + (t.id === CUR.id && project === CUR.project ? " on" : "");
    const what = document.createElement("button");
    what.type = "button";
    what.className = "what bare";
    what.textContent = t.title || "(untitled)";
    what.onclick = () => {
      if(NOW) return;
      dropPend();
      setCur(project);
      setTalk([]);
      tell("talk");
      $("aimenu").hidePopover();
      openTalk(project, t.id).then(() => { show("said"); });
    };
    const where = document.createElement("span");
    where.className = "where";
    where.textContent = when(t.at * 1000);
    where.title = `Started ${when(begun(t.id))}, last used ${when(t.at * 1000)}, `
                + t.turns + (t.turns === 1 ? " message" : " messages");
    const gone = document.createElement("button");
    gone.type = "button";
    gone.className = "aside";
    gone.setAttribute("aria-label", "Delete this conversation");
    gone.title = "Delete this conversation";
    gone.innerHTML = icon("x");
    gone.onclick = e => {
      e.stopPropagation();
      const shown = CUR.project === project && CUR.id === t.id;
      if(shown && NOW){ gone.title = "Wait for the answer to end"; return; }
      invoke("talk_delete", { project, id: t.id }).then(() => {
        if(shown) forget();
        again();
      });
    };
    li.appendChild(what);
    li.appendChild(where);
    li.appendChild(gone);
    ul.appendChild(li);
  });
}

/* Deleting every conversation asks twice: the first press only says what the second
   will do. */
let armed = null;
function deleteAll(){
  const b = $("talksgone");
  if(!armed){
    b.textContent = "Press again to delete all";
    b.classList.add("warn");
    armed = setTimeout(() => {
      armed = null;
      b.textContent = "Delete all";
      b.classList.remove("warn");
    }, 3000);
    return;
  }
  clearTimeout(armed);
  armed = null;
  b.textContent = "Delete all";
  b.classList.remove("warn");
  const project = here();
  if(NOW && CUR.project === project){ b.textContent = "Wait for the answer to end"; return; }
  invoke("talk_delete", { project, id: null }).then(() => {
    if(CUR.project === project) forget();
    listTalks();
  });
}

/* The conversation on screen was deleted: what was shown of it, and what was waiting to
   go with it, go too — its files went with its folder. */
function forget(){
  CUR.id = null;
  CUR.title = null;
  setTalk([]);
  setPend([]);
  tell("talk");
  tell("box");
}

/* The memory is the person's to read; only the AI changes it. It is sent with every
   question in this project, so what is in it is paid for each time. Shown as written,
   not drawn: a link in it must not take the window anywhere. */
function openMind(){
  $("mindtext").textContent = "";
  $("mindsays").textContent = "";
  invoke("memory_read", { project: here() }).then(text => {
    $("mindtext").textContent = text;
    $("mindsays").textContent = text ? `${text.length.toLocaleString()} characters, sent with every question`
                                     : "Empty. Nothing extra is sent.";
  });
}

/* ---------------------------------------------------------------- wiring */

$("aimenubtn").innerHTML = icon("history");
$("aimenu").addEventListener("beforetoggle", e => {
  if(e.newState === "open") fillMenu();
});
$("aiback").innerHTML = icon("back");
$("aiback").onclick = () => { show("said"); };
$("aimenu").onclick = e => {
  const b = e.target.closest("button[data-do]");
  if(!b || b.disabled) return;
  $("aimenu").hidePopover();
  const what = b.getAttribute("data-do");
  if(what === "new") freshTalk();
  if(what === "rename"){ show("said"); naming(true); }
  if(what === "talks"){ show("talks"); listTalks(); }
  if(what === "mind"){ show("mind"); openMind(); }
};
$("ainame").addEventListener("keydown", e => {
  if(e.key === "Enter"){ e.preventDefault(); rename(); }
  if(e.key === "Escape"){ e.preventDefault(); naming(false); wearName(); }
});
$("ainame").addEventListener("blur", () => { if(!$("ainame").hidden) rename(); });
$("talksnew").onclick = () => { freshTalk(); };
$("talksgone").onclick = deleteAll;

/* The conversation follows the project being read. A refresh of the same one is not a
   move, and leaves it as it is. */
hear("project", p => { if(!p.same) syncTalk(); });
