/* The `HISTORY` tab — commits, the lines they changed, and a document as it
   stood at one of them. */

import { invoke } from "./bridge.js";
import { dead, wire } from "./doc.js";
import { icon } from "./icons.js";
import { mdToHtml, mdWords } from "./refmark.js";
import { base, dirOf } from "./paths.js";
import { listKeys } from "./search.js";
import { $, S, hear, paint, shortPath } from "./state.js";

/* What the History box holds, and the pause before it is searched. */
let FIND = "", TYPING = null;

/* How many changes one ask brings back. A full page means there is likely another. */
const PAGE = 30;

/* The documents keep only what is true now, so what they used to say, and the reason it
   changed, sits in the commit messages and nowhere else. This pane hands that back. The
   version it opens stands beside the one in the document pane, and that is the
   comparison: nothing has to be left to see what came before. */
function histSay(text){
  $("hist").innerHTML = "";
  $("hist").className = "tab";
  const p = document.createElement("p");
  p.className = "empty";
  p.textContent = text;
  $("hist").appendChild(p);
}

const squeeze = s => s.replace(/\s+/g, " ").trim();

/* The heading the change sits under, found in the document on screen. A heading as written
   carries its marks and the drawn one does not, so the written one is read by the same
   parser first. Headings move and get renamed, so an old one may have no place to land. */
export function headingIn(name){
  const want = name ? squeeze(mdWords(name)) : "";
  if(!want) return null;
  for(const el of $("doc").querySelectorAll(".md :is(h1, h2, h3, h4, h5, h6)")){
    if(squeeze(el.textContent) === want) return el;
  }
  return null;
}

/* The heading brought into view and flashed: near the end of a document there is nothing
   left to scroll, so it lands wherever it can and the flash says which one was meant. */
export function goHeading(name){
  const el = headingIn(name);
  if(!el) return;
  el.scrollIntoView({ block: "start" });
  el.animate([{ background: paint("--lit") }, { background: "transparent" }],
             { duration: 1400, easing: "ease-out" });
}

/* A commit message is wrapped short for a terminal, but here the pane decides the width.
   The lines of a paragraph are joined back so the text fills the pane like the rows under
   it; a blank line still parts paragraphs, and a line that is indented or starts a list
   keeps its own break. */
function reflow(text){
  return text.split(/\r?\n[ \t]*\r?\n/)
             .map(block => block.replace(/\r?\n(?![ \t]|[-*•]\s|\d+[.)]\s)/g, " ").trim())
             .join("\n\n");
}

/* Git's diff, read as a list: every line the commit took out and every line it put in,
   gathered under the heading they sit beneath. The heading is the address — the document
   is read as a drawn page, where a line number has nothing to point at. */
function diffToDom(hunks){
  const out = document.createElement("div");
  out.className = "diff";
  hunks.forEach(h => {
    const hunk = document.createElement("div");
    hunk.className = "hunk";
    const tag = document.createElement("p");
    tag.className = "sub";
    const there = headingIn(h.head);
    /* A heading still in the document is a button, so the keys reach it too; its press
       goes on up to the block. */
    const label = document.createElement(there ? "button" : "span");
    if(there){ label.type = "button"; label.className = "bare"; }
    label.textContent = h.head || "top of the document";
    tag.appendChild(label);
    if(!there && h.head){
      /* The heading was renamed or taken out later, so there is nowhere to go. Saying so
         is the point — a heading the document no longer has is itself part of the record. */
      const gone = document.createElement("span");
      gone.className = "gone";
      gone.textContent = "gone";
      tag.appendChild(gone);
    }
    if(there){
      hunk.className = "hunk go";
      /* Looked up again at the press: the document pane may hold another one by then. */
      hunk.onclick = () => { goHeading(h.head); };
    }
    hunk.appendChild(tag);
    h.rows.forEach(r => {
      const row = document.createElement("div");
      row.className = "drow " + (r.add ? "add" : "del");
      if(r.pre) row.appendChild(document.createTextNode(r.pre));
      if(r.mid){
        const m = document.createElement("mark");
        m.textContent = r.mid;
        row.appendChild(m);
      }
      if(r.post) row.appendChild(document.createTextNode(r.post));
      hunk.appendChild(row);
    });
    out.appendChild(hunk);
  });
  return out;
}

