/* The three panels, the boundaries between them, and the width each was dragged
   to. */

import { icon } from "./icons.js";
import { $ } from "./state.js";

$("side").innerHTML = icon("panel");
$("docside").innerHTML = icon("panel");

$("side").onclick = () => { fold("left"); };
$("docside").onclick = () => { fold("doc"); };

/* The tabs on the rail, drawn rather than named: a name stood on end reads badly. The
   strip wears the same marks before its names, so the rail is already known when the
   middle folds into it. */
const RAILTABS = { search: "search", hist: "commit", ai: "chat", term: "terminal", file: "file" };
$("rail").querySelectorAll("[data-tab]").forEach(b => {
  b.innerHTML = icon(RAILTABS[b.getAttribute("data-tab")]);
});
$("tabs").querySelectorAll("[data-tab]").forEach(b => {
  b.insertAdjacentHTML("afterbegin", icon(RAILTABS[b.getAttribute("data-tab")]));
});

/* With the left panel away, its commands are still a press away: the panel's own list
   becomes a popover that the rail's button opens beside it, so every row keeps its
   buttons and its running time. A row that takes you elsewhere closes it, since the
   rail goes with the press. */
$("railcmds").innerHTML = icon("play");
$("shortcuts").addEventListener("click", e => {
  if(!$("shortcuts").matches(":popover-open")) return;
  if(e.target.closest(".what") || e.target.closest("li.cmd button:not(.own):not(.aside)")){
    $("shortcuts").hidePopover();
  }
});

/* Ctrl+B for the left panel, Ctrl+Alt+B for the right, as in most editors. Not inside
   the terminal, where Ctrl+B belongs to the shell. */
document.addEventListener("keydown", e => {
  if(!e.ctrlKey || e.shiftKey || e.metaKey || e.key.toLowerCase() !== "b") return;
  if($("app").hidden || $("term").contains(document.activeElement)) return;
  e.preventDefault();
  fold(e.altKey ? "doc" : "left");
});

/* The panes are dragged by strips laid over the grid gaps. A gap is one pixel wide,
   which is too thin to catch, so the strips are wider than what they sit on. */
const PANES = "refdex-panes";

function tracks(prop){
  return getComputedStyle($("app"))[prop].split(" ").map(parseFloat);
}

/* Reads one of the pane variables off the stylesheet, so the numbers live in one
   place and the script does not carry a second copy of them. */
function pxVar(name){
  return parseFloat(getComputedStyle($("app")).getPropertyValue(name)) || 0;
}

function setPane(name, px){
  $("app").style.setProperty(name, px + "px");
}

export function layout(){
  if($("app").hidden) return;
  const box = $("app").getBoundingClientRect();
  const cols = tracks("gridTemplateColumns");
  const rows = tracks("gridTemplateRows");
  const a = $("gripA"), b = $("gripB"), c = $("gripC");
  a.style.left = (cols[0] - 3) + "px"; a.style.top = "0"; a.style.height = box.height + "px";
  b.style.left = (cols[0] + cols[1] - 2) + "px"; b.style.top = "0"; b.style.height = box.height + "px";
  c.style.top = (rows[0] - 3) + "px"; c.style.left = "0"; c.style.width = cols[0] + "px";
  /* What a reader of the screen hears each boundary stand at. */
  value(a, cols[0], box.width);
  value(b, cols[1], box.width);
  value(c, rows[0], box.height);
}

function value(el, now, most){
  el.setAttribute("aria-valuenow", String(Math.round(now)));
  el.setAttribute("aria-valuemax", String(Math.round(most)));
}

/* Two numbers stand behind every boundary: the width the person dragged it to, and the
   width that fits the window as it is now. Keeping only the second is what lost the
   first — a window narrowed far enough wrote the squeezed width over the chosen one,
   and widening it again had nothing to go back to, so the document pane took all of it.
   Only the chosen widths are written down; the fitted ones are worked out each time. */
export const WANT = { c1: 0, c2: 0, r1: 0 };

/* Each of the three panels can be put away. The middle one leaves a rail of its tabs,
   so there is always a place to open things again from. The middle and the right are
   never away together: one of them is what the window is for. */
export const FOLD = { left: false, mid: false, doc: false };

