/* The `TERMINAL` tab: a shell per project, and one more for a command that asked
   to stand on its own. */

import { channel, invoke, listen } from "./bridge.js";
import { icon } from "./icons.js";
import { PREFS, TERM_SIZE } from "./prefs.js";
import { $, S, hear, paint } from "./state.js";
import { showTab } from "./tabs.js";

/* xterm is the second thing this page keeps beside it, and most sessions never open a
   terminal, so it is fetched the first time that tab is chosen. Its style comes along,
   or the screen draws its letters with no grid under them. */
let termReady = null;

function loadTerm(){
  if(!termReady){
    const css = document.createElement("link");
    css.rel = "stylesheet"; css.href = "xterm.css";
    document.head.appendChild(css);
    termReady = Promise.all([import("./xterm.mjs"), import("./xterm-addon-fit.mjs")])
      .then(([x, f]) => ({ Terminal: x.Terminal, FitAddon: f.FitAddon }));
  }
  return termReady;
}

/* What one shell prints, written to that shell's screen — the one in front may not be
   the one that spoke. */
function outOf(key){
  return channel(data => {
    const one = TERMS[key];
    if(one?.term) one.term.write(data);
    /* A shell with no screen still gets asked where its cursor is, and takes no input
       until it hears back — so its Ctrl+C would never land. It is answered here. */
    else if(one && data.indexOf("[6n") >= 0){
      invoke("term_write", { shell: key, data: "[1;1R" }).catch(() => {});
    }
  });
}

/* A pseudo terminal on the other side is what makes the shell print a prompt, keep
   history and send colour. The screen here is only the half that draws.
   A project has one, kept by its folder, and a command that asked for a shell of its
   own has another. Everything else in this pane already belongs to the project being
   read, and a shell that outlived the project would answer a command with paths from
   somewhere else. Switching projects hides one screen and shows another; what each
   printed stays where it was. */
export const TERMS = {};
export let termWired = false;

/* A project is named by where it sits inside the picked folder, so two folders can each
   have one at the same place. Each pick of a folder counts up, and its shells carry the
   count, or the second folder would be handed the first one's shell. */
let picked = 0;

function termKey(){ return S.cur ? picked + "/" + S.cur.root : ""; }

/* The project a shell starts in, read back from its key: the count and a command's mark
   come off. Sent as the key, it names a folder that is not there. */
function rootOf(key){ return key.slice(key.indexOf("/") + 1).split("\n")[0]; }

/* Another folder picked: every shell was opened in the old one and is told to end. */
export function closeTerms(){
  picked++;
  Object.keys(TERMS).forEach(k => {
    const one = TERMS[k];
    if(one.up) invoke("term_write", { shell: k, data: one.run ? "\u0003" : "\u0003exit\r" }).catch(() => {});
    if(one.node) one.node.remove();
    delete TERMS[k];
  });
  markRuns();
}

function termNow(){ return TERMS[termKey()] || null; }

/* A command's shell is found again by the command itself, never by where its row sits.
   The list is rebuilt whenever any document in the folder changes, so a row can move,
   be renumbered or sit under a renamed heading while its shell is still running. The
   text is the one thing that cannot drift without the command becoming another one. */
export function ownKey(body){
  let h = 5381;
  for(let i = 0; i < body.length; i++) h = ((h * 33) ^ body.charCodeAt(i)) >>> 0;
  return termKey() + "\n" + h.toString(36);
}

function ownUp(key){ return !!TERMS[key]?.up; }

/* Reading the clipboard can be refused. Plain Ctrl+V still arrives as the webview's own
   paste, so a refusal here leaves the user a way in rather than a dead end. */
function pasteIntoTerm(){
  const cur = termNow();
  if(!cur?.term) return;
  navigator.clipboard.readText()
    .then(t => { if(t) cur.term.paste(t); })
    .catch(() => {});
}

/* The pane and the shell's events outlive any one screen, so these are hooked up once.
   Hooking them up per shell would stack handlers and print every byte twice over. */
