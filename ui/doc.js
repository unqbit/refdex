/* The right panel: the document being read, and every link in it held so that
   nothing follows itself out of this window. */

import { invoke } from "./bridge.js";
import { showFile } from "./file.js";
import { flash, icon } from "./icons.js";
import { dataPicture, mdToHtml } from "./refmark.js";
import { unfold } from "./panes.js";
import { dirOf, filePath, homeOf, named, resolvePath, textOf, url } from "./paths.js";
import { pickProject } from "./project.js";
import { $, S, askBox, copyText, hear, shortPath, tell } from "./state.js";
import { showTab } from "./tabs.js";
import { runCommand } from "./term.js";

/* The words a fence may carry for a shell. Any other language is something to copy,
   not a line to type — a folder tree or a table would otherwise look like a command. */
export const SHELL = { bash: 1, sh: 1, shell: 1, zsh: 1, fish: 1,
                       powershell: 1, pwsh: 1, ps1: 1, cmd: 1, bat: 1, batch: 1 };

/* Going back is the link at the top of every document, not a button. */
export function openDoc(d, term, quiet){
  /* Opening a document is asking to read it, so the right panel comes back for it.
     A save redrawing it, or a project's front page put up on its own, is not. */
  if(!quiet) unfold("doc");
  /* The same document redrawn is the one you were already reading — a save three
     seconds ago, not a move. The place in it is yours and is kept. */
  const same = S.at?.path === d.path && !S.past;
  const place = same ? $("doc").scrollTop : 0;
  S.at = d;
  S.past = false;
  CSS.highlights.delete("found");
  $("docpath").textContent = shortPath(d);
  /* A move to another document is told; redrawing the same one is not, or HISTORY would
     throw an opened change back to the list. */
  if(!same) tell("doc");
  /* Returned so a caller that meant a place inside the document can wait for it. */
  return textOf(d, true).then(t => {
    if(S.at !== d) return;
    $("mdbody").innerHTML = mdToHtml(t);
    if(term) highlight($("mdbody"), term);
    wire(dirOf(d.path));
    $("doc").scrollTop = place;
  }).catch(err => {
    /* A file can go between the moment it was listed and the moment it is asked for.
       Saying so beats leaving the last document under this one's name, and a file the
       app refuses to hold is a different answer from one that is gone. */
    if(S.at !== d) return;
    $("mdbody").innerHTML = "";
    const p = document.createElement("p");
    p.className = "empty";
    const why = String(err?.message);
    p.textContent = why === "413"
      ? "This document is too large to show here. Open it in an editor."
      : why === "415"
      ? "This document is not UTF-8. Save it as UTF-8 and it will be read."
      : "This document could not be read. It may have been moved or removed.";
    $("mdbody").appendChild(p);
  });
}

/* Marks the search word in what is on screen. The marks are painted over the words, not
   put into the page: only text is searched, so the word is never found inside a link's
   address, and the drawn document stays exactly as drawn. */
function highlight(root, term){
  const re = new RegExp(RegExp.escape(term), "gi");
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const ranges = [];
  for(let n; (n = walk.nextNode());){
    for(const m of n.nodeValue.matchAll(re)){
      const r = new Range();
      r.setStart(n, m.index);
      r.setEnd(n, m.index + m[0].length);
      ranges.push(r);
    }
  }
  CSS.highlights.set("found", new Highlight(...ranges));
}

/* A link with nowhere to go. The href goes with it: dimming a live link only makes it
   look safe to press. */
export function dead(a, why){
  a.removeAttribute("href");
  /* A link wired a moment earlier keeps its handler, and would still be followed. */
  a.onclick = null;
  a.className = "dead";
  a.title = why;
}

/* A link out of the folder. The address stays on it, so it can be read, copied and
   followed the way any link is — it just opens in the machine's own browser instead of
   here. The app refuses to leave its own page in any case, so a click that slips past
   this lands nowhere rather than somewhere. */
function outward(a, href){
  a.className = "out";
  a.title = "opens in your browser — " + href;
  a.onclick = e => {
    e.preventDefault();
    askBox(`This link leaves the folder.\n\n${href}\n\nOpen it in your browser?`, "Open")
      .then(yes => {
        if(!yes) return;
        invoke("open_external", { url: href }).catch(err => {
          a.title = String(err);
          a.className = "dead";
        });
      });
  };
}

export function wire(dir){
  wireTools($("mdbody"));
  wireLinks(dir, $("mdbody"));
}

/* A command sits in the text that explains it, with its buttons beside it. So nothing
   has to be registered, and no file has to carry a name this screen knows. The same for
   a document and for what the AI wrote: a block of shell is run the same way wherever
   it stands, by the person pressing it, in the project's terminal. A shell of its own
   is chosen from the COMMANDS list, where the commands kept running are gathered. */
export function wireTools(root){
  root.querySelectorAll("pre[data-lang]").forEach(pre => {
    const body = pre.querySelector("code").textContent;
    const tools = document.createElement("div");
    tools.className = "tools";
    if(SHELL[pre.getAttribute("data-lang")]) tools.appendChild(sendButton(body));
    tools.appendChild(copyButton(body));
    pre.appendChild(tools);
  });
}

/* The two buttons every command carries, wherever it is listed — the same words
   everywhere, so a press means one thing. */
export function sendButton(body){
  const run = document.createElement("button");
  run.innerHTML = icon("send");
  run.setAttribute("aria-label", "Send to the terminal");
  run.title = "Send to the terminal";
  run.onclick = () => { runCommand(body); };
  return run;
}

