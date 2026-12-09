# Refdex

[한국어](README.md) · **English**

**Refdex reads the markdown in your project folders — all of it, on one screen.** One HTML page in a
window on Windows, with Rust behind it reading the folder you chose and handing it over. No server,
no database, no account. The app writes nothing into your folders on its own — what changes them
is what you ask of the AI tab.

![Three panes: projects and commands on the left, the tabs in the middle, the document on the right](docs/refdex.png)

> The documents under `docs/` are written in Korean. This page is the English one.

## What it does

Point it at the folder that holds your projects, and **every folder under it with a `.md` in it
becomes a project.** No marker file, nothing to register. Pick one and its front document opens on
the right; from there you move by **following the links inside the documents**. There is no file list
on screen — the list belongs in a document. What is where is better said in writing, and then the
same path is visible whether it is read in an editor or on GitHub.

The middle pane holds five tabs.

| Tab | What it does |
| :--- | :--- |
| **Search** | The text and path of every document. ↓↑ to mark, Enter to open |
| **History** | That document's git record. The commit message in full with the changed lines beneath. **A document that no longer exists opens as it stood** |
| **Terminal** | A real shell **per project**, opened in that project's folder. A command run in a shell of its own stands here too |
| **AI** | Where you ask about the folder's documents. **The only path that may change them** ([D79](docs/ARCHITECTURE.md)) |
| **File** | Opens **a file in the folder** a document links to — a page drawn, a picture as a picture, the rest as text. A graphify graph opens here. It cannot reach outside servers |

If the folder has been through graphify, its [knowledge graph](graphify-out/graph.html) is in there. Click it and it opens in the **File** tab — `graphify-out/` is not committed, so with no run behind it the link points at nothing.

A button near the end of the tab strip, just inside the one that folds the right panel, opens **Settings** — remember the last folder, theme, the size and face of the text you read, the terminal's shell and its own text size and face, the AI's connections, keys and how it works, and the versions of the app and the libraries inside it. **The folder is remembered, so the next run opens the same one.**

Shell code blocks in a document carry **run** and **copy** buttons. The bottom-left `COMMANDS` pane gathers
those blocks from **every document** in the project, so a command is both where you wrote it down and in one
list; there it gets one more button, to **run it in a shell of its own**.

All three panes fold. The left and right fold with the buttons at either end of the tab strip, and
the middle folds when you press the tab you are looking at again. A folded middle pane stays as **a rail
of its tabs as icons**.

Edit a `.md` in your editor and **the screen catches up within three seconds**, keeping the place you
were reading.

## Running it

You need [Rust](https://rustup.rs) and Windows 11. WebView2 ships with Windows 11.

```text
cargo run --manifest-path src-tauri/Cargo.toml
```

The first run takes a few minutes fetching crates; after that, a few seconds. Building just the
executable, or the installer, is in [COMMANDS](docs/COMMANDS.md) (Korean).

**The shipped form is one NSIS installer (`.exe`)**, installing to `Program Files`. For portable use, one
`refdex.exe` is enough — the screen is inside the executable, so there is nothing to keep beside it.
There is no signature; a `SHA-256` is published beside the file
([D35](docs/ARCHITECTURE.md)).

## Pointing it at a folder

**The folder is picked in the window once and remembered.** The first run shows the start screen
to pick it; after that the folder opens straight away. To move to another folder, press the button
beside `PROJECT`.

What you point at is **the folder holding your projects**, not one project. How a folder should be
laid out is in [USING](docs/USING.md) (Korean).

## What it does not do

This is version `2.0.0`'s line. Not left out — **decided against** ([D48](docs/ARCHITECTURE.md)).

- **No editor on screen.** Editing is your editor's job. The one way to change the folder is to ask the AI tab ([D79](docs/ARCHITECTURE.md))
- **It does not change your repository.** It reads the record and shows which branch you are on; it
  creates, switches and merges nothing. That belongs to the terminal right below
- **Of real models, only Claude and Gemini have been run.** The AI tab calls the model picked from the connections in Settings, with that connection's key (in Anthropic's Messages format or the OpenAI-compatible Chat Completions, [D112](docs/ARCHITECTURE.md)), and hands it nine tools to read and change files in the chosen folder, run commands, read the terminal and ask the person ([D97](docs/ARCHITECTURE.md)). Claude in Anthropic's format and Gemini in the OpenAI-compatible one have been checked changing files and running commands with them; no other provider has been run
- **Windows only.** Mac and Linux have never been run ([D37](docs/ARCHITECTURE.md))
- **The app writes nothing into the folder it reads on its own.** What it keeps is its own settings file and the AI's
  conversations and memory, all in the app's own place, and the pane widths and folds, which stay in the window's own storage

## How it is built

In order of what gets sacrificed first: **fewest dependencies → read only → named for the screen**.

| Principle | How it shows |
| :--- | :--- |
| **Fewest dependencies** | Two vendored files — `xterm*`, `vis-network.min.js`. No CDN, no package manager, no framework, no bundler |
| **Read only** | The back end serves bytes. The one way it writes into the folder is the AI's tools, held inside the chosen folder ([D97](docs/ARCHITECTURE.md)) |
| **Named for the screen** | Each file is named for something on the screen — `project.js`, `doc.js`, `search.js`, `ai.js`. ES modules, so there is still no bundler ([D83](docs/ARCHITECTURE.md)) |

| Part | What it does | Built with |
| :--- | :--- | :--- |
| `ui/` | Three panes, markdown, links, search, terminal, the AI conversation | HTML, CSS, ES modules — no build step |
| `src-tauri/` | Reads the chosen folder, runs the shell, calls git, calls the AI provider | Rust, Tauri, WebView2, portable-pty, reqwest |

**The screen having no build step is deliberate** ([D21](docs/ARCHITECTURE.md)) — the line you edit is
the line that runs. Only the app shell is built, and `ui/` goes inside the executable, so seeing a
change in the app means building again.

## Documents

They are in Korean.

| Document | What is in it |
| :--- | :--- |
| [USING](docs/USING.md) | Choosing a folder, laying one out, using the three panes and the tabs |
| [ARCHITECTURE](docs/ARCHITECTURE.md) | Front end and back end, the directory tree, **what each file holds**, how documents are read in, **the decision record** |
| [COMMANDS](docs/COMMANDS.md) | Build and release commands |
| [VENDOR](docs/VENDOR.md) | Versions and licences of what is vendored |
| [REFMARK](docs/REFMARK.md) | Refmark, Refdex's markdown library — what it reads, how to call it, where it parts from the standard |

Refdex is not needed to read them — an editor or GitHub shows the same path. That is why **the path
lives in the documents, not in the screen** ([D11](docs/ARCHITECTURE.md)).

## Licence

Apache-2.0. The full text is in `LICENSE`; notices for what is vendored are in `NOTICE` and
`ui/LICENSES/`.