function wireTerm(){
  termWired = true;
  /* Releasing a drag copies what was selected and the right button pastes, the way a
     terminal is expected to behave. Only the left button copies: letting the right one
     copy too would overwrite the clipboard a moment before pasting it back. */
  $("term").addEventListener("mouseup", e => {
    const cur = termNow();
    if(e.button === 0 && cur?.term?.hasSelection()){
      navigator.clipboard.writeText(cur.term.getSelection()).catch(() => {});
    }
  });
  $("term").addEventListener("contextmenu", e => {
    e.preventDefault();
    pasteIntoTerm();
  });
  listen("term-end", p => {
    const one = TERMS[p.shell];
    if(!one || one.up === null) return;
    /* Dropping this is what lets the tab hand out a new shell. Without it the pane
       keeps a dead screen that swallows everything typed into it. */
    one.up = null;
    if(one.term) one.term.write("\r\n[shell closed] press the Terminal tab again for a new one\r\n");
    markRuns();
  });
}

/* Only the current project's screen is on show. The others keep their scrollback where
   it is, so coming back to a project finds the session as it was left. */
function faceTerm(key){
  Object.keys(TERMS).forEach(k => {
    if(TERMS[k].node) TERMS[k].node.hidden = (k !== key);
  });
}

function termSize(){ return PREFS.term_size || TERM_SIZE; }

/* A font named in the settings goes first; the stylesheet's code face stands behind it. */
function termFont(){
  const own = (PREFS.term_font || "").trim();
  return (own ? `"${own.replace(/"/g, "")}", ` : "") + paint("--mono");
}

/* The project's own shell, which is what the tab opens. */
function openTerm(key){
  key = key || termKey();
  const one = TERMS[key] || (TERMS[key] = { node: null, term: null, fit: null, up: null });
  if(one.up){
    faceTerm(key);
    return one.up.then(() => { one.fit.fit(); one.term.focus(); });
  }
  one.up = loadTerm().then(({ Terminal, FitAddon }) => {
    /* A screen is built once per shell. A shell that ended leaves its screen standing,
       so pressing again starts one under the text that is already there. */
    if(!one.term){
      one.node = document.createElement("div");
      one.node.className = "shell";
      $("term").appendChild(one.node);
      one.term = new Terminal({
        fontSize: termSize(), fontFamily: termFont(), cursorBlink: true,
        theme: { background: paint("--bg"), foreground: paint("--term-fg"),
                 cursor: paint("--term-cursor") }
      });
      one.fit = new FitAddon();
      one.term.loadAddon(one.fit);
      one.term.open(one.node);
      one.term.onData(d => {
        invoke("term_write", { shell: key, data: d });
        /* At a prompt the byte alone only cancels the line being typed, so a command
           running under a shell of the person's own needs that shell's console raised
           against it. */
        if(d.indexOf("\u0003") >= 0){
          invoke("term_interrupt", { shell: key }).catch(() => {});
        }
      });
      one.term.onResize(s => {
        invoke("term_resize", { shell: key, cols: s.cols, rows: s.rows });
      });
    }
    if(!termWired) wireTerm();
    faceTerm(key);
    one.fit.fit();
    one.term.focus();
    /* Handed on rather than swallowed. A shell that never opened must leave the holder
       empty, or the tab keeps handing back the dead screen and never tries again. */
    return invoke("term_open", {
      project: rootOf(key), shell: key, run: null,
      cols: one.term.cols, rows: one.term.rows, onOut: outOf(key)
    });
  });
  one.up.catch(e => {
    one.up = null;
    const why = e?.message || e;
    if(one.term) one.term.write("\r\n[terminal] " + why + "\r\n[terminal] press the Terminal tab to try again\r\n");
    else $("term").textContent = "[terminal] " + why;
  });
  /* After the catch above, so a shell that failed to start is read as not running. */
  one.up.then(markRuns, markRuns);
  return one.up;
}

/* The command goes to the terminal rather than running out of sight: the screen comes
   forward with it and what happens is what you would have typed, Enter and all. A
   button that only typed left its press doing nothing anyone could see. */
export function runCommand(text){
  /* The shell of the project this was pressed in, even if another is picked meanwhile. */
  const key = termKey();
  showTab("term");
  openTerm(key).then(() => {
    invoke("term_write", { shell: key, data: text.replace(/\r?\n/g, "\r") + "\r" });
  /* A shell that never opened said why in the pane it stands in; nothing to add here. */
  }).catch(() => {});
}

