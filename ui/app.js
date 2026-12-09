import { drawTalk } from "./ai.js";
import { invoke } from "./bridge.js";
import { openDoc, wireLinks } from "./doc.js";
import { showFile } from "./file.js";
import { boot } from "./folder.js";
import { mdToHtml } from "./refmark.js";
import { FOLD, WANT, fitPanes, loadPanes, wearFold } from "./panes.js";
import { PREFS, loadPrefs, openSheet } from "./prefs.js";
import { pickProject } from "./project.js";
import { runSearch } from "./search.js";
import { $, S } from "./state.js";
import { showTab } from "./tabs.js";
import { TALK } from "./talk.js";
import { TERMS, termWired } from "./term.js";
import "./commands.js";
import "./history.js";

/* The menu the webview puts under the right button is a browser's menu: back, reload,
   save as, print, inspect. This screen is none of those things — it has no address to go
   back to and nothing here is a page to save — and offering them says it is. A box typed
   into and selected text keep it, since there it cuts, copies and pastes. The terminal
   keeps its own right button, which pastes, and that handler runs first — only once a
   shell is there to paste into: before that the pane is empty. */
document.addEventListener("contextmenu", e => {
  if(termWired && $("term").contains(e.target)) return;
  if(e.target.closest("input, textarea, [contenteditable]") || !getSelection().isCollapsed) return;
  e.preventDefault();
});

loadPanes();

wearFold();

loadPrefs().then(boot);

/* One name on the window, so the running screen can be read and driven from the
   devtools. Nothing in the app reads it; it is how this screen is checked. */
window.refdex = { S, PREFS, TERMS, TALK, WANT, FOLD, invoke, mdToHtml, showTab, openDoc, pickProject, drawTalk, wireLinks, showFile, runSearch, openSheet, fitPanes };