/* Flips one panel. Refused when it would leave neither the middle nor the right. */
export function fold(which){
  if(which === "mid" && !FOLD.mid && FOLD.doc) return;
  if(which === "doc" && !FOLD.doc && FOLD.mid) return;
  FOLD[which] = !FOLD[which];
  wearFold();
  savePanes();
}

/* Brings a panel back because something is being shown in it. */
export function unfold(which){
  if(FOLD[which]) fold(which);
}

export function wearFold(){
  /* A panel away takes the boundary beside it along. The width it had is not
     forgotten — it is simply not used while it is away. */
  $("projects").hidden = FOLD.left;
  /* Away, the commands list is a popover the rail opens; out, it is a panel again.
     Taking the attribute off closes it, so any fold closes an open one. */
  $("shortcuts").removeAttribute("popover");
  if(FOLD.left) $("shortcuts").popover = "auto";
  $("doc").hidden = FOLD.doc;
  $("gripA").hidden = FOLD.left;
  $("gripC").hidden = FOLD.left;
  $("gripB").hidden = FOLD.mid || FOLD.doc;
  $("app").classList.toggle("fold-mid", FOLD.mid);
  $("app").classList.toggle("fold-doc", FOLD.doc);
  $("rail").hidden = !FOLD.mid;
  /* The window's own buttons stand with the tabs: on the strip, or on the rail while the
     strip is away. */
  const strip = $("tabs"), rail = $("rail");
  $("railcmds").hidden = !FOLD.left;
  if(FOLD.mid){
    rail.insertBefore($("side"), rail.firstChild);
    rail.appendChild($("prefs"));
  } else {
    strip.insertBefore($("side"), strip.firstChild);
    strip.insertBefore($("prefs"), $("docside"));
  }
  $("side").classList.toggle("shut", FOLD.left);
  named($("side"), FOLD.left ? "Show the left panels" : "Hide the left panels");
  $("docside").classList.toggle("shut", FOLD.doc);
  $("docside").hidden = FOLD.mid;
  named($("docside"), FOLD.doc ? "Show the document" : "Hide the document");
  fitPanes();
  layout();
}

function named(b, name){
  b.setAttribute("aria-label", name);
  b.title = name;
}

function savePanes(){
  try {
    localStorage.setItem(PANES, JSON.stringify({
      c1: WANT.c1, c2: WANT.c2, r1: WANT.r1,
      shutLeft: FOLD.left, shutMid: FOLD.mid, shutDoc: FOLD.doc
    }));
  } catch { /* storage turned off; the panes just start at their defaults */ }
}

/* Back to the widths the stylesheet gives and every panel out. The chosen widths are
   dropped rather than set to what shows now, so a narrow window does not write its
   squeeze down as the new default. */
export function resetPanes(){
  ["--c1", "--c2", "--r1"].forEach(n => { $("app").style.removeProperty(n); });
  WANT.c1 = WANT.c2 = WANT.r1 = 0;
  FOLD.left = FOLD.mid = FOLD.doc = false;
  wearFold();
  savePanes();
}

/* A saved size that cannot be read must not keep the app from opening. */
export function loadPanes(){
  try {
    const v = JSON.parse(localStorage.getItem(PANES) || "null");
    if(v){
      if(v.c1 > 0) WANT.c1 = v.c1;
      if(v.c2 > 0) WANT.c2 = v.c2;
      if(v.r1 > 0) WANT.r1 = v.r1;
      FOLD.left = !!v.shutLeft;
      FOLD.doc = !!v.shutDoc;
      FOLD.mid = !!v.shutMid && !FOLD.doc;
    }
  } catch { }
  fitPanes();
}

/* Sizes are kept in pixels, so a layout saved on a big window can be bigger than the
   window it is read back into. Left alone it pushes a pane out of the frame and takes
   the boundary that would bring it back with it. Both axes, for the same reason. */
