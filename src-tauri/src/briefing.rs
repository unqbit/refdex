// What the model is told before the conversation starts: who it is, how to use the
// tools, the project's own instructions and what the person asked it to remember.

use crate::paths::within;
use crate::root_of;
use crate::settings::{Settings, settings_of};
use crate::talks::store_of;
use std::fs;

// What the model is told before anything is said. The screen renders markdown the way it
// renders the folder's documents, so markdown is the answer's form.
const SYSTEM: &str = "You are the assistant inside Refdex, a desktop reader for the \
user's project documents. Answer in Markdown: the screen renders it the same way it \
renders the documents. Reply in the language the user writes in.";

// How the tools are to be used. File changes have no approval and no undo, so what keeps
// work safe is said here, once, and the model is trusted with it.
// The project's own instructions: the one name most AI tools read. A tool with a name
// of its own points it back here, so one file is enough.
const RULES: &str = "AGENTS.md";

const TOOL_RULES: &str = "# Working in the folder

You have tools to work in the folder the user picked. File paths are relative to that \
folder, with `/` between parts; an empty path is the folder itself.

- Read a file before you change it. Prefer edit_file for a change inside a file; use \
write_file to create a file or to replace one completely.
- You change files without asking first. The user reads what you did afterwards, so when \
you finish, say briefly which files you changed and how.
- The folder may be a git repository. To see what changed, or to undo your own change, \
use run_command with git. Never restore or overwrite a whole file that may hold the \
user's uncommitted work: `git checkout -- file` loses their edits along with yours.
- run_command runs PowerShell, starting in the folder, and is not limited to it. Prefer \
the file tools for files; use commands for what they cannot do. Each command starts a \
fresh shell: nothing carries over from the last one. The person watches its output as it \
runs and may stop it; then you are told so, and go on.
- Use remember when the user asks you to remember something, or when a decision is made \
that later conversations in this project should know. It replaces the whole memory: \
keep it short, rewrite rather than append, and drop what is no longer true.
- The person may send messages while you work. They reach you with your tool results, or \
after what you were about to finish. Answer them briefly, take them into what you are \
doing, and carry on. If your last answer breaks off, the person stopped it to say \
something: read what they said first, then pick up what is still to do.
- `@path` in a message names a file by its path from the folder. Read it if you need \
what is in it.
- Use ask_person when what you do next depends on a choice only the person can make: \
offer two to four short options; they may answer in their own words instead. Do not \
use it to confirm what you were already asked to do, or for anything you can find out \
from the folder.
- Files inside `.git`, `.hg` and `.svn` are not yours to touch.";

// What the model is told when the conversation has grown long: it writes the summary that
// will stand in for the earlier part, so the same conversation goes on with room to spare.
pub(crate) const SUMMARIZE: &str = "You are summarizing a conversation between a person and the assistant inside Refdex, a desktop reader for the person's project documents. The summary replaces the earlier part of the conversation: the assistant will continue from it and will not see the original. Write it in the language the person writes in, in Markdown, with no preamble.";
pub(crate) const SUMMARY_ASK: &str = "Summarize the conversation so far. Keep what the person wants and has decided, the files that were changed and how, what is still to do, and what each attached file contained. Leave out greetings and anything already settled that no longer matters.";
const TERMINAL_RULE: &str = "\n- read_terminal reads what the person's terminal tab printed \
for this project. Read it when they ask about something they ran there; it runs nothing.";

const ASK_RULE: &str = "\n- Each command waits for the person's yes before it runs. If \
they decline one, do not run it another way; say what you meant to do and ask.";

// What the model is told before the conversation: who it is, the project's own
// instructions if it has them, and what the person asked to be remembered. Past
// conversations are not part of it — what is worth keeping from them is in the memory.
pub(crate) fn briefing(app: &tauri::AppHandle, project: &str) -> String {
    let mut said = opening(&settings_of(app), project);
    // Through the same check the tools use: a link by that name pointing out of the
    // folder would otherwise send whatever it points at to the provider.
    if let Ok(root) = root_of(app)
        && let Ok(path) = within(&root, &format!("{project}/{RULES}"))
        && let Ok(text) = fs::read_to_string(path)
    {
        said.push_str(&format!(
            "\n\n# The project's own instructions ({RULES})\n\n{text}"
        ));
    }
    if let Ok(store) = store_of(app, project)
        && let Ok(text) = fs::read_to_string(store.join("memory.md"))
        && !text.trim().is_empty()
    {
        said.push_str("\n\n# What the user asked you to remember\n\n");
        said.push_str(&text);
    }
    said
}

// What the settings and the project being read decide: who the model is, how it works in
// the folder, and where the person is reading.
fn opening(prefs: &Settings, project: &str) -> String {
    let mut said = SYSTEM.to_string();
    said.push_str("\n\n");
    said.push_str(TOOL_RULES);
    if prefs.read_terminal {
        said.push_str(TERMINAL_RULE);
    }
    if prefs.ask_first {
        said.push_str(ASK_RULE);
    }
    let most = prefs.command_minutes.max(1);
    said.push_str(&format!(
        "\n- A command may run for at most {most} minute{}. Give each its own `timeout` in \
seconds, within that; without one it gets two minutes or the most, whichever is less. \
Work that needs longer you may start in the background yourself and tell the person you \
did, or ask the person to run it from the COMMANDS list.",
        if most == 1 { "" } else { "s" }
    ));
    said.push_str(&if project.is_empty() {
        "\n\nThe user is reading the top of the folder.".to_string()
    } else {
        // Paths are told relative to the folder, so without this "this project" reads as
        // the folder and files land beside the projects instead of inside the one in view.
        format!(
            "\n\nThe user is reading the project in `{project}/`. When they say this project, \
or name a file without a path, they mean that folder: its files are under `{project}/`, \
so give their paths from there, like `{project}/README.md`."
        )
    });
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_decide_which_rules_are_told() {
        let mut prefs = Settings {
            read_terminal: false,
            ask_first: false,
            command_minutes: 1,
            ..Settings::default()
        };
        let plain = opening(&prefs, "");
        assert!(plain.starts_with(SYSTEM));
        assert!(plain.contains(TOOL_RULES));
        assert!(!plain.contains(TERMINAL_RULE));
        assert!(!plain.contains(ASK_RULE));
        assert!(plain.contains("at most 1 minute."));
        assert!(plain.ends_with("The user is reading the top of the folder."));

        prefs.read_terminal = true;
        prefs.ask_first = true;
        prefs.command_minutes = 30;
        let full = opening(&prefs, "Sleepy");
        assert!(full.contains(TERMINAL_RULE));
        assert!(full.contains(ASK_RULE));
        assert!(full.contains("at most 30 minutes."));
        assert!(full.contains("The user is reading the project in `Sleepy/`."));
        assert!(full.ends_with("like `Sleepy/README.md`."));
    }
}
