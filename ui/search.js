/* The `SEARCH` tab, and the key list that walks a set of rows. */

import { openPath } from "./doc.js";
import { base, textOf } from "./paths.js";
import { $, S, hear } from "./state.js";

/* How many hits are drawn; past this the count says there are more. */
const MOST = 30;

/* The mouse is the first way through this screen and stays that way. This is the second
   one: with a hand already on the keys, the arrows walk the list under the box, Enter
   opens what is marked, and Escape empties the box. Tab reaches the rows themselves,
   because a row that can be clicked should be reachable without the mouse. */
export function listKeys(input, box){
  function rows(){ return [...box.querySelectorAll("li.row")]; }
  function mark(i){
    const r = rows();
    if(!r.length) return;
    i = i < 0 ? 0 : (i >= r.length ? r.length - 1 : i);
    r.forEach(li => { li.classList.remove("pick"); });
    r[i].classList.add("pick");
    r[i].scrollIntoView({ block: "nearest" });
  }
  input.addEventListener("keydown", e => {
    const r = rows(), at = r.indexOf(box.querySelector("li.pick"));
    if(e.key === "ArrowDown"){ e.preventDefault(); mark(at + 1); return; }
    if(e.key === "ArrowUp"){ e.preventDefault(); mark(at - 1); return; }
    if(e.key === "Enter"){ if(r.length) (at < 0 ? r[0] : r[at]).click(); return; }
    if(e.key === "Escape"){
      input.value = "";
      input.dispatchEvent(new Event("input"));
    }
  });
  /* A row the tab key has landed on answers to Enter and to the space bar, the way a
     button does. The handler sits on the box so rows drawn later are covered too. */
  box.addEventListener("keydown", e => {
    const li = e.target;
    if(!li?.classList?.contains("row")) return;
    if(e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    li.click();
  });
}

$("search").addEventListener("input", function(){ runSearch(this.value.trim()); });

listKeys($("search"), $("hits"));

/* Which word the pane is showing. A search started earlier can land later — the first
   one has to read every document off disk while the next already has them in hand — and
   without this the older answer would draw over the newer one. */
let asked = "";

export async function runSearch(q){
  const box = $("hits");
  box.innerHTML = "";
  $("hitcount").textContent = "";
  asked = q;
  if(q.length < 2) return;
  const all = [];
  S.projects.forEach(p => {
    p.docs.forEach(d => { all.push({ p, d }); });
  });
  const needle = q.toLowerCase();
  const texts = await Promise.all(all.map(x => textOf(x.d).catch(() => "")));
  if(asked !== q) return;
  /* The path is searched beside the body. The screen holds no file list, so a
     document whose name you remember but whose words you do not would have no
     other way in. A name match stands first: typing a name says which file. */
  const hits = [];
  texts.forEach((t, i) => {
    const named = all[i].d.path.toLowerCase().indexOf(needle) >= 0;
    const at = t.toLowerCase().indexOf(needle);
    if(!named && at < 0) return;
    hits.push({ x: all[i], text: t, at, named });
  });
  hits.sort((a, b) => (b.named ? 1 : 0) - (a.named ? 1 : 0));
  hits.slice(0, MOST).forEach(h => {
    const li = document.createElement("li");
    li.className = "row";
    li.tabIndex = 0;
    const head = document.createElement("b");
    head.textContent = base(h.x.d.path);
    const where = document.createElement("span");
    where.className = "sub";
    where.textContent = " " + h.x.p.name;
    const snip = document.createElement("div");
    snip.className = "sub";
    snip.textContent = h.named || h.at < 0
      ? h.x.d.path
      : h.text.slice(Math.max(0, h.at - 40), h.at + 70).replace(/\s+/g, " ");
    li.appendChild(head); li.appendChild(where); li.appendChild(snip);
    /* A document gone since the search is asked about again rather than opened. */
    li.onclick = () => {
      if(!openPath(h.x.d.path, q)) runSearch(q);
    };
    box.appendChild(li);
  });
  const shown = Math.min(hits.length, MOST);
  $("hitcount").textContent = shown ? shown + (hits.length > MOST ? "+" : "") + " hits" : "no match";
}

hear("tab", t => { if(t.name === "search") $("search").focus(); });
