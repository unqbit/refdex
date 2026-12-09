/* Refmark — Markdown to HTML, read the way the CommonMark standard reads it, with three
   additions from GitHub's: tables, task lists and `~~` strikethrough. It reads letters
   and returns letters: it imports nothing and keeps no state of whoever calls it, so any
   page can use it as it is.

   The standard reads in two passes. The first splits the lines into blocks — headings,
   paragraphs, quotes, lists, code — by keeping a stack of the blocks still open and asking
   each line which of them it carries on. The second reads the letters inside each block
   and pairs its marks: which `*` closes which, which `]` ends which `[`. Doing either by
   pattern alone gets the common cases and breaks the rest, and the rest is exactly what
   the standard spells out.

   One place differs on purpose. HTML written in a document is shown as letters, never
   run: a document is read, and the page showing it may be able to do far more than
   show it. Comments are dropped, as a browser would drop them. */

/* The quote is escaped along with the tag characters. A link target lands inside an
   attribute, so leaving it raw lets a document close the attribute and open an event
   handler of its own, which then runs in this page. */
const ESCAPES = { "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;" };
function esc(s){
  return s.replace(/[&<>"]/g, c => ESCAPES[c]);
}

/* A document is read, never run. These targets would run in the page showing it. */
function safeUrl(u){
  return !/^(javascript|data|vbscript|file):/i.test(u.replace(/[\s\u0000-\u001f]/g, ""));
}

/* An address that carries the picture itself instead of naming a file. A document
   written by a tool often has its small drawings this way, and there is nowhere else
   for them to live beside the document.
   Only a picture, and only where a picture goes. Nothing here is run: a script written
   inside an SVG does not run when the SVG arrives as an `<img>`, and a type that is not
   a picture simply fails to load. */
export function dataPicture(u){
  return /^data:image\/(png|gif|jpeg|jpg|webp|avif|bmp|svg\+xml)[;,]/i
    .test(u.replace(/[\s\u0000-\u001f]/g, ""));
}

/* ---------- Letters ---------- */

const ESCAPABLE = /^[!-\/:-@\[-`{-~]$/;
const PUNCT = /^[\p{P}\p{S}]$/u;
const SPACE = /^\s$/u;
const ENTITY = /&(?:#[xX][0-9a-fA-F]{1,6}|#[0-9]{1,7}|[A-Za-z][A-Za-z0-9]{1,31});/;

/* `&copy;` is one character, and the browser already knows every name the standard
   counts. A name it does not know comes back as it went in and stays letters. A known
   name with letters after it (`&ampx;`) comes back half read, and is letters too. */
let pad = null;
function entity(s){
  if(s[1] === "#"){
    const n = s[2] === "x" || s[2] === "X" ? parseInt(s.slice(3, -1), 16) : parseInt(s.slice(2, -1), 10);
    return String.fromCodePoint(n === 0 || n > 0x10ffff || (n >= 0xd800 && n <= 0xdfff) ? 0xfffd : n);
  }
  pad ??= document.createElement("textarea");
  pad.innerHTML = s;
  const got = pad.value;
  return got === s || /[A-Za-z0-9];$/.test(got) ? s : got;
}

/* Addresses, titles and fence languages take escapes and entities as what they stand for. */
const UNESCAPE = new RegExp(String.raw`\\([!-\/:-@\[-` + "`" + String.raw`{-~])|` + ENTITY.source, "g");
function unescape(s){
  return s.replace(UNESCAPE, (all, ch) => ch ?? entity(all));
}

/* A label names the same address wherever it is used, whatever its case or spacing. Case
   is folded both ways so that `ẞ` and `SS` meet. */
function norm(label){
  return label.slice(1, -1).trim().replace(/[ \t\r\n]+/g, " ").toLowerCase().toUpperCase();
}

/* ---------- The pieces shared by links and the definitions they point at ---------- */

const LABEL = /\[(?:[^\\\[\]]|\\[\s\S]){0,999}\]/y;
const SPNL = /[ \t]*(?:\n[ \t]*)?/y;
const LINE_END = /[ \t]*(?:\n|$)/y;
const BRACED = /<(?:[^<>\n\\]|\\[\s\S])*>/y;
const TITLE = /"(?:\\[\s\S]|[^\\"])*"|'(?:\\[\s\S]|[^\\'])*'|\((?:\\[\s\S]|[^\\()])*\)/y;

function sticky(re, s, at){
  re.lastIndex = at;
  return re.exec(s);
}
function label(s, at){
  const m = sticky(LABEL, s, at);
  return m ? m[0].length : 0;
}
function skip(s, at){
  sticky(SPNL, s, at);
  return SPNL.lastIndex;
}

/* An address in angle brackets may hold spaces; a bare one ends at a space and may hold
   brackets only in pairs. Returns the address and where it ends, or null. */
function destination(s, at){
  const m = sticky(BRACED, s, at);
  if(m) return [unescape(m[0].slice(1, -1)), at + m[0].length];
  if(s[at] === "<") return null;
  let i = at, depth = 0;
  while(i < s.length){
    const c = s[i];
    if(c === "\\" && ESCAPABLE.test(s[i + 1] ?? "")) i += 2;
    else if(c === "("){ if(++depth > 32) return null; i++; }
    else if(c === ")"){ if(depth < 1) break; depth--; i++; }
    else if(/[\x00-\x20\x7f]/.test(c)) break;
    else i++;
  }
  if((i === at && s[i] !== ")") || depth !== 0) return null;
  return [unescape(s.slice(at, i)), i];
}

function title(s, at){
  const m = sticky(TITLE, s, at);
  return m ? [unescape(m[0].slice(1, -1)), at + m[0].length] : null;
}

/* `[name]: address "title"` at the head of a paragraph. Returns how much it took, or 0.
   The first definition of a name wins. */
function reference(s, refs){
  const n = label(s, 0);
  if(!n || s[n] !== ":") return 0;
  const d = destination(s, skip(s, n + 1));
  if(!d) return 0;
  const before = d[1];
  let at = skip(s, before), t = null;
  if(at !== before) t = title(s, at);
  at = t ? t[1] : before;
  if(!sticky(LINE_END, s, at)){
    if(!t || !sticky(LINE_END, s, before)) return 0;
    t = null;
  }
  const key = norm(s.slice(0, n));
  if(!key) return 0;
  if(!(key in refs)) refs[key] = { url: d[0], title: t ? t[0] : "" };
  return LINE_END.lastIndex;
}

/* ---------- Pass one: blocks ---------- */

class Node {
  constructor(t, props){
    this.t = t;
    this.parent = this.first = this.last = this.prev = this.next = null;
    Object.assign(this, props);
  }
  append(c){
    c.unlink();
    c.parent = this;
    if(this.last){ this.last.next = c; c.prev = this.last; } else this.first = c;
    this.last = c;
    return c;
  }
  unlink(){
    if(this.prev) this.prev.next = this.next; else if(this.parent) this.parent.first = this.next;
    if(this.next) this.next.prev = this.prev; else if(this.parent) this.parent.last = this.prev;
    this.parent = this.prev = this.next = null;
  }
  after(s){
    s.unlink();
    s.parent = this.parent;
    s.prev = this;
    s.next = this.next;
    if(this.next) this.next.prev = s; else if(this.parent) this.parent.last = s;
    this.next = s;
  }
  *kids(){
    for(let c = this.first; c; c = c.next) yield c;
  }
}

const THEMATIC = /^(?:\*[ \t]*){3,}$|^(?:_[ \t]*){3,}$|^(?:-[ \t]*){3,}$/;
const ATX = /^#{1,6}(?:[ \t]+|$)/;
const FENCE = /^`{3,}(?!.*`)|^~{3,}/;
const FENCE_END = /^(?:`{3,}|~{3,})(?=[ \t]*$)/;
const SETEXT = /^(?:=+|-+)[ \t]*$/;
const BULLET = /^[*+-]/;
const ORDERED = /^(\d{1,9})([.)])/;
const MAYBE = /^[#`~*+_=<>0-9|:-]/;
const ACCEPTS = new Set(["code", "comment", "para", "table"]);
const CONTAINS = { document: t => t !== "item", quote: t => t !== "item", item: t => t !== "item",
                   list: t => t === "item" };

/* The bars at the two ends of a row are optional, so they come off before counting.
   A bar written `\|` is a letter in its cell, not the edge of one. */
function cells(row){
  let s = row.trim();
  if(s.startsWith("|")) s = s.slice(1);
  if(s.endsWith("|") && !s.endsWith("\\|")) s = s.slice(0, -1);
  return s.split(/(?<!\\)\|/);
}

/* The row of dashes under a table's head. A colon at an end of a cell says which way that
   column is set; left is where a cell sits anyway. */
function delimiters(line){
  const s = line.trim();
  if(!s.includes("-") || !/^\|?[ \t]*:?-+:?[ \t]*(\|[ \t]*:?-+:?[ \t]*)*\|?$/.test(s)) return null;
  return cells(s).map(c => {
    c = c.trim();
    const l = c[0] === ":", r = c.at(-1) === ":";
    return l && r ? "center" : r ? "right" : "";
  });
}

function parse(src){
  const doc = new Node("document", { open: true, line: 0, end: 0 });
  const refs = Object.create(null);
  let tip = doc, oldtip = doc, lastMatched = doc, allClosed = true;
  let line = "", lineNo = 0, offset = 0, column = 0, partialTab = false;
  let nextNonspace = 0, nextNonspaceColumn = 0, indent = 0, indented = false, blank = false;

  /* Where the next letter is, counting a tab to the next stop of four. */
  function findNextNonspace(){
    let i = offset, cols = column, c;
    while((c = line[i]) === " " || c === "\t"){
      cols += c === " " ? 1 : 4 - (cols % 4);
      i++;
    }
    blank = i >= line.length;
    nextNonspace = i;
    nextNonspaceColumn = cols;
    indent = cols - column;
    indented = indent >= 4;
  }
  function advanceNextNonspace(){
    offset = nextNonspace;
    column = nextNonspaceColumn;
    partialTab = false;
  }
  /* A tab can be half taken: two columns of it may belong to a list item's indent and
     the other two to the code inside. */
  function advance(count, columns){
    let c;
    while(count > 0 && (c = line[offset]) !== undefined){
      if(c === "\t"){
        const toTab = 4 - (column % 4);
        if(columns){
          partialTab = toTab > count;
          const n = Math.min(toTab, count);
          column += n;
          if(!partialTab) offset++;
          count -= n;
        } else {
          partialTab = false;
          column += toTab;
          offset++;
          count--;
        }
      } else {
        partialTab = false;
        offset++;
        column++;
        count--;
      }
    }
  }
  function addLine(){
    if(partialTab){
      offset++;
      tip.text += " ".repeat(4 - (column % 4));
    }
    tip.text += line.slice(offset) + "\n";
  }
  function addChild(t, props){
    while(!CONTAINS[tip.t]?.(t)) finalize(tip, lineNo - 1);
    const b = new Node(t, { open: true, line: lineNo, end: lineNo, text: "", ...props });
    tip.append(b);
    tip = b;
    return b;
  }
  function closeUnmatched(){
    if(allClosed) return;
    while(oldtip !== lastMatched){
      const up = oldtip.parent;
      finalize(oldtip, lineNo - 1);
      oldtip = up;
    }
    allClosed = true;
  }
  function finalize(b, n){
    const up = b.parent;
    b.open = false;
    b.end = n;
    FINAL[b.t]?.(b);
    tip = up;
  }

  /* A blank line between two blocks of an item, or between two items, makes the whole
     list loose: each item then keeps its paragraphs as paragraphs. */
  const endsBlank = b => b.next && b.end !== b.next.line - 1;
  const FINAL = {
    para(b){
      let n;
      while(b.text[0] === "[" && (n = reference(b.text, refs))) b.text = b.text.slice(n);
      if(!b.text.trim()) b.unlink();
    },
    code(b){
      if(b.fence){
        const nl = b.text.indexOf("\n");
        b.info = unescape(b.text.slice(0, nl).trim());
        b.literal = b.text.slice(nl + 1);
      } else {
        const ls = b.text.split("\n");
        while(ls.length && /^[ \t]*$/.test(ls.at(-1))) ls.pop();
        b.literal = ls.join("\n") + "\n";
      }
    },
    item(b){
      b.end = b.last ? b.last.end : b.line;
    },
    list(b){
      for(let it = b.first; it && b.tight; it = it.next){
        if(it.next && endsBlank(it)) b.tight = false;
        for(let s = it.first; s && b.tight; s = s.next) if(s.next && endsBlank(s)) b.tight = false;
      }
      b.end = b.last.end;
    }
  };

  /* Whether a line carries on a block already open. 0: it does; 1: it does not;
     2: the line is used up (a fence closed on it). */
  const CONT = {
    document: () => 0,
    list: () => 0,
    quote(){
      if(indented || line[nextNonspace] !== ">") return 1;
      advanceNextNonspace();
      advance(1, false);
      if(line[offset] === " " || line[offset] === "\t") advance(1, true);
      return 0;
    },
    item(b){
      if(blank){
        if(!b.first) return 1;
        advanceNextNonspace();
      } else if(indent >= b.markerOffset + b.padding){
        advance(b.markerOffset + b.padding, true);
      } else return 1;
      return 0;
    },
    heading: () => 1,
    hr: () => 1,
    code(b){
      if(b.fence){
        const m = indent <= 3 && line[nextNonspace] === b.fenceChar && line.slice(nextNonspace).match(FENCE_END);
        if(m && m[0].length >= b.fenceLength){
          finalize(b, lineNo);
          return 2;
        }
        for(let i = b.fenceOffset; i > 0 && (line[offset] === " " || line[offset] === "\t"); i--) advance(1, true);
        return 0;
      }
      if(indent >= 4){ advance(4, true); return 0; }
      if(blank){ advanceNextNonspace(); return 0; }
      return 1;
    },
    comment: () => 0,
    para: () => blank ? 1 : 0,
    table: () => blank ? 1 : 0
  };

  /* What may begin a block, in the order the standard tries them. 0: not this;
     1: a container opened, keep looking inside it; 2: a leaf opened. */
  const STARTS = [
    function quote(){
      if(indented || line[nextNonspace] !== ">") return 0;
      advanceNextNonspace();
      advance(1, false);
      if(line[offset] === " " || line[offset] === "\t") advance(1, true);
      closeUnmatched();
      addChild("quote");
      return 1;
    },
    function heading(){
      const m = !indented && line.slice(nextNonspace).match(ATX);
      if(!m) return 0;
      advanceNextNonspace();
      advance(m[0].length, false);
      closeUnmatched();
      const h = addChild("heading", { level: m[0].trim().length });
      h.text = line.slice(offset).replace(/^[ \t]*#+[ \t]*$/, "").replace(/[ \t]+#+[ \t]*$/, "");
      advance(line.length - offset, false);
      return 2;
    },
    function fence(){
      const m = !indented && line.slice(nextNonspace).match(FENCE);
      if(!m) return 0;
      closeUnmatched();
      addChild("code", { fence: true, fenceLength: m[0].length, fenceChar: m[0][0], fenceOffset: indent });
      advanceNextNonspace();
      advance(m[0].length, false);
      return 2;
    },
    /* A comment is written for whoever edits the file, not for whoever reads it. */
    function comment(){
      if(indented || !line.startsWith("<!--", nextNonspace)) return 0;
      closeUnmatched();
      addChild("comment");
      return 2;
    },
    /* A row of = or - under a paragraph makes the paragraph a heading. */
    function setext(c){
      const m = !indented && c.t === "para" && line.slice(nextNonspace).match(SETEXT);
      if(!m) return 0;
      closeUnmatched();
      let n;
      while(c.text[0] === "[" && (n = reference(c.text, refs))) c.text = c.text.slice(n);
      if(!c.text) return 0;
      const h = new Node("heading", { open: true, line: c.line, end: lineNo, text: c.text,
                                      level: m[0][0] === "=" ? 1 : 2 });
      c.after(h);
      c.unlink();
      tip = h;
      advance(line.length - offset, false);
      return 2;
    },
    /* The last line of a paragraph becomes a table's head when the row of dashes under it
       agrees on how many columns there are — without that, a line of dashes under a
       paragraph holding a bar would be read as a table instead of the heading it is. */
    function table(c){
      if(indented || c.t !== "para") return 0;
      const aligns = delimiters(line.slice(nextNonspace));
      if(!aligns) return 0;
      const rows = c.text.replace(/\n$/, "").split("\n");
      const head = rows.at(-1);
      if(!head.includes("|") || cells(head).length !== aligns.length) return 0;
      if(aligns.length < 2 && head.trim()[0] !== "|") return 0;
      closeUnmatched();
      const up = c.parent;
      if(rows.length > 1){
        c.text = rows.slice(0, -1).join("\n") + "\n";
        finalize(c, lineNo - 2);
      } else {
        c.unlink();
      }
      tip = up.append(new Node("table", { open: true, line: lineNo - 1, end: lineNo, text: "", head, aligns }));
      return 2;
    },
    function hr(){
      if(indented || !THEMATIC.test(line.slice(nextNonspace))) return 0;
      closeUnmatched();
      addChild("hr");
      advance(line.length - offset, false);
      return 2;
    },
    function item(c){
      if(indented && c.t !== "list") return 0;
      const d = marker(c);
      if(!d) return 0;
      closeUnmatched();
      if(tip.t !== "list" || tip.ordered !== d.ordered || tip.delim !== d.delim || tip.bullet !== d.bullet){
        addChild("list", { ...d, tight: true });
      }
      addChild("item", d);
      return 1;
    },
    function indentedCode(){
      if(!indented || tip.t === "para" || tip.t === "table" || blank) return 0;
      advance(4, true);
      closeUnmatched();
      addChild("code", { fence: false });
      return 2;
    }
  ];

  /* A list marker, and how far in the item's own lines have to stand. Only `1.` may break
     into a paragraph, and only with something after it, so a number that starts a line of
     prose does not start a list. */
  function marker(c){
    if(indent >= 4) return null;
    const rest = line.slice(nextNonspace);
    let m, d;
    if((m = rest.match(BULLET))) d = { ordered: false, bullet: m[0] };
    else if((m = rest.match(ORDERED)) && (c.t !== "para" || Number(m[1]) === 1)){
      d = { ordered: true, start: Number(m[1]), delim: m[2] };
    } else return null;
    const after = line[nextNonspace + m[0].length];
    if(after !== undefined && after !== " " && after !== "\t") return null;
    if(c.t === "para" && !/[^ \t]/.test(line.slice(nextNonspace + m[0].length))) return null;
    d.markerOffset = indent;
    advanceNextNonspace();
    advance(m[0].length, true);
    const col = column, off = offset;
    let nc;
    do {
      advance(1, true);
      nc = line[offset];
    } while(column - col < 5 && (nc === " " || nc === "\t"));
    const spaces = column - col;
    if(spaces >= 5 || spaces < 1 || line[offset] === undefined){
      d.padding = m[0].length + 1;
      column = col;
      offset = off;
      if(line[offset] === " " || line[offset] === "\t") advance(1, true);
    } else {
      d.padding = m[0].length + spaces;
    }
    return d;
  }

  function incorporate(ln){
    let c = doc;
    oldtip = tip;
    offset = column = 0;
    blank = partialTab = false;
    lineNo++;
    line = ln;
    for(let last; (last = c.last) && last.open; ){
      c = last;
      findNextNonspace();
      const r = CONT[c.t](c);
      if(r === 2) return;
      if(r === 1){ c = c.parent; break; }
    }
    allClosed = c === oldtip;
    lastMatched = c;
    let leaf = c.t !== "para" && c.t !== "table" && ACCEPTS.has(c.t);
    while(!leaf){
      findNextNonspace();
      if(!indented && !MAYBE.test(line.slice(nextNonspace))){ advanceNextNonspace(); break; }
      let i = 0;
      for(; i < STARTS.length; i++){
        const r = STARTS[i](c);
        if(r){ c = tip; leaf = r === 2; break; }
      }
      if(i === STARTS.length){ advanceNextNonspace(); break; }
    }
    /* A line under a paragraph that begins no block of its own carries it on, even with
       the marks of the quote or item around it left off. */
    if(!allClosed && !blank && tip.t === "para"){
      addLine();
      return;
    }
    closeUnmatched();
    if(ACCEPTS.has(c.t)){
      addLine();
      if(c.t === "comment" && line.includes("-->", offset)) finalize(c, lineNo);
    } else if(offset < line.length && !blank){
      addChild("para");
      advanceNextNonspace();
      addLine();
    }
  }

  const lines = src.replace(/\0/g, "�").split(/\r\n|\r|\n/);
  if(lines.at(-1) === "") lines.pop();
  for(const l of lines) incorporate(l);
  while(tip) finalize(tip, lineNo);
  return { doc, refs };
}

/* ---------- Pass two: the marks inside a block ---------- */

const PLAIN = /[^\n`\[\]\\!<&*_~]+/y;
const TICKS = /`+/g;
const EMAIL = /<([a-zA-Z0-9.!#$%&'*+\/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*)>/y;
const AUTO = /<([A-Za-z][A-Za-z0-9.+-]{1,31}:[^<>\x00-\x20]*)>/y;
const COMMENT = /<!-->|<!--->|<!--[\s\S]*?-->/y;
const ENTITY_HERE = new RegExp(ENTITY.source, "y");

function inlines(s, refs){
  const root = new Node("root");
  let pos = 0;
  /* The runs of `*`, `_` and `~~` that may open or close, and the `[` and `![` still
     waiting for their `]`. Both are stacks, newest on top. */
  let delims = null, brackets = null;
  const add = n => root.append(n);
  const text = v => new Node("text", { v });

  function charBefore(i){
    if(i === 0) return "\n";
    const c = s.charCodeAt(i - 1);
    return c >= 0xdc00 && c <= 0xdfff && i > 1 ? s.slice(i - 2, i) : s[i - 1];
  }
  const charAt = i => i >= s.length ? "\n" : String.fromCodePoint(s.codePointAt(i));

  function newline(){
    pos++;
    const last = root.last;
    if(last && last.t === "text" && last.v.endsWith(" ")){
      const hard = last.v.endsWith("  ");
      last.v = last.v.replace(/ +$/, "");
      add(new Node(hard ? "br" : "soft"));
    } else add(new Node("soft"));
    while(s[pos] === " ") pos++;
  }

  function backslash(){
    pos++;
    if(s[pos] === "\n"){ pos++; add(new Node("br")); }
    else if(ESCAPABLE.test(s[pos] ?? "")){ add(text(s[pos])); pos++; }
    else add(text("\\"));
  }

  /* A run of backticks closes on a run of its own length, so a span can hold backticks
     of its own. One space inside each end is the fence, not content. */
  function backticks(){
    const start = pos;
    while(s[pos] === "`") pos++;
    const ticks = pos - start;
    TICKS.lastIndex = pos;
    for(let m; (m = TICKS.exec(s)); ){
      if(m[0].length !== ticks) continue;
      let body = s.slice(start + ticks, m.index).replace(/\n/g, " ");
      if(body.length > 2 && body[0] === " " && body.at(-1) === " " && /[^ ]/.test(body)) body = body.slice(1, -1);
      add(new Node("code", { v: body }));
      pos = m.index + ticks;
      return;
    }
    add(text("`".repeat(ticks)));
  }

  /* Whether a run can open or close depends on what stands either side of it: a run
     against a letter on one side and a space on the other leans that way. An underscore
     inside a word is a letter — `snake_case_name` is not emphasis. Only `~~` strikes
     through; a single `~` is a range in plain writing. */
  function delim(c){
    const start = pos;
    while(s[pos] === c) pos++;
    const n = pos - start;
    const node = text(s.slice(start, pos));
    add(node);
    if(c === "~" && n !== 2) return;
    const before = charBefore(start), after = charAt(pos);
    const aw = SPACE.test(after), ap = PUNCT.test(after), bw = SPACE.test(before), bp = PUNCT.test(before);
    const lf = !aw && (!ap || bw || bp), rf = !bw && (!bp || aw || ap);
    const open = c === "_" ? lf && (!rf || bp) : lf;
    const close = c === "_" ? rf && (!lf || ap) : rf;
    if(!open && !close) return;
    delims = { c, n, orig: n, node, open, close, prev: delims, next: null };
    if(delims.prev) delims.prev.next = delims;
  }
  function dropDelim(d){
    if(d.prev) d.prev.next = d.next;
    if(d.next) d.next.prev = d.prev; else delims = d.prev;
  }

  /* Each closer, left to right, takes the nearest opener of its kind. Two marks pair as
     strong, one as emphasis. When a run both opens and closes, the standard's rule of
     three keeps `*foo**bar*` from pairing the wrong way round. */
  function emphasis(bottom){
    const floors = {};
    let closer = delims;
    while(closer && closer.prev !== bottom) closer = closer.prev;
    while(closer){
      if(!closer.close){ closer = closer.next; continue; }
      const key = closer.c === "~" ? "~" : closer.c + (closer.open ? 3 : 0) + (closer.orig % 3);
      const floor = key in floors ? floors[key] : bottom;
      let opener = closer.prev, found = false;
      for(; opener && opener !== bottom && opener !== floor; opener = opener.prev){
        const odd = closer.c !== "~" && (closer.open || opener.close) && closer.orig % 3 !== 0
                    && (opener.orig + closer.orig) % 3 === 0;
        if(opener.c === closer.c && opener.open && !odd){ found = true; break; }
      }
      if(!found){
        floors[key] = closer.prev;
        const was = closer;
        closer = closer.next;
        if(!was.open) dropDelim(was);
        continue;
      }
      const use = closer.c === "~" ? 2 : closer.n >= 2 && opener.n >= 2 ? 2 : 1;
      const o = opener.node, k = closer.node;
      opener.n -= use;
      closer.n -= use;
      o.v = o.v.slice(0, o.v.length - use);
      k.v = k.v.slice(0, k.v.length - use);
      const e = new Node(closer.c === "~" ? "del" : use === 1 ? "em" : "strong");
      for(let t = o.next; t && t !== k; ){ const nx = t.next; e.append(t); t = nx; }
      o.after(e);
      if(opener.next !== closer){ opener.next = closer; closer.prev = opener; }
      if(opener.n === 0){ o.unlink(); dropDelim(opener); }
      if(closer.n === 0){
        k.unlink();
        const nx = closer.next;
        dropDelim(closer);
        closer = nx;
      }
    }
    while(delims && delims !== bottom) dropDelim(delims);
  }

  function openBracket(image){
    const node = text(image ? "![" : "[");
    add(node);
    if(brackets) brackets.after = true;
    brackets = { node, image, index: pos + (image ? 1 : 0), prevDelim: delims, prev: brackets, active: true, after: false };
    pos += image ? 2 : 1;
  }

  /* A `]` looks back for the nearest `[`. What follows decides: an address in brackets,
     a label, or the text itself as a label — `[a](x)`, `[a][b]`, `[a][]`, `[a]`. A link
     holds no other link, so once one is made the `[`s before it stop counting. */
  function closeBracket(){
    pos++;
    const after = pos, opener = brackets;
    if(!opener){ add(text("]")); return; }
    if(!opener.active){ add(text("]")); brackets = opener.prev; return; }
    let url = null, ttl = "", matched = false;
    if(s[pos] === "("){
      let at = skip(s, pos + 1);
      const d = destination(s, at);
      if(d){
        const end = d[1];
        at = skip(s, end);
        let t = null;
        if(at !== end) t = title(s, at);
        if(t) at = skip(s, t[1]);
        if(s[at] === ")"){ pos = at + 1; url = d[0]; ttl = t ? t[0] : ""; matched = true; }
      }
    }
    if(!matched){
      const n = label(s, pos);
      let ref = null;
      if(n > 2) ref = s.slice(pos, pos + n);
      else if(!opener.after) ref = s.slice(opener.index, after);
      const def = ref && refs[norm(ref)];
      if(def){
        pos += n;
        url = def.url;
        ttl = def.title;
        matched = true;
      }
    }
    if(!matched){
      brackets = opener.prev;
      pos = after;
      add(text("]"));
      return;
    }
    const node = new Node(opener.image ? "img" : "a", { url, title: ttl });
    for(let t = opener.node.next; t; ){ const nx = t.next; node.append(t); t = nx; }
    add(node);
    emphasis(opener.prevDelim);
    brackets = opener.prev;
    opener.node.unlink();
    if(!opener.image) for(let b = brackets; b; b = b.prev) if(!b.image) b.active = false;
  }

  /* An address between angle brackets stands for itself, and so does a mail one. A
     comment is dropped. Anything else that looks like a tag is letters. */
  function angle(){
    let m;
    if((m = sticky(EMAIL, s, pos))){
      pos += m[0].length;
      add(new Node("a", { url: "mailto:" + m[1], title: "" })).append(text(m[1]));
    } else if((m = sticky(AUTO, s, pos))){
      pos += m[0].length;
      add(new Node("a", { url: m[1], title: "" })).append(text(m[1]));
    } else if((m = sticky(COMMENT, s, pos))){
      pos += m[0].length;
    } else {
      add(text("<"));
      pos++;
    }
  }

  while(pos < s.length){
    const c = s[pos];
    let m;
    if(c === "\n") newline();
    else if(c === "\\") backslash();
    else if(c === "`") backticks();
    else if(c === "*" || c === "_" || c === "~") delim(c);
    else if(c === "[") openBracket(false);
    else if(c === "!" && s[pos + 1] === "[") openBracket(true);
    else if(c === "]") closeBracket();
    else if(c === "<") angle();
    else if(c === "&" && (m = sticky(ENTITY_HERE, s, pos))){ add(text(entity(m[0]))); pos += m[0].length; }
    else if((m = sticky(PLAIN, s, pos))){ add(text(m[0])); pos += m[0].length; }
    else { add(text(c)); pos++; }
  }
  emphasis(null);
  return root;
}

/* ---------- Writing it out ---------- */

/* The words of an image are its description, without marks. */
function plain(n){
  let out = "";
  for(const c of n.kids()){
    out += c.t === "text" || c.t === "code" ? c.v : c.t === "soft" || c.t === "br" ? " " : plain(c);
  }
  return out;
}

/* A link that cannot be followed is still marked as one. Dropping it to plain text
   left no sign that anything had been written there, and a reader cannot ask about
   what they cannot see. The mark says it is refused; the title says why. */
function anchor(n){
  const inner = html(n), u = n.url;
  if(!safeUrl(u)){
    /* A path written the long way. Whether it can be opened is the page's question, not
       the renderer's, so the address is handed over as it stands. */
    if(/^file:/i.test(u.trim())) return `<a data-file="${esc(u)}">${inner}</a>`;
    /* Only the scheme goes in the title, so nothing the document wrote lands there. */
    const kind = (u.trim().match(/^[a-z]+/i) || ["that"])[0].toLowerCase();
    return `<a class="dead" title="${kind}: links are not followed here">${inner}</a>`;
  }
  return `<a href="${esc(u)}"${n.title ? ` title="${esc(n.title)}"` : ""}>${inner}</a>`;
}

function picture(n){
  const alt = plain(n);
  if(!safeUrl(n.url) && !dataPicture(n.url)) return esc(`[${alt || "image"}]`);
  return `<img alt="${esc(alt)}" data-src="${esc(n.url)}"${n.title ? ` title="${esc(n.title)}"` : ""}>`;
}

function html(n){
  let out = "";
  for(const c of n.kids()){
    switch(c.t){
      case "text": out += esc(c.v); break;
      case "soft": out += "\n"; break;
      case "br": out += "<br>\n"; break;
      case "code": out += `<code>${esc(c.v)}</code>`; break;
      case "em": case "strong": case "del": out += `<${c.t}>${html(c)}</${c.t}>`; break;
      case "a": out += anchor(c); break;
      case "img": out += picture(c); break;
    }
  }
  return out;
}

const marks = (s, refs) => html(inlines(s, refs));

/* The language is only the first word of a fence's line; whatever follows belongs to
   some other reader of the file. */
const langOf = b => (b.info.split(/[ \t]/)[0] || "").toLowerCase();

function block(b, refs, tight){
  switch(b.t){
    case "document": return blocks(b, refs, false);
    case "para": {
      const h = marks(b.text.trim(), refs);
      return tight ? h : `<p>${h}</p>`;
    }
    case "heading": return `<h${b.level}>${marks(b.text.trim(), refs)}</h${b.level}>`;
    case "hr": return "<hr>";
    case "quote": return `<blockquote>\n${blocks(b, refs, false)}\n</blockquote>`;
    case "list": {
      const tag = b.ordered ? "ol" : "ul";
      const start = b.ordered && b.start !== 1 ? ` start="${b.start}"` : "";
      return `<${tag}${start}>\n${[...b.kids()].map(it => item(it, refs, b.tight)).join("\n")}\n</${tag}>`;
    }
    case "code": {
      const body = esc(b.literal.replace(/\n$/, ""));
      if(!b.fence) return `<pre><code>${body}</code></pre>`;
      const lang = langOf(b);
      /* The language rides along: it is what tells a line meant for a shell from a
         folder tree that only looks like one. */
      return `<pre data-lang="${esc(lang)}"><code>${body}</code></pre>`;
    }
    /* Whatever a comment block holds beside the comment is shown as letters. */
    case "comment": return esc(b.text.replace(/<!--[\s\S]*?(?:-->|$)/g, "").trim());
    case "table": {
      const row = (r, tag) => {
        const cs = cells(r);
        return "<tr>" + b.aligns.map((a, k) =>
          `<${tag}${a ? ` style="text-align:${a}"` : ""}>${marks((cs[k] ?? "").trim().replace(/\\\|/g, "|"), refs)}</${tag}>`
        ).join("") + "</tr>";
      };
      const body = b.text.split("\n").slice(1).filter(l => l !== "");
      return `<table><thead>${row(b.head, "th")}</thead><tbody>${body.map(r => row(r, "td")).join("")}</tbody></table>`;
    }
  }
  return "";
}

function blocks(b, refs, tight){
  return [...b.kids()].map(c => block(c, refs, tight)).join("\n");
}

/* A box at the head of an item is a thing to be done. It is drawn and left unpressable:
   a press could not change the document it was read from. */
function item(it, refs, tight){
  let head = "";
  const p = it.first;
  const box = p && p.t === "para" && p.text.match(/^\[([ xX])\](?:[ \t]+|\n|$)/);
  if(box){
    p.text = p.text.slice(box[0].length);
    head = `<input type="checkbox" disabled${box[1] === " " ? "" : " checked"}> `;
  }
  return `<li${box ? " class=\"task\"" : ""}>${head}${blocks(it, refs, tight)}</li>`;
}

export function mdToHtml(src){
  const { doc, refs } = parse(src);
  return block(doc, refs, false);
}

/* One line of marks with no block around it, for text that is not a document. */
export function mdInline(src){
  return marks(src, Object.create(null));
}

/* The words of one line with its marks read and dropped — what the line says once drawn. */
export function mdWords(src){
  return plain(inlines(src, Object.create(null)));
}

/* The fenced blocks of a document, each with its language and the heading it sits
   under, read by the same rules the document is drawn with — so what a caller picks
   from here is exactly what was drawn as a fence. */
export function mdFences(src){
  const out = [];
  let head = null;
  (function walk(b){
    for(const c of b.kids()){
      if(c.t === "heading") head = c.text.trim();
      else if(c.t === "code" && c.fence) out.push({ head, lang: langOf(c), body: c.literal.replace(/\s+$/, "") });
      else walk(c);
    }
  })(parse(src).doc);
  return out;
}
