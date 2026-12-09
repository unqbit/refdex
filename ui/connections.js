/* The AI part of the settings: the connections and their keys. Nothing reaches the file
   until Save, and a key never comes back from the back end once it has gone there.

   This is the one place a key is typed. It leaves only through `key_set`, and only for a
   connection that has been saved. */

import { invoke } from "./bridge.js";
import { $, choices } from "./state.js";

/* The connections as they are being changed. Nothing reaches the file until Save, and
   a typed key waits beside its connection until the connection itself is kept. */
let DRAFT = [];
let KEYS = {};
/* The connections as last saved: a key is kept only for one of these. */
let SAVED = [];
/* Which one is shown, which have a key kept, and the models each provider offered when
   asked. The last is kept while the app runs, so reopening does not ask again. */
let SEL = 0;
let HELD = {};
const FOUND = {};

/* How a connection speaks follows from its address: Anthropic's own form at Anthropic,
   the OpenAI-compatible one everywhere else. Nobody has to know which a provider is. */
function formOf(base){
  const host = URL.parse((base || "").trim())?.hostname || "";
  return /(^|\.)anthropic\.com$/i.test(host) ? "anthropic" : "openai";
}

/* An address on this machine usually needs no key. The same hosts the backend lets
   go without one. */
function local(base){
  const host = URL.parse((base || "").trim())?.hostname || "";
  return ["localhost", "127.0.0.1", "[::1]"].includes(host);
}

function named(l){ return l.name.trim() || "New connection"; }

/* The connections, one box to pick from; the picked one in full below it. */
function drawLinks(){
  const pick = $("setLinkPick");
  pick.innerHTML = "";
  if(SEL >= DRAFT.length) SEL = DRAFT.length - 1;
  if(SEL < 0) SEL = 0;
  DRAFT.forEach((l, i) => {
    const o = document.createElement("option");
    o.value = String(i);
    o.textContent = named(l);
    pick.appendChild(o);
  });
  pick.value = String(SEL);
  pick.disabled = !DRAFT.length;
  $("setLinkDrop").hidden = !DRAFT.length;
  drawLink();
}

$("setLinkPick").onchange = () => {
  SEL = parseInt($("setLinkPick").value, 10) || 0;
  drawLink();
};

$("setLinkAdd").onclick = () => {
  DRAFT.push({ id: "ai-" + Date.now().toString(36), name: "", format: "openai",
               base: "", models: [] });
  SEL = DRAFT.length - 1;
  drawLinks();
  $("setLink").querySelector('[data-k="name"]').focus();
};

$("setLinkDrop").onclick = () => {
  const l = DRAFT[SEL];
  if(!l) return;
  DRAFT.splice(SEL, 1);
  delete KEYS[l.id];
  drawLinks();
};

/* The picked one. The key travels one way: it goes to the back end and is never asked
   for again, and what comes back is only whether one is there. A screen that draws
   documents from the folder has no business holding a secret. */
