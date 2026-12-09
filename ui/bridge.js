/* The one door to the other half. Every call to the backend goes through here, through
   the API the app shell publishes on the window. */

const { core, event } = window.__TAURI__;

export function invoke(cmd, args){ return core.invoke(cmd, args || {}); }

/* What the app announces to the whole window. */
export function listen(name, take){ return event.listen(name, e => { take(e.payload); }); }

/* A stream that belongs to one call — a shell's output, an answer as it is written —
   comes down a channel of its own, handed over with that call. */
export function channel(take){
  const c = new core.Channel();
  c.onmessage = take;
  return c;
}
