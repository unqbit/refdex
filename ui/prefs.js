/* The settings window: what the person chose. The AI's connections and their keys are
   typed in its AI part, which `connections` draws. */

import { invoke } from "./bridge.js";
import { draftLinks, keepKeys, keysTyped, openLinks, savedLinks } from "./connections.js";
import { icon } from "./icons.js";
import { resetPanes } from "./panes.js";
import { $, choices, paint, tell } from "./state.js";

/* Name and value rows, for the two places that say what this is and what it leans on. */
function pairs(into, rows){
  rows.forEach(([k, v]) => {
    const dt = document.createElement("dt"); dt.textContent = k;
    const dd = document.createElement("dd"); dd.textContent = v;
    into.append(dt, dd);
  });
}

/* The text sizes used while none is chosen. */
export const DOC_SIZE = 15, TERM_SIZE = 12;

/* What the app remembers between runs. The back end owns the file; this keeps the copy
   the screen is drawing with, so a cancelled panel changes nothing. */
export const PREFS = { folder: "", remember: true, theme: "system", font: "", size: 0, shell: "", term_size: 0, term_font: "",
                       links: [], link: "", model: "", command_minutes: 2,
                       effort: "medium", read_terminal: true, ask_first: true };

/* Light or dark with nothing chosen is the system's answer, so the colours have one
   road in whichever decides them. The window frame is drawn by the window manager and
   has to be told separately. */
