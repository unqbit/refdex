/* Addresses. What the folder calls a file, what this window must ask for, and
   what a `file:` link in a document names. */

import { S } from "./state.js";

export function dirOf(p){ const i = p.lastIndexOf("/"); return i < 0 ? "" : p.slice(0, i); }

export function base(p){ return p.slice(p.lastIndexOf("/") + 1); }

/* The files arrive through the app's own protocol, which the Windows webview spells as a
   host name. */
const BASE = "http://refdex.localhost/";

export function url(path){ return BASE + path.split("/").map(encodeURIComponent).join("/"); }

/* Letters from a whole path of the machine rather than a place in the folder. A road of
   its own, because what comes back over it is never framed and never raw bytes. */
export function letters(path){ return BASE + "_letters/" + encodeURIComponent(path); }

/* `file:///C:/x/y` is a path written the long way. Only the plain shape is read: a host
   between the slashes names a machine on the network, not a file of this one.
   A space is kept. It is a character of the name here — half the folders of this system
   have one — and dropping it the way the scheme test does would name another file. */
export function filePath(u){
  const m = /^file:\/\/\/([^?#]+)/i.exec(u.replace(/[\u0000-\u001f\u007f]/g, "").trim());
  if(!m) return null;
  let p;
  try { p = decodeURIComponent(m[1]); } catch { return null; }
  if(p.indexOf("\u0000") >= 0) return null;
  return /^[A-Za-z]:/.test(p) ? p.replace(/\//g, "\\") : "/" + p.replace(/^\/+/, "");
}

/* The picked folder is one folder, and every path on this screen is written against it.
   A whole path that lands inside it names the same file as the short one, so it is
   turned back into the short one and takes the same road as any link.
   Case is folded because that is this system's rule for names; where `A` and `a` are
   two different files this would have to ask the folder instead of deciding here. */
export function homeOf(path){
  if(!S.dir) return null;
  const flat = x => x.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
  const base = flat(S.dir);
  if(flat(path).indexOf(base + "\\") !== 0) return null;
  return path.replace(/\\/g, "/").slice(base.length + 1);
}

/* A link spells a space as `%20`, so each part is read back to the name on disk. A part
   that does not decode, a bare `100%` among them, is already that name. */
export function resolvePath(dir, href){
  const parts = dir ? dir.split("/") : [];
  href.split("/").forEach(seg => {
    if(seg === "." || seg === "") return;
    if(seg === "..") parts.pop();
    else {
      try { parts.push(decodeURIComponent(seg)); } catch { parts.push(seg); }
    }
  });
  return parts.join("/");
}

/* The names this screen looks for, matched without regard to case: the disk this runs on
   does not tell CLAUDE.md and claude.md apart, so neither does the match. */
export function named(path, name){
  return base(path).toUpperCase() === name;
}

/* Documents come from the small server beside this page. Search runs on every keystroke
   and uses the kept copy; opening a document asks the server again. */
export function textOf(d, fresh){
  if(d.text != null && !fresh) return Promise.resolve(d.text);
  return fetch(url(d.path)).then(r => {
    if(!r.ok) throw new Error(r.status);
    return r.text();
  }).then(t => { d.text = t; return t; });
}
