/* What the `AI` tab's files share: the conversation on screen, the answer in flight,
   which conversation it is, which view of the tab shows, and the box it is asked from.
   The tab's other files bring this in and nothing of each other's above it. What they
   change on screen is told — `talk` to draw the conversation again, `turn` for only its
   last row, `box` for the send button — and ai.js, which draws, listens. */

import { S } from "./state.js";

/* The conversation on screen, turn by turn. It is kept beside the settings file after
   every answer, under the project it belongs to. */
export const TALK = [];

/* The answer in flight. While there is one the send button stops it, and nothing else
   is sent: the provider is given one conversation at a time. */
export let NOW = null;

/* Which conversation is on screen: the project it belongs to, the name it is kept under
   once it has been kept, and the name the person gave it. */
export const CUR = { project: null, id: null, title: null };

/* Which view of the tab shows: the talk, the list of conversations, or the memory. */
export let VIEW = "said";

/* Another conversation, or none, takes the screen. Filled in place, so anything holding
   the list holds the one on screen. */
export function setTalk(turns){
  TALK.length = 0;
  TALK.push(...turns);
}

export function setNow(id){ NOW = id; }

export function setView(view){ VIEW = view; }

/* Another conversation of `project`, not yet named. */
export function setCur(project){
  CUR.project = project;
  CUR.id = null;
  CUR.title = null;
}

export function here(){ return S.cur ? S.cur.root : ""; }

/* The day and the time a turn was said, written the same wherever they show. */
export function dayOf(ms){
  const d = new Date(ms);
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  return `${d.getFullYear()}-${mm}-${dd}`;
}
export function clockOf(ms){
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/* A conversation is named by the time it began, so names sort by age and cannot name
   anything but a conversation. */
export function newId(){
  const d = new Date();
  const [mo, da, h, mi, s] = [d.getMonth() + 1, d.getDate(), d.getHours(), d.getMinutes(), d.getSeconds()]
    .map(n => String(n).padStart(2, "0"));
  return `${d.getFullYear()}${mo}${da}-${h}${mi}${s}-${String(d.getMilliseconds()).padStart(3, "0")}`;
}

/* A question or a file is about to go: the conversation gets its project and its name
   now, if it has none yet. */
export function ensureTalk(){
  if(CUR.project === null) CUR.project = here();
  if(!CUR.id) CUR.id = newId();
}

/* Read while the answer worked: the answer so far is closed where it stood, the message
   stands there, and what the AI does next carries on under it. */
export function readMidway(what, files){
  const turn = TALK.at(-1);
  turn.live = false;
  turn.at = Date.now();
  TALK.push({ who: "You", what, files: files.length ? files : undefined, queued: true, at: Date.now() });
  TALK.push({ who: "Refdex", what: "", live: true, model: turn.model });
}