/* What a change did to a document, in the words the pane shows. */
const DID = { A: "added", D: "removed", M: "changed", R: "moved" };

/* Which ask is the live one, so an answer that arrives late is dropped rather than
   drawn over a newer one — the same rule the search box follows. */
let drawn2 = 0;

/* The document the box is naming, if it names one. A bare file name is enough while it
   is the only one with that name; two documents called README.md are told apart by
   writing the folder in front, the way the search box takes a path. */
function namedDoc(word){
  const q = (word || "").trim().toLowerCase();
  if(!q || !S.cur) return null;
  let exact = null;
  const sameName = [];
  S.cur.docs.forEach(d => {
    const rel = shortPath(d).toLowerCase();
    if(rel === q) exact = d;
    else if(base(rel) === q) sameName.push(d);
  });
  return exact || (sameName.length === 1 ? sameName[0] : null);
}

/* A document is read out of the record, not off the disk. This is the only way to one
   that is no longer there — nothing is left to open and ask about. */
function openPast(anchor, c, t){
  invoke("doc_at", { path: anchor.path, sha: c.sha, was: t.name }).then(past => {
    if(!past){ histSay("That version could not be read."); return; }
    S.at = null;
    S.past = true;
    $("docpath").textContent = `${t.name}  ·  ${c.sha}`
      + (past.gone ? "  ·  as it was before this change" : "");
    $("mdbody").innerHTML = mdToHtml(past.text);
    wire(dirOf(t.name));
    /* Every link is stripped here. The document around it is from another day and its
       neighbours may have moved since, so following one would quietly land today's
       document under yesterday's name. */
    $("mdbody").querySelectorAll("a").forEach(a => {
      dead(a, "an older version does not follow links");
    });
    $("doc").scrollTop = 0;
  }).catch(() => { histSay("That version could not be read."); });
}

/* One commit, as a row of the list. Built here rather than inside the render so the
   next page of commits lands in the same shape as the first. */
/* The documents one change touched, each saying what happened to it; `press` gives each
   its click. The one named `on` is marked. */
function touchedList(c, press, on){
  const box = document.createElement("div");
  box.className = "touched";
  c.touched.forEach(t => {
    const one = document.createElement("button");
    one.type = "button";
    one.className = "one bare" + (t.name === on ? " on" : "");
    one.textContent = (DID[t.how] || t.how) + " " + (t.from ? t.from + " → " + t.name : t.name);
    one.onclick = press(t);
    box.appendChild(one);
  });
  return box;
}

function commitRow(anchor, c, whole){
  const li = document.createElement("li");
  li.className = "row";
  li.tabIndex = 0;
  const head = document.createElement("b");
  head.textContent = c.subject;
  const when = document.createElement("span");
  when.className = "sub";
  when.textContent = ` ${c.sha} · ${c.when}`;
  li.appendChild(head);
  li.appendChild(when);
  /* One line of the reason, the way a search hit shows one line of the document.
     The whole message is there when the version is opened, which has room for it. */
  if(c.body){
    const why = document.createElement("div");
    why.className = "sub";
    why.textContent = c.body.replace(/\s+/g, " ").slice(0, 110);
    li.appendChild(why);
  }
  /* Who signed a change matters when several hands and several tools write to one
     folder. It is bookkeeping, not the reason, so it stands under it and quieter. */
  if(c.marks?.length){
    const who = document.createElement("div");
    who.className = "marks";
    c.marks.forEach(m => {
      const one = document.createElement("span");
      one.textContent = m;
      who.appendChild(one);
    });
    li.appendChild(who);
  }
  /* With the whole project asked for, the documents it touched are the point of the
     row: each one says what happened to it and opens that version when pressed. */
  if(whole && c.touched?.length){
    li.appendChild(touchedList(c, t => e => { e.stopPropagation(); openPast(anchor, c, t); }));
  }
  li.onclick = () => { openVersion(anchor, c); };
  return li;
}

