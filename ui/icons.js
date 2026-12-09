/* The drawings on the buttons, as paths. */

/* Marks drawn on a 24 grid, held here as text so the page asks the network for
   nothing. The stroke is thickened because they stand at 14px, where a
   stroke of 2 draws thinner than it was meant to. */
const ICONS = {
  /* Sent to the terminal: what the button does is hand the line over. */
  send: "<path d=\"M22 12H6\"/><path d=\"M3.1 5.43a1 1 0 0 1 1.28-1.35l17 7a1 1 0 0 1 0 1.84l-17 7a1 1 0 0 1-1.28-1.35"
      + "l2.5-5.28a3 3 0 0 0 0-2.58z\"/>",
  play: "<path d=\"M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z\"/>",
  x: "<path d=\"M18 6 6 18\"/><path d=\"m6 6 12 12\"/>",
  copy: "<rect width=\"14\" height=\"14\" x=\"8\" y=\"8\" rx=\"2\" ry=\"2\"/>"
      + "<path d=\"M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2\"/>",
  square: "<rect width=\"18\" height=\"18\" x=\"3\" y=\"3\" rx=\"2\"/>",
  /* A command running on its own: the play mark turns into this while it runs. */
  pause: "<rect x=\"14\" y=\"3\" width=\"5\" height=\"18\" rx=\"1\"/><rect x=\"5\" y=\"3\" width=\"5\" height=\"18\" rx=\"1\"/>",
  check: "<path d=\"M20 6 9 17l-5-5\"/>",
  back: "<path d=\"m12 19-7-7 7-7\"/><path d=\"M19 12H5\"/>",
  /* The window with its left panel in it. The strip is filled while the panel is
     there and empty while it is away, so the mark shows the state rather than an
     arrow pointing somewhere. */
  panel: "<rect width=\"18\" height=\"18\" x=\"3\" y=\"3\" rx=\"2\"/>"
       + "<path d=\"M9 3v18\"/>"
       + "<rect class=\"lit\" width=\"6\" height=\"18\" x=\"3\" y=\"3\" rx=\"2\""
       + " fill=\"currentColor\" stroke=\"none\"/>",
  settings: "<path d=\"M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08"
          + "a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74"
          + "l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1"
          + " 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08"
          + "a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74"
          + "l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25"
          + "a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z\"/><circle cx=\"12\" cy=\"12\" r=\"3\"/>",
  folder: "<path d=\"M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2"
        + " 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z\"/>",
  arrowup: "<path d=\"m5 12 7-7 7 7\"/><path d=\"M12 19V5\"/>",
  history: "<path d=\"M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8\"/><path d=\"M3 3v5h5\"/>"
          + "<path d=\"M12 7v5l4 2\"/>",
  paperclip: "<path d=\"m16 6-8.414 8.586a2 2 0 0 0 2.829 2.829l8.414-8.586a4 4 0 1 0-5.657-5.657"
           + "l-8.379 8.551a6 6 0 1 0 8.485 8.485l8.379-8.551\"/>",
  /* Asking again from an earlier question: a step back, apart from the list's clock. */
  undo: "<path d=\"M9 14 4 9l5-5\"/><path d=\"M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11\"/>",
  /* The tabs as they stand on the rail. */
  search: "<path d=\"m21 21-4.34-4.34\"/><circle cx=\"11\" cy=\"11\" r=\"8\"/>",
  commit: "<circle cx=\"12\" cy=\"12\" r=\"3\"/><path d=\"M3 12h6\"/><path d=\"M15 12h6\"/>",
  chat: "<path d=\"M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5"
      + "a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z\"/>",
  terminal: "<path d=\"M12 19h8\"/><path d=\"m4 17 6-6-6-6\"/>",
  file: "<path d=\"M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20"
      + " 8v12a2 2 0 0 1-2 2z\"/><path d=\"M14 2v5a1 1 0 0 0 1 1h5\"/><path d=\"M10 9H8\"/>"
      + "<path d=\"M16 13H8\"/><path d=\"M16 17H8\"/>",
  chevdown: "<path d=\"m6 9 6 6 6-6\"/>",
  chevup: "<path d=\"m18 15-6-6-6 6\"/>"
};

export function icon(name){
  return "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2.25\""
       + " stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\">"
       + ICONS[name] + "</svg>";
}

/* A button that did its work wears the check mark for a moment. The mark itself says it
   landed, so the button does not have to change size. */
export function flash(button){
  const was = button.innerHTML;
  button.innerHTML = icon("check");
  button.classList.add("ok");
  setTimeout(() => { button.innerHTML = was; button.classList.remove("ok"); }, 1200);
}
