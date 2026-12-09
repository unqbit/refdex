/* The picked folder and what was found in it — read again every few seconds, so
   a document written a moment ago is on screen. */

import { invoke } from "./bridge.js";
import { icon } from "./icons.js";
import { fitPanes, layout } from "./panes.js";
import { dirOf, url } from "./paths.js";
import { PREFS, keepPrefs, showAbout } from "./prefs.js";
import { pickProject } from "./project.js";
import { $, S, askBox } from "./state.js";
import { closeTerms } from "./term.js";

/* The next look at the folder, and what it held at the last. */
let WATCH = null, SEEN = "";

/* A project is a folder inside the picked one that holds a document somewhere under it,
   and the picked folder itself when a document sits in it directly. No name is asked for:
   a folder with something to read is the whole of it. Only that first level counts, so a
   document deeper down belongs to the folder it is under rather than splitting it. */
function buildProjects(index){
  /* The button is the only place the folder being read is named, so it carries the
     name rather than a word for the act. A long name is cut short, and the whole
     path waits under the pointer. */
  $("repick").innerHTML = icon("folder");
  const folderName = document.createElement("span");
  folderName.textContent = index.root || "folder";
  $("repick").appendChild(folderName);
  $("repick").title = index.path || "Read a different folder";
  const docs = (index.docs || []).map(d => ({ path: d.path, stamp: d.stamp, text: null }));
  S.dir = index.path || "";
  let roots = [];
  docs.forEach(d => {
    const at = dirOf(d.path), cut = at.indexOf("/");
    const top = cut < 0 ? at : at.slice(0, cut);
    if(roots.indexOf(top) < 0) roots.push(top);
  });
  if(!roots.length) roots = [""];
  roots.sort((a, b) => b.length - a.length);
  S.projects = roots.map(r => ({ root: r, name: r || index.root || "folder", docs: [] }));
  docs.forEach(d => {
    for(let i = 0; i < S.projects.length; i++){
      const r = S.projects[i].root;
      if(r === "" || d.path.indexOf(r + "/") === 0){ S.projects[i].docs.push(d); return; }
    }
  });
  S.projects.forEach(a => {
    a.docs.sort((x, y) => x.path.localeCompare(y.path));
  });
  S.projects.sort((a, b) => a.name.localeCompare(b.name));
}

function signature(index){
  return (index.docs || []).map(d => d.path + ":" + d.stamp).join("|");
}

/* The index carries every document and when it last changed, so one small request
   notices an edit, a new file and a deleted one alike. */
function watch(){
  clearTimeout(WATCH);
  /* One miss is a blink — a drive waking up, a folder being written to. Two in a row,
     six seconds apart, is the folder being gone. Leaving the panes up would show a
     folder that is not there, which is worse than saying so. */
  let missed = 0;
  /* The next look is booked only once this one has its answer, so a slow answer never
     has a second request racing it. A look whose timer is no longer the current one was
     stopped or replaced while it was out, and books nothing. */
  const next = () => {
    const id = WATCH = setTimeout(() => {
      fetch(url("_index")).then(r => r.json()).then(index => {
        missed = 0;
        const sig = signature(index);
        if(sig === SEEN) return;
        /* A version being read out of the record is not a file on disk. Redrawing it
           from the folder would put today's document under yesterday's name. The change
           is left unseen, so it is drawn once the record is put down. */
        if(S.past) return;
        SEEN = sig;
        const wasProject = S.cur ? S.cur.name : null;
        const wasDoc = S.at ? S.at.path : null;
        buildProjects(index);
        let i = -1;
        S.projects.forEach((a, n) => { if(a.name === wasProject) i = n; });
        /* The document being read is reopened, not the project's front page. Opening both
           would put two reads in flight for one refresh and let the slower one win. It is
           looked for in every project: a link from an answer opens one from another. */
        let again = null;
        S.projects.forEach(a => {
          a.docs.forEach(d => { if(d.path === wasDoc) again = d; });
        });
        /* The same project is only redrawn. A project that is gone is a new pick. */
        if(i < 0) pickProject(0);
        else pickProject(i, again, true);
      }).catch(() => {
        if(++missed < 2) return;
        showGate("The folder is no longer there.");
      }).finally(() => { if(WATCH === id) next(); });
    }, 3000);
  };
  next();
}

/* Every giving-up lands here. The screen holds nothing of the folder once it is gone:
   the panes would otherwise keep showing a folder that is no longer on disk, and every
   row in them would be a dead link. */
function showGate(why){
  clearTimeout(WATCH);
  WATCH = null;
  S.projects = [];
  S.cur = null;
  S.at = null;
  S.past = false;
  SEEN = "";
  const line = $("why");
  line.textContent = why || "";
  line.hidden = !why;
  $("gate").hidden = false;
  $("app").hidden = true;
  startAbout();
}

export async function boot(){
  try {
    const r = await fetch(url("_index"));
    if(!r.ok) throw new Error(r.status);
    const index = await r.json();
    SEEN = signature(index);
    buildProjects(index);
    $("gate").hidden = true;
    $("app").hidden = false;
    /* The saved sizes can only be measured against the window once the panes are on
       screen. Before this line they have no size to compare with. */
    fitPanes();
    layout();
    closeTerms();
    pickProject(0);
    watch();
  } catch {
    showGate();
  }
}

/* Shown once: the start screen may stand again when a folder goes missing. */
function startAbout(){
  if(!$("about").childElementCount) showAbout($("about")).catch(() => {});
}

/* Nothing records the folder, so it is handed over at launch or picked here, and can
   be changed again at any time without anything being written down unless asked. */
function chooseFolder(){
  invoke("pick").then(chosen => {
    if(!chosen) return;
    /* Remembered only once it has actually been opened, and only if asked for. */
    if(PREFS.remember && PREFS.folder !== chosen){
      PREFS.folder = chosen;
      keepPrefs().catch(() => {});
    }
    boot();
  /* The folder dialog can fail to open; a press that does nothing would say less. */
  }).catch(e => { askBox("The folder could not be picked: " + e); });
}

$("pick").onclick = chooseFolder;

$("repick").onclick = chooseFolder;