export function copyButton(body){
  const copy = document.createElement("button");
  copy.className = "aside";
  copy.innerHTML = icon("copy");
  copy.setAttribute("aria-label", "Copy");
  copy.title = "Copy";
  copy.onclick = () => { copyText(body, () => { flash(copy); }); };
  return copy;
}

/* What a rendered document needs wherever it is put on the page: its pictures found,
   and every link held so that nothing follows itself out of this window. */
/* `stay`: links in an AI answer open without moving the project on the left — the
   conversation follows the project, and would be taken away from under the reader. */
export function wireLinks(dir, root, stay){
  /* A picture that does not arrive says so itself, the way it does in any browser, and
     the words the document wrote for it stand in. Keeping a list of what is in the
     folder only to ask it the same question would be this app answering for the page. */
  root.querySelectorAll("img[data-src]").forEach(img => {
    img.onerror = function(){
      const alt = document.createTextNode("[" + (this.alt || "image") + "]");
      if(this.parentNode) this.parentNode.replaceChild(alt, this);
    };
    /* A picture carried in the address itself is already whole — resolving it against
       the document's folder would make a path out of what is not one. */
    const at = img.getAttribute("data-src");
    img.src = dataPicture(at) ? at : url(resolvePath(dir, at));
    img.style.maxWidth = "100%";
  });
  root.querySelectorAll("a[href]").forEach(a => {
    const href = a.getAttribute("href");
    /* A link may carry a heading anchor. The anchor is dropped: the pane has no
       scroll target for it, but the document it names is still the right one. */
    const bare = href.split("#")[0];
    /* Nothing is followed where it points. A link that leaves the folder would take
       this window with it — there is no address bar and no way back — and a page from
       the folder would then run where this page runs. */
    if(/^[a-z]+:/i.test(href)){ outward(a, href); return; }
    reach(a, resolvePath(dir, bare), stay);
  });
  /* A `file:` link names a path instead of a place in the folder. Inside the folder it
     is the short path written long, and it takes the same road. Outside, only letters
     come over: a page is never framed from out there, because a framed page runs its
     own script and the folder is the edge this app keeps. */
  root.querySelectorAll("a[data-file]").forEach(a => {
    const whole = filePath(a.getAttribute("data-file"));
    if(!whole){ dead(a, "file: that does not name a path of this machine"); return; }
    const near = homeOf(whole);
    if(near !== null){ reach(a, near, stay); return; }
    if(/\.html?$/i.test(whole)){
      dead(a, "a page is opened only from the picked folder");
      return;
    }
    a.href = "#";
    a.title = "opens in the File tab — " + whole;
    a.onclick = e => { e.preventDefault(); showTab("file"); showFile(whole, true); };
  });
}

/* A file of the folder that is not a document, in the `File` slot. */
export function openInFile(path){
  showTab("file");
  showFile(path);
}

/* A place in the folder, wired to the link that points at it: the document panel for a
   document, the `File` slot for anything else. */
function reach(a, path, stay){
  if(!/\.md$/i.test(path)){
    a.href = "#";
    a.title = "opens in the File tab — " + path;
    a.onclick = e => { e.preventDefault(); openInFile(path); };
    return;
  }
  if(!openPath(path, null, stay, true)){ dead(a, "not in the picked folder"); return; }
  a.href = "#";
  a.onclick = e => {
    e.preventDefault();
    openPath(path, null, stay);
  };
}

/* A document is found by its path at the moment it is asked for. Every listing of the
   folder makes new objects, so one held since an earlier listing names a project that
   is no longer in the list. `look` only asks whether it is there. */
export function openPath(path, term, stay, look){
  let hit = null;
  S.projects.forEach(p => {
    p.docs.forEach(d => { if(d.path === path) hit = { p, d }; });
  });
  if(!hit || look) return !!hit;
  if(!stay && S.cur !== hit.p) pickProject(S.projects.indexOf(hit.p));
  openDoc(hit.d, term);
  return true;
}

/* A project picked opens on its front page; the folder read again reopens the document
   that was in front. The front page is the project's own README, never a list this app
   invents. CLAUDE is the fallback, but it is a rules file and tends to link little. */
hear("project", p => {
  if(p.reopen){ openDoc(p.reopen, null, true); return; }
  let entry = null;
  ["README.MD", "CLAUDE.MD"].forEach(name => {
    if(entry) return;
    /* At the project's own root, not wherever one happens to sit deeper down. */
    S.cur.docs.forEach(d => {
      if(dirOf(d.path) === S.cur.root && named(d.path, name)) entry = d;
    });
  });
  if(!entry && S.cur.docs.length) entry = S.cur.docs[0];
  if(entry){ openDoc(entry, null, true); return; }
  /* An empty folder is the one place the app has to speak for itself: there is no
     document here to say what belongs here. Written as markdown so the renderer
     that draws every other page draws this one too. */
  S.at = null;
  $("docpath").textContent = "";
  $("mdbody").innerHTML = mdToHtml(
    "## Nothing to read here\n\n" +
    "A folder becomes a project the moment it holds one `.md`. Nothing has to be named, " +
    "but two names do have a meaning here.\n\n" +
    "| Put this | and it becomes |\n| :--- | :--- |\n" +
    "| `README.md` | the document the project opens with |\n" +
    "| `CLAUDE.md` | what opens when there is no README |\n" +
    "| any `.md` with a shell code block | a command you can type into the terminal from where it is written |\n" +
    "| a link to a page or a text file | something the File tab opens |\n\n" +
    "Nothing is written back. Documents are read from the folder every time."
  );
});