/* The last row of a full page is the way to the one after it. It is a row like the
   others so the arrow keys reach it, and it takes its own place when it is used. */
function more(anchor, ul, skip, whole){
  const li = document.createElement("li");
  li.className = "row";
  li.tabIndex = 0;
  li.textContent = "older changes";
  li.onclick = () => {
    li.textContent = "reading...";
    li.onclick = null;
    invoke("doc_log", { path: anchor.path, skip, whole, find: "", page: PAGE })
      .then(list => {
      li.remove();
      if(!list?.length) return;
      list.forEach(c => { ul.appendChild(commitRow(anchor, c, whole)); });
      if(list.length === PAGE) more(anchor, ul, skip + PAGE, whole);
    }).catch(() => {
      li.textContent = "those could not be read";
      li.classList.remove("row");
    });
  };
  ul.appendChild(li);
}

/* The pane opens on the document being read, because that is the usual question. Empty
   the box and it widens to the whole project — every change it has, including the ones
   that took a document away. There is no second control: the box is the whole of it. */
let filled = "";

function showHistory(){
  $("hist").className = "tab";
  if(!S.cur?.docs.length){ histSay("Nothing here to look back on."); return; }
  /* Opening another document moves this pane with it — but only while the box is
     naming a document. A word someone is looking for is theirs, and is left alone. The
     name put there last counts as a document even in a project that has no such file. */
  if(S.at && (!FIND || FIND === filled || namedDoc(FIND))) FIND = filled = shortPath(S.at);
  const box = $("hist").querySelector(".find");
  if(box && box.value !== FIND) box.value = FIND;
  drawHistory();
}

/* The box and the line above it are built once and then left alone. Only the list under
   them is replaced, so typing never takes the box away from under the hand: no blink,
   no lost caret, and the word stays where it was typed. */
function histFrame(){
  const box = $("hist").querySelector(".find");
  if(box) return { where: $("hist").querySelector("p.sub"), find: box,
                   ul: $("hist").querySelector("ul.list") };
  $("hist").innerHTML = "";
  $("hist").className = "tab";
  const where = document.createElement("p");
  where.className = "sub";
  $("hist").appendChild(where);
  const find = document.createElement("input");
  find.className = "find";
  find.placeholder = "a document's name, or a word from the record";
  find.value = FIND || "";
  $("hist").appendChild(find);
  const ul = document.createElement("ul");
  ul.className = "list";
  $("hist").appendChild(ul);
  /* The word goes to the record itself, not to the rows already drawn — a document
     taken away years ago is not among them. Asking on every keystroke would run git
     for every letter, so the ask waits for the typing to stop. */
  find.addEventListener("input", () => {
    FIND = find.value;
    clearTimeout(TYPING);
    TYPING = setTimeout(drawHistory, 250);
  });
  listKeys(find, ul);
  return { where, find, ul };
}

