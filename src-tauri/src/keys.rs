// The AI key, in this system's own secret store. It travels one way — the screen
// may ask whether a key is held, never what it is.

// The AI key does not go in the settings file. That file is plain text and was chosen
// so a person could open and read it; a key wants the opposite. It goes to the store the
// system keeps for secrets, which on Windows is the credential manager.
//
// This does not make the key safe from someone already signed in as this user — the same
// system unlocks it for them as for us. What it does is keep the key out of a file that
// gets copied, synced and backed up without anyone thinking about it.
//
// Each connection keeps its own key, under the connection's id. The first connection's id
// is `ai`, the name the one key was kept under before there were connections, so a key
// saved then is still that connection's key.
const KEY_SHELF: &str = "local.refdex";

// The credential manager is named as the place keys live before any key is asked for.
// Without it every read and write fails as if this system had no secret store. The
// default layout is kept: a generic credential named `<id>.local.refdex`, where keys
// saved by earlier builds already are.
pub(crate) fn open_store() {
    #[cfg(windows)]
    if let Ok(store) = windows_native_keyring_store::Store::new() {
        keyring_core::set_default_store(store);
    }
}

// A connection's id names its key, so it is kept to letters, digits and dashes.
pub(crate) fn valid_link(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn key_shelf(link: &str) -> Result<keyring_core::Entry, String> {
    if !valid_link(link) {
        return Err("No such connection.".into());
    }
    keyring_core::Entry::new(KEY_SHELF, link).map_err(|e| e.to_string())
}
// An empty value takes the key away rather than storing emptiness.
#[tauri::command(async)]
pub(crate) fn key_set(link: String, value: String) -> Result<(), String> {
    let shelf = key_shelf(&link)?;
    let value = value.trim();
    if value.is_empty() {
        return match shelf.delete_credential() {
            Ok(()) => Ok(()),
            // Nothing there to take away is the state asked for, not a failure.
            Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        };
    }
    shelf.set_password(value).map_err(|e| e.to_string())
}
// The key itself, for the request that carries it. Only the backend calls this; it is
// not a command, so the screen cannot reach it.
pub(crate) fn key_get(link: &str) -> Result<String, String> {
    match key_shelf(link)?.get_password() {
        Ok(k) if !k.trim().is_empty() => Ok(k),
        Ok(_) | Err(keyring_core::Error::NoEntry) => Err(
            "No key for this connection yet. Settings, at the end of the tab strip, has a place for one under AI."
                .into(),
        ),
        Err(e) => Err(format!("The key could not be read on this system: {e}")),
    }
}

// A connection that is gone, or that now points somewhere else, takes its key with it:
// a key goes only to the address it was given for.
pub(crate) fn key_drop(link: &str) {
    if let Ok(shelf) = key_shelf(link) {
        let _ = shelf.delete_credential();
    }
}