/* Pressed here, a command runs in the background: a shell is started to be that command,
   with no screen, and it ends when the command does, so nothing is left to be closed.
   Its row is all there is of it — whether it runs and for how long. What it prints is
   not kept. The same button stops it, with the Ctrl+C a screen would have sent. */
export function runOwn(body){
  const key = ownKey(body);
  if(ownUp(key)){
    invoke("term_write", { shell: key, data: "\u0003" }).catch(() => {});
    return;
  }
  if(!termWired) wireTerm();
  const one = TERMS[key] = { node: null, term: null, fit: null, up: null, run: body, t0: Date.now() };
  one.up = invoke("term_open", { project: rootOf(key), shell: key, run: body, cols: 120, rows: 30,
                               onOut: outOf(key) });
  /* A shell that failed to start is read as not running. */
  one.up.catch(() => { one.up = null; }).then(markRuns);
  markRuns();
}

function clock(ms){
  const s = Math.floor(ms / 1000), m = Math.floor(s / 60), h = Math.floor(m / 60);
  return (h ? h + ":" + String(m % 60).padStart(2, "0") : m) + ":" + String(s % 60).padStart(2, "0");
}

let ticking = null;

/* Which rows and which buttons are running is never written down — it is read back from
   the shells themselves, because the command list is rebuilt whenever any document in
   the folder changes and a row drawn a moment ago may already be gone. */
export function markRuns(){
  /* One button says whether the command is running, for how long, and what pressing
     does now: play starts it, the two bars and the time stop it. */
  const face = (b, up, one) => {
    if(!b.innerHTML || b.classList.contains("on") !== up){
      b.innerHTML = icon(up ? "pause" : "play") + (up ? "<span class=\"t\"></span>" : "");
      b.setAttribute("aria-label", up ? "Stop" : "Run in the background");
      b.classList.toggle("on", up);
    }
    if(up) b.querySelector(".t").textContent = clock(Date.now() - one.t0);
  };
  const marks = $("dlist").querySelectorAll("[data-shell]");
  marks.forEach(li => {
    const one = TERMS[li.getAttribute("data-shell")];
    const up = !!one?.up;
    const b = li.querySelector("button.own");
    if(b) face(b, up, one);
  });
  /* The tab says when the project's own shell has closed: pressed again, it starts a new
     one instead of putting the middle panel away. */
  const cur = termNow();
  const closed = !!(cur?.term && cur.up === null);
  document.querySelectorAll("#tabs [data-tab=term], #rail [data-tab=term]")
    .forEach(b => { b.toggleAttribute("data-closed", closed); });
  const any = Object.keys(TERMS).some(k => TERMS[k].run && TERMS[k].up);
  if(any && !ticking) ticking = setInterval(markRuns, 1000);
  if(!any && ticking){ clearInterval(ticking); ticking = null; }
}

/* The tab means the project's own shell. */
hear("tab", t => { if(t.name === "term") openTerm().catch(() => {}); });

/* The terminal belongs to the project too, so it changes with it. Only when the tab is on
   show — otherwise a shell would start for a project nobody has looked at. */
hear("project", p => {
  if(!p.same && !$("term").hidden) openTerm().catch(() => {});
  markRuns();
});

/* The terminal paints itself from the stylesheet's names and does not watch them. */
hear("theme", () => {
  Object.keys(TERMS).forEach(key => {
    const one = TERMS[key];
    if(one?.term){
      one.term.options.theme = { background: paint("--bg"), foreground: paint("--term-fg"),
                                 cursor: paint("--term-cursor") };
    }
  });
});

/* A new text size or font changes how many rows and columns fit, so each screen is
   fitted again. */
hear("prefs", () => {
  Object.keys(TERMS).forEach(key => {
    const one = TERMS[key];
    if(!one?.term) return;
    const o = one.term.options;
    if(o.fontSize === termSize() && o.fontFamily === termFont()) return;
    o.fontSize = termSize();
    o.fontFamily = termFont();
    if(!$("term").hidden && one.node && !one.node.hidden) one.fit.fit();
  });
});

/* The terminal counts its rows and columns from its box, so it is fitted again whenever
   the box changes size: a border dragged, a panel folded, the window resized, the tab
   coming into view. */
new ResizeObserver(() => {
  const one = termNow();
  if(!$("term").hidden && one?.fit) one.fit.fit();
}).observe($("term"));