function drawLink(){
  const box = $("setLink");
  box.innerHTML = "";
  const l = DRAFT[SEL];
  if(!l){
    box.innerHTML = '<p class="note">No connection yet. Add one to ask an AI.</p>';
    return;
  }
  box.innerHTML =
      '<div class="row"><span class="what">Name</span>'
    + '<input type="text" data-k="name" spellcheck="false" placeholder="Any name — it is what the AI tab shows"></div>'
    + '<div class="row"><span class="what">Address</span>'
    + '<input type="text" data-k="base" list="setBases" spellcheck="false" placeholder="pick one or type it"></div>'
    + '<p class="note" data-form></p>'
    + '<div class="row"><span class="what">Key</span>'
    + '<input type="password" data-k="key" autocomplete="off" spellcheck="false">'
    + '<button class="plain" data-do="forget" hidden>Forget</button></div>'
    + '<p class="note" data-is role="status"></p>'
    + '<div class="row top"><span class="what">Models</span><div class="models">'
    + '<div data-models></div>'
    + '<div class="row"><input type="text" data-k="more" spellcheck="false" placeholder="add one by name">'
    + '<button class="plain" data-do="fetch">Fetch list</button></div>'
    + '<p class="note" data-said></p></div></div>';
  function q(sel){ return box.querySelector(sel); }
  q('[data-k="name"]').value = l.name;
  q('[data-k="base"]').value = l.base;
  choices(q('[data-k="base"]'));
  q('[data-k="key"]').value = KEYS[l.id] || "";
  function wearForm(){
    q("[data-form]").textContent = !l.base.trim() ? ""
      : (l.format === "anthropic" ? "Speaks Anthropic Messages." : "Speaks the OpenAI-compatible form.");
  }
  wearForm();
  q('[data-k="name"]').oninput = e => {
    l.name = e.target.value;
    const o = $("setLinkPick").options[SEL];
    if(o) o.textContent = named(l);
  };
  q('[data-k="base"]').oninput = e => {
    l.base = e.target.value;
    l.format = formOf(l.base);
    wearForm();
    tell();
  };
  /* An address on this machine needs no key, so its list can come as soon as it is set. */
  q('[data-k="base"]').onchange = () => {
    if(local(l.base) && !KEYS[l.id]) fetchModels();
  };
  q('[data-k="key"]').oninput = e => { KEYS[l.id] = e.target.value; };
  /* A key typed and left is a key to ask with: the list comes straight after. With a
     kept key it waits for Fetch list, so opening the settings sends nothing anywhere. */
  q('[data-k="key"]').onchange = e => { if(e.target.value.trim()) fetchModels(); };
  const kept = SAVED.some(p => p.id === l.id);
  const is = q("[data-is]");
  /* The field never holds the kept key, so the line under it says whether there is one,
     and Forget stands only when there is something to forget. */
  function tell(){
    const held = kept && HELD[l.id] === true;
    q('[data-do="forget"]').hidden = !held;
    is.classList.toggle("held", held);
    if(!kept){
      is.textContent = local(l.base) ? "This machine: a key is usually not needed."
                                     : "The key is kept when the connection is saved.";
      return;
    }
    if(HELD[l.id] === undefined) return;
    is.textContent = held ? "Key kept."
                   : (local(l.base) ? "No key kept — this machine usually needs none." : "No key kept.");
    q('[data-k="key"]').placeholder = held ? "type to replace" : "paste the key";
  }
  function ask(){
    if(!kept){ tell(); return; }
    invoke("key_held", { link: l.id }).then(held => {
      HELD[l.id] = held;
      if(DRAFT[SEL] === l) tell();
    }).catch(err => { is.textContent = String(err); });
  }
  q('[data-do="forget"]').onclick = () => {
    KEYS[l.id] = "";
    q('[data-k="key"]').value = "";
    if(!kept) return;
    invoke("key_set", { link: l.id, value: "" }).then(ask)
      .catch(err => { is.textContent = String(err); });
  };

  /* The models: the ones already picked first, then what the provider offered. Ticked
     ones are what the AI tab offers. One can be added by name when no list comes. */
  function drawModels(){
    const list = q("[data-models]");
    list.innerHTML = "";
    const names = l.models.slice();
    (FOUND[l.id] || []).forEach(m => { if(names.indexOf(m) < 0) names.push(m); });
    if(!names.length){
      list.innerHTML = '<span class="note">None yet. Paste the key and the list comes, or add one by name.</span>';
      return;
    }
    names.forEach(m => {
      const row = document.createElement("label");
      const tick = document.createElement("input");
      tick.type = "checkbox";
      tick.checked = l.models.indexOf(m) >= 0;
      tick.onchange = () => {
        if(tick.checked){ if(l.models.indexOf(m) < 0) l.models.push(m); }
        else l.models = l.models.filter(o => o !== m);
      };
      const name = document.createElement("span");
      name.textContent = m;
      row.appendChild(tick);
      row.appendChild(name);
      list.appendChild(row);
    });
  }
  function fetchModels(){
    const said = q("[data-said]");
    said.textContent = "Asking for the list…";
    invoke("models_list", { link: l.id, format: l.format, base: l.base,
                            key: KEYS[l.id] || null }).then(ids => {
      if(DRAFT[SEL] !== l) return;
      FOUND[l.id] = ids;
      said.textContent = ids.length ? ids.length + " offered. Tick the ones to pick from."
                                    : "The provider offered none.";
      drawModels();
    }).catch(err => {
      if(DRAFT[SEL] === l) said.textContent = String(err);
    });
  }
  q('[data-do="fetch"]').onclick = fetchModels;
  q('[data-k="more"]').onkeydown = e => {
    if(e.key !== "Enter") return;
    const m = e.target.value.trim();
    if(m && l.models.indexOf(m) < 0) l.models.push(m);
    e.target.value = "";
    drawModels();
  };
  drawModels();
  ask();
}

/* The settings window opens on the connections as saved. */
export function openLinks(saved){
  SAVED = saved;
  DRAFT = structuredClone(saved);
  KEYS = {};
  HELD = {};
  SEL = 0;
  drawLinks();
}

/* The connections as they now stand, in the form the settings file keeps. */
export function draftLinks(){
  return DRAFT.map(l => ({ id: l.id, name: l.name.trim(), format: l.format, base: l.base.trim(),
                           models: l.models.slice() }));
}

/* Whether a key has been typed and not yet kept. */
export function keysTyped(){
  return Object.keys(KEYS).some(id => KEYS[id]);
}

/* Keys follow their connections, never ahead of them: only once the file holds a
   connection does its typed key go to the back end. */
export async function keepKeys(links){
  for(const id of Object.keys(KEYS)){
    if(KEYS[id] && links.some(l => l.id === id)) await invoke("key_set", { link: id, value: KEYS[id] });
  }
}

/* Saved: the typed keys are gone from the screen, and whether one is kept is asked again. */
export function savedLinks(saved){
  SAVED = saved;
  KEYS = {};
  HELD = {};
  drawLinks();
}
