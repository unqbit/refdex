/* What the whole screen reads and shares: the folder as it was last listed, the one
   way to a node by its name, a colour from the stylesheet, the clipboard, and how one
   part says to the others that something changed. It brings nothing in, so nothing
   sits under it. */

export const S = { projects: [], cur: null, at: null, dir: "", past: false };

export function $(id){ return document.getElementById(id); }

export function shortPath(d){
  const root = S.cur?.root;
  return root && d.path.indexOf(root + "/") === 0 ? d.path.slice(root.length + 1) : d.path;
}

/* The colours live in one place, the stylesheet, and the things drawn by a library
   rather than by CSS have to be handed their values from there. */
export function paint(name){
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

/* Copying is what every block of text offers, and it works on a block no shell would
   take — a folder tree, a table, a line for another machine. `done` runs once it is on
   the clipboard; a refused copy does nothing, so the button does not claim it landed. */
export function copyText(text, done){
  navigator.clipboard.writeText(text).then(done, () => {});
}

/* One question over the window, in the app's own look. `yes` names the button that
   agrees; without it the box only tells and has one button. Settles true when agreed —
   Escape or a press outside is a no. */
export function askBox(text, yes){
  const box = $("notice");
  const [no, ok] = box.querySelectorAll("button");
  box.querySelector("p").textContent = text;
  no.hidden = !yes;
  ok.textContent = yes || "OK";
  box.returnValue = "";
  box.showModal();
  return new Promise(done => {
    box.addEventListener("close", () => { done(box.returnValue === "yes"); }, { once: true });
  });
}

/* Told, not called. A part says something changed — the project, the document, the tab
   on show, the look, the settings, the conversation — and whatever shows it listens.
   So a part never brings in the parts above it to tell them, and nothing it brings in
   leads back to it. */
export function tell(name, detail){
  document.dispatchEvent(new CustomEvent("refdex-" + name, { detail }));
}

export function hear(name, take){
  document.addEventListener("refdex-" + name, e => { take(e.detail || {}); });
}

/* A text box with a list drops a list drawn here, not by the webview, so every such box
   looks and moves alike. It keeps what is typed: opened, it shows the whole list; typed
   in, the list narrows to what holds the typed letters, which stand in bold. With
   `faces`, each name is set in itself, except those marked `data-plain`. The list is a
   manual popover, so the stylesheet stands it under the box and the focus stays in the
   box; it closes by the rules at the foot of this file. */
let LIST = null, OPEN = null;

export function choices(field, faces){
  const wrap = document.createElement("span");
  wrap.className = "combo";
  field.before(wrap);
  wrap.appendChild(field);
  field.dataset.list = field.getAttribute("list");
  field.removeAttribute("list");
  field.setAttribute("autocomplete", "off");
  field.setAttribute("role", "combobox");
  field.setAttribute("aria-autocomplete", "list");
  field.setAttribute("aria-controls", "choices");
  field.setAttribute("aria-expanded", "false");
  field.addEventListener("mousedown", () => { if(OPEN?.field !== field) setTimeout(() => { drop(true); }); });
  field.addEventListener("input", () => { drop(); });
  field.addEventListener("blur", () => { setTimeout(() => { if(OPEN?.field === field) shut(); }, 150); });
  /* A list filled after the box was opened is drawn again as it was asked for. */
  const source = document.getElementById(field.dataset.list);
  if(source) new MutationObserver(() => {
    if(OPEN?.field === field) drop(OPEN.whole);
  }).observe(source, { childList: true });
  field.addEventListener("keydown", e => {
    const on = OPEN?.field === field && LIST.matches(":popover-open");
    if(e.key === "ArrowDown" || e.key === "ArrowUp"){
      e.preventDefault();
      if(!on){ drop(true); return; }
      move(e.key === "ArrowDown" ? 1 : -1);
    } else if(on && OPEN.at >= 0 && !e.isComposing && e.key === "Enter"){
      e.preventDefault();
      take(OPEN.rows[OPEN.at]);
    } else if(e.key === "Escape" && on){
      /* Cancelled, the key does not also close the settings around the box. */
      e.preventDefault();
      e.stopPropagation();
      shut();
    } else if(e.key === "Tab" || e.ctrlKey || e.altKey || e.metaKey){
      /* A shortcut may move the panels and the box with them. */
      shut();
    }
  });

  function items(whole){
    const list = document.getElementById(field.dataset.list);
    const typed = whole ? "" : field.value.trim().toLowerCase();
    return [...(list ? list.options : [])].map(o => ({
      value: o.value, text: o.value, sub: o.label && o.label !== o.value ? o.label : "",
      on: o.value === field.value, plain: o.hasAttribute("data-plain")
    })).filter(it => !typed || it.value.toLowerCase().indexOf(typed) >= 0
      || it.sub.toLowerCase().indexOf(typed) >= 0);
  }

  function drop(whole){
    if(field.disabled) return;
    if(OPEN && OPEN.field !== field) shut();
    if(!LIST){
      LIST = document.createElement("div");
      LIST.id = "choices";
      LIST.popover = "manual";
      LIST.setAttribute("role", "listbox");
      /* A press on the list keeps the box focused, so its keys still work. */
      LIST.addEventListener("mousedown", e => { e.preventDefault(); });
    }
    /* Beside its box: outside an open modal dialog the list would be inert. */
    const host = field.closest("dialog") || document.body;
    if(LIST.parentNode !== host) host.appendChild(LIST);
    const typed = whole ? "" : field.value.trim();
    LIST.innerHTML = "";
    const rows = items(whole).map((it, i) => {
      const row = document.createElement("div");
      row.className = "opt";
      row.id = "choice-" + i;
      row.setAttribute("role", "option");
      row.setAttribute("aria-selected", String(it.on));
      if(it.sub){
        const sub = row.appendChild(document.createElement("span"));
        sub.className = "sub";
        sub.textContent = it.sub + "  ";
      }
      const at = typed ? it.text.toLowerCase().indexOf(typed.toLowerCase()) : -1;
      if(at >= 0){
        row.appendChild(document.createTextNode(it.text.slice(0, at)));
        row.appendChild(document.createElement("b")).textContent = it.text.slice(at, at + typed.length);
        row.appendChild(document.createTextNode(it.text.slice(at + typed.length)));
      } else {
        row.appendChild(document.createTextNode(it.text));
      }
      if(faces && !it.plain) row.style.fontFamily = `"${it.value.replace(/"/g, "")}"`;
      row.value = it.value;
      row.addEventListener("mousedown", () => { take(row); });
      row.addEventListener("mousemove", () => { mark(i); });
      LIST.appendChild(row);
      return row;
    });
    OPEN = { field, rows, at: -1, whole };
    /* The stylesheet stands the list on the box that carries this name. */
    field.style.setProperty("anchor-name", "--choices");
    /* Nothing to offer and nothing typed: no list, until the list is filled. */
    if(!rows.length && !typed){
      LIST.togglePopover(false);
      field.setAttribute("aria-expanded", "false");
      return;
    }
    if(!rows.length){
      LIST.appendChild(document.createElement("div")).className = "none";
      LIST.lastChild.textContent = "Nothing matches";
    }
    field.setAttribute("aria-expanded", "true");
    LIST.togglePopover(true);
    const on = rows.findIndex(r => r.getAttribute("aria-selected") === "true");
    if(on >= 0){ mark(on); rows[on].scrollIntoView({ block: "nearest" }); }
  }

  function take(row){
    if(row.value !== field.value){
      field.value = row.value;
      field.dispatchEvent(new Event("input", { bubbles: true }));
      field.dispatchEvent(new Event("change", { bubbles: true }));
    }
    shut();
    field.focus();
  }
}

function mark(i){
  if(!OPEN) return;
  OPEN.rows.forEach((r, j) => { r.classList.toggle("at", j === i); });
  OPEN.at = i;
  OPEN.field.setAttribute("aria-activedescendant", "choice-" + i);
}

function move(by){
  const n = OPEN.rows.length;
  if(!n) return;
  const i = OPEN.at < 0 ? (by > 0 ? 0 : n - 1) : (OPEN.at + by + n) % n;
  mark(i);
  OPEN.rows[i].scrollIntoView({ block: "nearest" });
}

function shut(){
  if(!OPEN) return;
  OPEN.field.setAttribute("aria-expanded", "false");
  OPEN.field.removeAttribute("aria-activedescendant");
  OPEN.field.style.removeProperty("anchor-name");
  OPEN = null;
  LIST.togglePopover(false);
}

/* A press anywhere else, a scroll that moves its box, or a resized window puts it away. */
document.addEventListener("mousedown", e => {
  if(OPEN && !LIST.contains(e.target) && !OPEN.field.contains(e.target)) shut();
}, true);
document.addEventListener("scroll", e => {
  if(OPEN && (e.target === document || e.target.contains(OPEN.field))) shut();
}, true);
addEventListener("resize", shut);
