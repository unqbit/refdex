/* The middle panel's tab strip: one tab shows at a time. */

import { FOLD, fold, unfold } from "./panes.js";
import { $, tell } from "./state.js";

const TABS = [...$("tabs").querySelectorAll("[role=tab]")];

export function showTab(name){
  /* Whatever asks for a tab wants to see it, so the middle panel comes back for it. */
  unfold("mid");
  document.querySelectorAll("#tabs [data-tab], #rail [data-tab]").forEach(b => {
    b.classList.toggle("on", b.getAttribute("data-tab") === name);
  });
  /* Only the tab on show is in the Tab order; the arrows reach the others. */
  TABS.forEach(b => {
    const on = b.getAttribute("data-tab") === name;
    b.setAttribute("aria-selected", String(on));
    b.tabIndex = on ? 0 : -1;
  });
  /* A narrow strip may have the chosen tab scrolled out of sight. */
  $("tabs").querySelector(".on").scrollIntoView({ inline: "nearest", block: "nearest" });
  $("center").querySelectorAll(".tab").forEach(el => {
    el.hidden = el.getAttribute("data-tab") !== name;
  });
  /* What the tab holds is told it is on show, and fills itself and takes the focus. */
  tell("tab", { name });
}

/* The tab already showing, pressed again, puts the middle panel away; any tab on the
   strip it leaves brings it back. A terminal whose shell has ended is the one exception:
   pressed again, it starts a new shell, as the closed shell's last line says. The
   terminal marks its tab when that is so. A tab that had the focus hands it to its
   button on the rail, or the focus would go with the strip. */
document.querySelectorAll("#tabs [data-tab], #rail [data-tab]").forEach(b => {
  b.onclick = () => {
    const name = b.getAttribute("data-tab");
    if(b.classList.contains("on") && !FOLD.mid && !FOLD.doc && !b.hasAttribute("data-closed")){
      const had = b === document.activeElement;
      fold("mid");
      if(had) $("rail").querySelector(`[data-tab="${name}"]`).focus();
      return;
    }
    showTab(name);
  };
});

/* Left and Right step to the next tab, Home and End to the ends, and each shows its tab
   as a press would. The focus stays on the tab, not on what the tab opens. */
$("tabs").querySelector("[role=tablist]").addEventListener("keydown", e => {
  const i = TABS.indexOf(e.target);
  const to = { ArrowLeft: i - 1, ArrowRight: i + 1, Home: 0, End: TABS.length - 1 }[e.key];
  if(i < 0 || to === undefined) return;
  e.preventDefault();
  const b = TABS[(to + TABS.length) % TABS.length];
  if(!b.classList.contains("on")) b.click();
  b.focus();
});

/* A narrow middle panel holds fewer tab names than there are, with no bar to scroll by.
   The wheel moves along the strip instead. */
$("tabs").addEventListener("wheel", function(e){
  if(!e.deltaY || e.deltaX) return;
  this.scrollLeft += e.deltaY;
  e.preventDefault();
}, { passive: false });