export function fitPanes(){
  if($("app").hidden) return;
  const box = $("app").getBoundingClientRect();
  if(box.width <= 0 || box.height <= 0) return;
  /* The gaps between the panes take room the tracks cannot have. Leaving them out of
     the sum puts the last pane a couple of pixels past the edge. */
  const gaps = getComputedStyle($("app"));
  const wide = box.width - (parseFloat(gaps.columnGap) || 0) * 2;
  const tall = box.height - (parseFloat(gaps.rowGap) || 0);
  const cols = tracks("gridTemplateColumns");
  const rows = tracks("gridTemplateRows");
  /* Nothing chosen yet: what the stylesheet asked for is what was wanted. Read before
     anything below narrows it, so a window too small to hold the defaults does not
     have its own squeeze recorded as a choice. */
  if(!WANT.c1) WANT.c1 = cols[0];
  if(!WANT.c2) WANT.c2 = cols[1];
  if(!WANT.r1) WANT.r1 = rows[0];
  /* A panel away leaves only what still stands beside the left one to make room for:
     the rail the middle shrinks to, and nothing at all for the right. */
  const lo = pxVar("--min-left"), doc = pxVar("--min-doc");
  const mid = FOLD.mid ? pxVar("--rail") : pxVar("--min-mid");
  const right = FOLD.doc ? 0 : doc;
  const c1 = FOLD.left ? 0 : clamp(WANT.c1, lo, Math.max(lo, wide - mid - right));
  setPane("--c1", c1);
  if(!FOLD.mid && !FOLD.doc) setPane("--c2", clamp(WANT.c2, mid, Math.max(mid, wide - c1 - doc)));
  const row = pxVar("--min-row");
  setPane("--r1", clamp(WANT.r1, row, Math.max(row, tall - row)));
}

/* `at` is where the boundary stands now, in the pointer's terms, so an arrow key moves
   it through the same `move` a drag does, and is saved the same way. */
function grip(el, move, at){
  el.addEventListener("pointerdown", e => {
    e.preventDefault();
    el.setPointerCapture(e.pointerId);
    const box = $("app").getBoundingClientRect();
    const onMove = ev => { move(ev, box); layout(); };
    const onUp = ev => {
      el.releasePointerCapture(ev.pointerId);
      el.removeEventListener("pointermove", onMove);
      el.removeEventListener("pointerup", onUp);
      savePanes();
    };
    el.addEventListener("pointermove", onMove);
    el.addEventListener("pointerup", onUp);
  });
  const keys = el.classList.contains("h") ? { ArrowUp: -16, ArrowDown: 16 }
                                          : { ArrowLeft: -16, ArrowRight: 16 };
  el.addEventListener("keydown", e => {
    const by = keys[e.key];
    if(!by) return;
    e.preventDefault();
    const box = $("app").getBoundingClientRect();
    const to = at(box) + by;
    move({ clientX: to, clientY: to }, box);
    layout();
    savePanes();
  });
}

function clamp(v, lo, hi){ return v < lo ? lo : (v > hi ? hi : v); }

grip($("gripA"), (ev, box) => {
  const cols = tracks("gridTemplateColumns");
  const lo = pxVar("--min-left");
  /* With a panel away, the one that stretches gives the room and nothing else moves. */
  if(FOLD.mid || FOLD.doc){
    const keep = FOLD.mid ? pxVar("--rail") + pxVar("--min-doc") : pxVar("--min-mid");
    WANT.c1 = clamp(ev.clientX - box.left, lo, Math.max(lo, box.width - keep));
    setPane("--c1", WANT.c1);
    return;
  }
  /* The two left panes share what they had: this boundary moves width between them
     and leaves the document pane where it is. */
  const pair = cols[0] + cols[1];
  const mid = pxVar("--min-mid");
  const c1 = clamp(ev.clientX - box.left, lo, Math.max(lo, pair - mid));
  WANT.c1 = c1;
  WANT.c2 = pair - c1;
  setPane("--c1", c1);
  setPane("--c2", pair - c1);
}, box => box.left + tracks("gridTemplateColumns")[0]);

grip($("gripC"), (ev, box) => {
  const row = pxVar("--min-row");
  WANT.r1 = clamp(ev.clientY - box.top, row, Math.max(row, box.height - row));
  setPane("--r1", WANT.r1);
}, box => box.top + tracks("gridTemplateRows")[0]);

grip($("gripB"), (ev, box) => {
  const cols = tracks("gridTemplateColumns");
  const wide = ev.clientX - box.left - cols[0];
  const mid = pxVar("--min-mid"), doc = pxVar("--min-doc");
  WANT.c2 = clamp(wide, mid, Math.max(mid, box.width - cols[0] - doc));
  setPane("--c2", WANT.c2);
}, box => {
  const cols = tracks("gridTemplateColumns");
  return box.left + cols[0] + cols[1];
});

window.addEventListener("resize", () => {
  fitPanes();
  layout();
});
