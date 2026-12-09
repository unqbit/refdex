/* `PROJECT` — the projects under the folder, and picking one. A pick moves the whole
   window to that project; nothing in the folder changes. */

import { $, S, tell } from "./state.js";

function renderProjects(){
  const ul = $("alist");
  ul.innerHTML = "";
  S.projects.forEach((a, i) => {
    /* The name is a button so the keys reach it; a press anywhere on the row is the same. */
    const li = document.createElement("li");
    const name = document.createElement("button");
    name.type = "button";
    name.className = "bare";
    name.textContent = a.name;
    if(a === S.cur) name.setAttribute("aria-current", "true");
    li.appendChild(name);
    li.className = a === S.cur ? "on" : "";
    li.onclick = () => { pickProject(i); };
    ul.appendChild(li);
  });
  /* The project stands before the document's path, so which one is open is in sight
     with the left panel away. */
  $("docproj").textContent = S.cur.name;
}

/* The pick is told, and every part that belongs to a project follows: the document,
   COMMANDS, FILE, the AI's conversation and the terminal. `reopen` names the document
   to open instead of the front page. `same` is the folder listed again with the project
   unchanged: only what is drawn from the documents is redrawn. The page in FILE, the
   shell and the focus stay where they are, or every save anywhere in the folder would
   take them away. */
export function pickProject(i, reopen, same){
  S.cur = S.projects[i];
  renderProjects();
  tell("project", { reopen: reopen || null, same: !!same });
}