function wearTheme(){
  const dark = PREFS.theme === "dark" ||
    (PREFS.theme !== "light" &&
     window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  invoke("frame_theme", { dark }).catch(() => {});
}

function wearLook(){
  const root = document.documentElement.style;
  /* A font named here goes first; the reading face stands behind it. Quoted, since a name
     with a word that starts with a digit would void the whole list. */
  if(PREFS.font) root.setProperty("--doc-font", `"${PREFS.font.replace(/"/g, "")}", var(--serif)`);
  else root.removeProperty("--doc-font");
  root.setProperty("--doc-size", (PREFS.size || DOC_SIZE) + "px");
  const was = document.documentElement.dataset.theme;
  wearTheme();
  /* What is drawn by a library rather than by the stylesheet is drawn again. */
  if(was && was !== document.documentElement.dataset.theme) tell("theme");
}

export function loadPrefs(){
  return invoke("settings_read").then(kept => {
    if(kept) Object.keys(PREFS).forEach(k => {
      if(kept[k] !== undefined && kept[k] !== null) PREFS[k] = kept[k];
    });
    wearLook();
    tell("prefs");
  }).catch(() => { wearLook(); });
}

export function keepPrefs(){
  return invoke("settings_write", { next: PREFS });
}

/* Whether this screen draws a font when asked for it by name. A name it cannot match is
   drawn in the fallback, so it measures the same as each generic family does on its own. */
const pen = document.createElement("canvas").getContext("2d");
function wide(face){ pen.font = "32px " + face; return pen.measureText("mmmmmmmmmmlli1WQ@#").width; }
function drawn(name){
  return ["monospace", "serif", "sans-serif"].some(g => wide(`"${name}", ${g}`) !== wide(g));
}

/* The font a list comes down to on this machine. */
function firstHad(list){
  const names = list.split(",").map(s => s.trim().replace(/^["']|["']$/g, ""));
  for(let i = 0; i < names.length; i++){
    if(/^(serif|sans-serif|monospace)$/.test(names[i]) || drawn(names[i])) return names[i];
  }
  return "";
}

/* What this is and what it leans on, on the start screen and in Settings alike. The
   app's own version and Tauri's are stamped in when it is built, and `git` and the
   webview's runtime are asked for when this runs — so none of it can drift from what is
   actually running. */
export function showAbout(box){
  return invoke("about").then(a => {
    pairs(box, [
      ["Refdex", a.app],
      ["System", a.os],
      ["Tauri", a.tauri],
      ["WebView", a.webview],
      ["git", a.git || "not found — the History tab will say so"],
      ["Shell", a.shell]
    ]);
    return a;
  });
}

/* A number box's value when it is a whole number inside the box's own limits, else 0.
   The limits are written once, on the box. */
function inRange(id){
  const box = $(id), n = Number(box.value);
  return Number.isInteger(n) && n >= Number(box.min) && n <= Number(box.max) ? n : 0;
}

function fillSheet(){
  $("setRemember").checked = !!PREFS.remember;
  $("setFolder").textContent = PREFS.folder || "nothing remembered yet";
  $("setSize").value = PREFS.size || DOC_SIZE;
  $("setFont").value = PREFS.font || "";
  /* Left empty, a font box shows the font in use, the way the shell shows its own. */
  $("setFont").placeholder = firstHad(paint("--serif")) + " (default)";
  $("setTermFont").placeholder = firstHad(paint("--mono")) + " (default)";
  $("setTermSize").value = PREFS.term_size || TERM_SIZE;
  $("setTermFont").value = PREFS.term_font || "";
  SHELL = PREFS.shell || "";
  drawShell();
  $("setTheme").querySelectorAll("input").forEach(r => { r.checked = r.value === PREFS.theme; });
  $("setSaid").textContent = "";
  $("setRunMost").value = PREFS.command_minutes;
  $("setAskFirst").checked = !!PREFS.ask_first;
  $("setReadTerm").checked = PREFS.read_terminal !== false;
  $("setEffort").querySelectorAll("input").forEach(r => {
    r.checked = r.value === PREFS.effort;
  });
  openLinks(PREFS.links);
  BASE = written();
  due(false);
  invoke("settings_where").then(p => { $("setWhere").textContent = p; })
    .catch(() => {});
  if($("setAbout").childElementCount) return;
  showAbout($("setAbout")).then(a => {
    SHELL_DEFAULT = a.shell;
    drawShell();
  }).catch(() => {});
  /* Kept beside the libraries themselves rather than read from a document: the folder
     this app reads is someone else's, and these belong to the app. */
  pairs($("setLibs"), [
    ["vis-network", "9.1.6 — Apache-2.0 or MIT"],
    ["xterm.js", "6.0.0 — MIT"],
    ["Lucide icons", "ISC"]
  ]);
  $("setNotice").textContent = "Refdex is Apache-2.0. The notices these libraries ask to "
    + "be kept are in NOTICE and ui/LICENSES/ beside the program.";
}

/* Save stands out only while Save would write something other than what the sheet opened
   with, or a key has been typed. What acts at once (Forget, the panels) or only looks
   (a list opened, a connection shown, models asked for) leaves it as it was. The folder is
   left out: only Forget changes it here, and Forget keeps it at once. */
let BASE = "";
function written(){
  const next = collect();
  delete next.folder;
  return JSON.stringify(next);
}
function due(on){
  $("sheet").querySelector(".keep").classList.toggle("due", on);
  const said = $("setSaid");
  if(on) said.textContent = "Unsaved";
  else if(said.textContent === "Unsaved") said.textContent = "";
}
function look(){
  if($("sheet").open) setTimeout(() => { due(written() !== BASE || keysTyped()); });
}
const parts = $("sheet").querySelector(".parts");
["input", "change", "click", "keydown"].forEach(t => { parts.addEventListener(t, look); });

/* The font boxes offer the fonts on this machine: every one for documents, the fixed-width
   ones for the terminal. Only names this screen can draw are offered — a font file can
   carry a name the screen does not answer to. Read once, the first time the sheet opens. */
let fontsRead = false;
function listFonts(){
  if(fontsRead) return;
  fontsRead = true;
  invoke("fonts").then(all => {
    all = all.filter(f => drawn(f.name));
    /* The font in use by default is offered too, though a family file may carry it
       under another name. */
    [[paint("--serif"), false], [paint("--mono"), true]].forEach(d => {
      const name = firstHad(d[0]);
      if(drawn(name) && !all.some(f => f.name === name))
        all.push({ name, mono: d[1], symbol: false });
    });
    all.sort((a, b) => a.name.toLowerCase() < b.name.toLowerCase() ? -1 : 1);
    function fill(id, list){
      const box = $(id);
      box.innerHTML = "";
      list.forEach(f => {
        const o = document.createElement("option");
        o.value = f.name;
        /* A symbol font's letters are pictures: its name is set in the screen's own. */
        if(f.symbol) o.dataset.plain = "";
        box.appendChild(o);
      });
    }
    fill("setFonts", all);
    fill("setMonoFonts", all.filter(f => f.mono));
  }).catch(() => { fontsRead = false; });
}

choices($("setFont"), true);
choices($("setTermFont"), true);

export function openSheet(){
  fillSheet();
  listFonts();
  $("sheet").showModal();
}

/* The window follows the system's light or dark, and the stylesheet does that on its
   own. The terminal does not: it keeps its colours in an option, so it is redone when the
   system changes. */
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
  if(PREFS.theme !== "system") return;
  wearTheme();
  tell("theme");
});

$("prefs").innerHTML = icon("settings");

$("prefs").onclick = openSheet;

$("sheetX").innerHTML = icon("x");

/* Escape and a press outside close the dialog by themselves. */
$("sheetX").onclick = () => { $("sheet").close(); };

/* One part of the settings at a time, picked on the left. The parts name themselves
   from their own headings, so a part added to the page is added to the list. */
const PARTS = $("sheet").querySelectorAll(".parts section");
function showPart(i){
  PARTS.forEach((s, j) => { s.hidden = j !== i; });
  /* A part that only tells has nothing to save. */
  $("sheetSave").hidden = PARTS[i].hasAttribute("data-reads");
  [...$("setNav").children].forEach((b, j) => {
    b.className = j === i ? "on" : "";
  });
}
PARTS.forEach((s, i) => {
  const b = document.createElement("button");
  b.type = "button";
  b.textContent = s.querySelector("h3").textContent;
  b.onclick = () => { showPart(i); };
  $("setNav").appendChild(b);
});
showPart(0);

/* The shell is a program on this machine, so it is picked as one rather than typed: a
   name spelled wrong would only show up as a terminal that never starts. Empty is the
   system's own. */
let SHELL = "", SHELL_DEFAULT = "";
function drawShell(){
  $("setShell").textContent = SHELL || (SHELL_DEFAULT ? SHELL_DEFAULT + " (default)" : "default");
  $("setShellOff").hidden = !SHELL;
}
$("setShellPick").onclick = () => {
  invoke("pick_shell").then(p => {
    if(p){ SHELL = p; drawShell(); look(); }
  }).catch(err => { $("setSaid").textContent = String(err); });
};
$("setShellOff").onclick = () => {
  SHELL = "";
  drawShell();
};

/* At once, like Forget: it is the window's own state, not a setting saved with the rest. */
$("setPanes").onclick = () => {
  resetPanes();
  $("setSaid").textContent = "Panels reset.";
};

$("setForget").onclick = () => {
  PREFS.folder = "";
  $("setFolder").textContent = "nothing remembered yet";
  keepPrefs().then(() => { $("setSaid").textContent = "Forgotten."; })
    .catch(err => { $("setSaid").textContent = String(err); });
};

/* What Save would write: the sheet as it stands, over what was saved. */
function collect(){
  const picked = $("setTheme").querySelector("input:checked");
  const effort = $("setEffort").querySelector("input:checked");
  const next = {
    ...PREFS,
    command_minutes: inRange("setRunMost") || PREFS.command_minutes,
    effort: effort ? effort.value : PREFS.effort,
    ask_first: $("setAskFirst").checked,
    read_terminal: $("setReadTerm").checked,
    remember: $("setRemember").checked,
    theme: picked ? picked.value : "system",
    font: $("setFont").value.trim(),
    shell: SHELL,
    size: inRange("setSize"),
    term_size: inRange("setTermSize"),
    term_font: $("setTermFont").value.trim(),
    links: draftLinks()
  };
  if(!next.remember) next.folder = "";
  /* The one in use stays picked if it is still there; otherwise the first is. */
  const using = next.links.find(l => l.id === next.link) || next.links[0];
  next.link = using ? using.id : "";
  next.model = using && using.models.indexOf(next.model) >= 0 ? next.model
             : (using ? using.models[0] : "");
  return next;
}

/* The back end checks the whole before keeping any of it, so what is drawn changes only
   once the file has. Keys follow their connections, never ahead of them. */
$("sheetSave").onclick = async () => {
  const next = collect();
  try {
    await invoke("settings_write", { next });
    Object.assign(PREFS, next);
    await keepKeys(next.links);
    savedLinks(PREFS.links);
    wearLook();
    tell("prefs");
    BASE = written();
    due(false);
    $("setSaid").textContent = "Saved.";
    $("setFolder").textContent = PREFS.folder || "nothing remembered yet";
  } catch(err) {
    $("setSaid").textContent = String(err);
  }
};