function drawHistory(){
  const only = namedDoc(FIND);
  const whole = !only;
  const word = whole ? (FIND || "").trim() : "";
  const anchor = only || (S.at && S.cur.docs.includes(S.at) ? S.at : S.cur.docs[0]);
  const mine = S.cur;
  const asked = ++drawn2;
  const frame = $("hist").querySelector(".find") ? null : histFrame();
  if(frame) frame.where.textContent = "Reading the record...";
  /* The line over the box names the branch: the box already says what is asked, and the
     one thing the pane cannot say otherwise is which line of work the record belongs to. */
  invoke("branch", { path: anchor.path }).then(name => {
    if(asked !== drawn2 || S.cur !== mine) return;
    const line = $("hist").querySelector("p.sub");
    if(line) line.textContent = name || "";
  }).catch(() => {});
  invoke("doc_log", { path: anchor.path, skip: 0, whole, find: word, page: PAGE })
    .then(list => {
    /* A word typed while git was answering has its own ask on the way. */
    if(asked !== drawn2) return;
    /* Another project may have been picked while git was answering. */
    if(S.cur !== mine) return;
    if(!list){
      histSay("No record here. This folder is not a repository, or git is not installed.");
      return;
    }
    const f = histFrame();
    const said = $("hist").querySelector("p.empty");
    if(said) said.remove();
    f.ul.innerHTML = "";
    if(!list.length){
      const none = document.createElement("p");
      none.className = "empty";
      none.textContent = word
        ? "No change in the record says that, and no document by that name was ever here."
        : "Nothing in the record touches this yet.";
      $("hist").appendChild(none);
    }
    list.forEach(c => { f.ul.appendChild(commitRow(anchor, c, whole)); });
    /* The next page lands under this one rather than replacing it. A word's answer is
       the most recent page and is not paged: narrow the word instead. */
    if(list.length === PAGE && !word) more(anchor, f.ul, PAGE, whole);
  }).catch(() => { histSay("The record could not be read."); });
}

/* One change, as it fell on one document. `was` names which document — a change that
   touched several is read one at a time, and the names of the others stand at the top. */
function openVersion(anchor, c, was){
  const mine = S.cur;
  const name = was || c.name;
  invoke("doc_diff", { path: anchor.path, sha: c.sha, was: name }).then(hunks => {
    if(S.cur !== mine) return;
    if(!hunks){ histSay("That change could not be read."); return; }
    $("hist").innerHTML = "";
    /* The way back and the stamp share a line: the mark is as tall as a line of text
       anyway, so a line of its own would be a line spent on nothing. */
    const head = document.createElement("div");
    head.className = "verline";
    /* One step back, and only inside this pane. The document pane never moves. */
    const back = document.createElement("button");
    back.className = "back";
    back.innerHTML = icon("back");
    back.setAttribute("aria-label", "Back to the list");
    back.title = "Back to the list";
    back.onclick = () => { showHistory(); };
    head.appendChild(back);
    const when = document.createElement("span");
    when.className = "sub";
    when.textContent = `${c.sha}  ·  ${c.when}`;
    head.appendChild(when);
    $("hist").appendChild(head);
    const title = document.createElement("p");
    title.className = "subject";
    title.textContent = c.subject;
    $("hist").appendChild(title);
    /* The documents this change touched. The one on screen is marked; the others are a
       press away, and each name also opens that document as it stood here. */
    if(c.touched?.length){
      $("hist").appendChild(touchedList(c, t => t.name === name
        ? () => { openPast(anchor, c, t); }
        : () => { openVersion(anchor, c, t.name); }, name));
    }
    /* The whole message, not a line of it. The reader came here for the reason, and this
       is the only place it is written down. */
    if(c.body){
      const why = document.createElement("p");
      why.className = "why";
      why.textContent = reflow(c.body);
      $("hist").appendChild(why);
    }
    const rows = diffToDom(hunks);
    if(!rows.children.length){
      const none = document.createElement("p");
      none.className = "empty";
      none.textContent = "Nothing changed in that document here.";
      $("hist").appendChild(none);
    }else{
      $("hist").appendChild(rows);
    }
  }).catch(() => { histSay("That change could not be read."); });
}

/* The tab coming into view reads the record of the document in front; so does another
   document coming into the right panel while the tab is on show. */
hear("tab", t => { if(t.name === "hist") showHistory(); });
hear("doc", () => { if(!$("hist").hidden) showHistory(); });
