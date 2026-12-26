# open-notes

<img src="assets/icon.png" width="64" height="64" alt="Open Notes icon">

A minimal, Markdown-native note-taking app built with [Rune](https://github.com/anomalyco/rune).
Notes stay as plain `.md` files and folders as directories in a private GitHub repository called
`open-notes`. There is no database.

![Open Notes in light mode](assets/screenshot-light.png)

## What it does

- **Detects your GitHub sign-in** through the GitHub CLI (`gh`). On first launch it finds the signed-in account, creates the private `open-notes` repository, adds starter notes and settings, and pushes them. On later launches it paints the local checkout on the first frame and syncs with GitHub in the background.
- **Rich text editor.** A calm paper sheet with a formatting toolbar for headings, bold, italic, underline, strikethrough, quotes, bullet and numbered lists, code blocks, and links. `Ctrl/⌘ + B`, `I`, and `U` work from the keyboard, and `Enter` starts a new paragraph.
- **Folders that are real directories.** Create folders and subfolders, rename or delete them, and move notes between them. Empty folders are kept in Git with a `.gitkeep` file.
- **Search** across titles and note bodies (locked secret notes are excluded).
- **Preview mode** for a read-only view of a note. Opening a note shows it in Preview by default; switch to Write in the editor header (or press `Ctrl/⌘ E`). New notes start in Write mode.
- **Client-side encrypted secret notes.** Press **New secret note** to store sensitive text (env vars, credentials) in a secret note. Each secret note is sealed with AES-256-GCM under a key derived from your passphrase with Argon2id (fresh random nonce per seal), and only the encrypted envelope text is committed to GitHub. The passphrase is never saved to disk, `.open-notes.json`, notes, or logs; unlocking decrypts every secret note for the current session, and **Lock secrets** in the editor header drops the key and clears the decrypted text. There is no passphrase recovery. Secret filenames are opaque random names under `Secrets/` and never contain the title, and commit messages say "secret note" instead of the title.
- **Auto-save toggle.** Auto-save is on by default: edits settle for about a second, then become a commit and a push. Turn it off with the switch above the account row in the sidebar to work in manual-save mode.
- **Manual save when auto-save is off.** A Save button appears in the editor footer and `Ctrl/⌘ + S` saves immediately. Switching notes or folders, creating a note, closing the window, or quitting with unsaved changes opens an "Unsaved changes" prompt: Cancel, Save & continue, and for closing a Discard & close/quit option. The preference lives in `.open-notes.json` at the repository root, so it follows you to every machine.
- **Safe sync.** Pending changes are flushed on title submit and before a manual sync. Conflicts with remote edits are reported in a banner without losing local work.
- **Themes.** Open **Appearance** in the sidebar to pick a theme: System, Light, Dark, Paper, Sepia, Graphite, Midnight, Nord, or Carbon. System follows the desktop appearance, and the choice is saved in `.open-notes.json` like the other settings.
- **Compact scale.** The whole interface is rendered at 80% through `UI_SCALE` in `src/theme.rs`, so text, cards, inputs, and buttons stay dense. Change that constant to taste (for example `0.85` for larger or `0.75` for smaller).
- **Keyboard shortcuts:** `Ctrl/⌘ N` new note, `Ctrl/⌘ F` search, `Ctrl/⌘ S` save now, `Ctrl/⌘ E` toggle preview.

![Open Notes in dark mode](assets/screenshot-dark.png)

## Requirements

- Rust (edition 2024), built against Rune `dev` rev `fe9b5cfd5409a32d66958d3ecad4645197ae2c75`.
- [`gh`](https://cli.github.com) signed in (`gh auth login`), with Git credentials configured for GitHub (`gh auth setup-git` if Git cannot push). If the GitHub token lacks permission, `repo` scope is needed to create the repository.
- On Linux: the usual Rune runtime libraries (`libxkbcommon`, `libwayland-client`, a Vulkan driver or the built-in CPU fallback).

## Run

```sh
cargo run --release
```

The first launch creates the private `<your-github-login>/open-notes` repository for the account
`gh` is signed in as, if it does not exist yet. Existing repositories are simply pulled and
displayed.

Local checkout location: `$XDG_DATA_HOME/open-notes/repo` (default
`~/.local/share/open-notes/repo`). Set `OPEN_NOTES_DIR` to use a different checkout directory.

## Releases

There is no store involved. Downloadable builds are attached to this repository's
[Releases](../../releases) page as GitHub Release assets.

Tagging a version triggers `.github/workflows/release.yml`, which builds the optimized Linux
binary on Ubuntu and attaches `open-notes-<tag>-linux-x86_64.tar.gz` plus a `.sha256` checksum
to that tag's release:

```sh
git tag v0.2.0
git push origin v0.2.0
```

To make the same artifact locally without CI:

```sh
cargo build --release
tar -czf open-notes-v0.2.0-linux-x86_64.tar.gz -C target/release open-notes
sha256sum open-notes-v0.2.0-linux-x86_64.tar.gz > open-notes-v0.2.0-linux-x86_64.tar.gz.sha256
gh release create v0.2.0 open-notes-v0.2.0-linux-x86_64.tar.gz open-notes-v0.2.0-linux-x86_64.tar.gz.sha256 \
  --title "Open Notes v0.2.0" --generate-notes
```

The binary links against the system glibc and needs `gh` and `git` at runtime. macOS and
Windows artifacts can be added as extra jobs in the same workflow; the source is portable, but
only Linux has been built and tested so far.

## How storage works

```
open-notes/
  .open-notes.json
  Welcome.md
  Ideas/
    Reading list.md
    Projects/
      Open Notes.md
  Secrets/
    4f1c9a7d2e8b6031.secret
```

- One note is one `.md` file. The file name (without `.md`) is the note title; body formatting is stored as Markdown.
- A secret note is one opaque `Secrets/<16 random hex>.secret` file containing a plain-text envelope (`open-notes-secret-v1`, Argon2id parameters `m=19456,t=2,p=1`, salt, nonce, and base64 AES-256-GCM ciphertext). The encrypted plaintext is the title line, a newline, and the Markdown body; the passphrase is only held in memory while unlocked and is never written to the repository. `Secrets/` is a normal folder in Git and can be renamed, and deleting a secret note deletes its file like any other note.
- `.open-notes.json` is a hidden settings file in the repository (`{"version": 1, "auto_save": true, "theme": "system"}`). Toggling Auto-save or Dark mode commits and pushes it like a note, so the settings are shared by every machine. Older repositories get the file on their next launch.
- Rich-text marks map to Markdown (`**bold**`, `_italic_`, `<u>underline</u>`, `~~strike~~`, `` `code` ``, links, `#` headings, `>` quotes, lists, and fenced code blocks). Underline uses inline HTML because Markdown has no native underline.
- A save writes changed files, removes renamed or deleted paths, commits with the GitHub account as author, rebases onto `origin/<default-branch>` if another machine pushed, and pushes. Secret notes keep their opaque path when the title changes; commit messages for them use the generic "secret note" label so encrypted titles never leak into history.
- A GitHub save is readable and editable anywhere, including directly on GitHub. Secret note envelopes are readable as ciphertext only.

## Speed

Open Notes is designed to feel instant:

- **Warm starts paint from disk.** If a local checkout exists, the first frame is built from it without network or child processes; GitHub sync runs in the background and merges remote changes when it finishes. A cold first launch shows the splash while it clones.
- **Off-thread everything.** Account checks, clone/fetch/rebase/commit/push, and autosave all run on Rune's `Latest` worker pool. The UI thread never touches files or the network while handling frames.
- **Memoized panes.** The sidebar tree of folders and notes is cached with `memo_with_hash`, so typing in a note and moving the caret only rebuild the editor. Note snippets are rescanned on save instead of on every keystroke.
- **Parallel startup probes.** The signed-in account lookup and repository lookup overlap, so startup waits for one network round trip instead of two.
- **Zero idle draw.** The view returns `false` from `poll` when nothing changed, so Rune skips frames while the window is at rest.
- **Optimized release build.** `[profile.release]` uses thin LTO and strips symbols.

Measured in this repo with the ignored typing benchmark (`cargo test bench_typing_frame_cost -- --ignored --nocapture`, debug build, 4-note demo library, 120 frames): the frame build cost went from **0.217 ms to 0.170 ms per frame** (about 22% less) after memoizing the panes and deferring snippet scans. Warm local first frames in the headless debug harness paint in about **0.19 s** instead of waiting roughly 3.6 s for the GitHub sync.

## Verify

```sh
cargo test
```

The tests cover Markdown round-tripping with Rune's rich-text model, title and folder sanitization, search and folder filtering, save-operation planning, folder and note moves, auto-save and unsaved-change prompts, settings JSON storage, local snapshot loading, secret-note encryption/decryption and locked-vault behavior, and Git persistence against a local bare remote (including rebase onto a remote edit from another clone).

Headless snapshots (no display server needed):

```sh
cargo run -- --scene ready --theme light --snap target/ready-light.png
cargo run -- --scene ready --theme dark --snap target/ready-dark.png
```

Other scenes: `preview`, `dialog`, `new-folder`, `link`, `manual`, `manual-dirty`, `unsaved`, `secret`, `unlock`, `appearance`, `empty`, `welcome`, `error`, `loading`.
`scripts/e2e.json` is a scripted input run (new note, type title and body) used with a temporary
bare remote and `OPEN_NOTES_DIR`.

## Layout

| File | Purpose |
| --- | --- |
| `src/main.rs` | App spec, window setup, scenes, headless settle hook |
| `src/state.rs` | Notes, folders, dialogs, autosave debounce, sync state machine |
| `src/storage.rs` | GitHub account detection, repo setup, checkout, pull/rebase/commit/push |
| `src/markdown.rs` | Rich `TextEdit` ⟷ Markdown conversion |
| `src/secret.rs` | Argon2id + AES-256-GCM secret-note envelope encryption |
| `src/theme.rs` | Palettes, type scale, line icons |
| `src/view.rs` and `src/view/*` | Sidebar, note list, editor sheet, dialogs, onboarding, widgets |
