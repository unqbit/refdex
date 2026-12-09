/* The `FILE` tab — one slot, holding whatever a document last linked to. */

import { icon } from "./icons.js";
import { letters, url } from "./paths.js";
import { $, hear } from "./state.js";

/* One slot, and the ways into it are a link written in a document and the line of a
   file the AI wrote. What is opened replaces what was there, so nothing piles up that
   has to be closed again.
   The folder is read, never run: whatever arrives is put on the page as letters. */
export function showFile(path, outside){
  $("filepath").textContent = path;
  $("fileshut").hidden = false;
  const mine = path;
  function put(node){
    node.id = "wbody";
    $("wbody").replaceWith(node);
  }
  function say(words){
    const box = document.createElement("div");
    box.className = "empty";
    box.textContent = words;
    put(box);
  }
  /* A page is not read here and put on this screen — it is handed to a frame with no
     origin of its own, so what is written in it cannot reach the app or this folder. */
  if(!outside && /\.html?$/i.test(path)){
    const frame = document.createElement("iframe");
    frame.setAttribute("sandbox", "allow-scripts");
    frame.src = url(path);
    put(frame);
    return;
  }
  /* A picture is a picture wherever the link to it was written: read as letters it would
     come back as a run of broken characters. Out of the folder it stays unread, because
     only letters come over that road. */
  if(!outside && /\.(png|jpe?g|gif|webp|svg|avif|bmp)$/i.test(path)){
    const img = document.createElement("img");
    img.src = url(path);
    img.alt = path;
    const hold = document.createElement("div");
    hold.className = "shot";
    hold.appendChild(img);
    put(hold);
    return;
  }
  say("Reading…");
  fetch(outside ? letters(path) : url(path)).then(r => {
    if(!r.ok) throw new Error(String(r.status));
    return r.text();
  }).then(text => {
    /* Another file may have been asked for while this one was being read. */
    if($("filepath").textContent !== mine) return;
    const pre = document.createElement("pre");
    pre.textContent = text;
    put(pre);
  }).catch(() => {
    if($("filepath").textContent !== mine) return;
    say("This one is not shown here — it is not UTF-8, it is too big, "
      + "or it is not there.");
  });
}

/* The slot belongs to the folder, not to one project in it. */
function clearFile(){
  $("filepath").textContent = "";
  $("fileshut").hidden = true;
  const box = document.createElement("div");
  box.className = "empty";
  box.id = "wbody";
  box.textContent = "Nothing opened. A link in a document opens it here.";
  $("wbody").replaceWith(box);
}

/* The slot holds one thing and the next one replaces it, but a page left there goes on
   running. Putting it away takes the frame out of the screen, which ends it. */
$("fileshut").innerHTML = icon("x");

$("fileshut").setAttribute("aria-label", "Close");

$("fileshut").title = "Close";

$("fileshut").onclick = clearFile;

/* What FILE shows belongs to the project it was opened from. */
hear("project", p => { if(!p.same) clearFile(); });
