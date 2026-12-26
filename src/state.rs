//! Application state and the pure operations the views invoke.
//!
//! Notes and folders are held in memory for instant UI, while GitHub persistence runs off-thread
//! through `rune::Latest`. Every mutation marks affected notes dirty; `poll` debounces edits and
//! hands a batch of filesystem operations to storage.

use std::collections::BTreeSet;
use std::time::Duration;

use rune::{Block, CloseResponse, Latest, Mark, QuitResponse, TextEdit, Tx, Waker};

use crate::markdown;
use crate::secret::{self, SecretKey};
use crate::storage::{self, Account, BootData, FileData, Op, PersistJob, StorageError};
use crate::theme::Theme;

pub const AUTOSAVE_DELAY_SECS: f64 = 1.1;

pub enum Phase {
    Loading,
    Auth(String),
    Error(String),
    Ready,
}

pub struct Note {
    pub id: u64,
    pub folder: String,
    pub path: String,
    pub remote_path: Option<String>,
    pub title: TextEdit,
    pub edit: TextEdit,
    pub snippet: String,
    pub words: usize,
    pub updated_ms: i64,
    pub dirty: bool,
    pub rev: u64,
    pub secret: bool,
    pub locked: bool,
    pub secret_raw: String,
}

impl Note {
    pub fn display_title(&self) -> String {
        if self.secret && self.locked {
            return "Locked secret".into();
        }
        let t = self.title.text.trim();
        if t.is_empty() {
            "Untitled".into()
        } else {
            t.to_string()
        }
    }
}

/// What to do after the user answers an "unsaved changes" prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterUnsaved {
    SelectNote(u64),
    SelectFolder(Option<String>),
    NewNote,
    NewSecretNote,
    CloseWindow,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecretAction {
    OpenNote(u64),
    NewSecretNote,
}

pub enum Dialog {
    NewFolder {
        parent: String,
        name: TextEdit,
        error: Option<String>,
    },
    RenameFolder {
        folder: String,
        name: TextEdit,
        error: Option<String>,
    },
    DeleteFolder {
        folder: String,
        count: usize,
    },
    DeleteNote {
        note_id: u64,
        title: String,
    },
    MoveNote {
        note_id: u64,
    },
    Link {
        url: TextEdit,
        error: Option<String>,
    },
    Unsaved {
        after: AfterUnsaved,
        saving: bool,
        error: Option<String>,
    },
    UnlockSecret {
        action: SecretAction,
        passphrase: TextEdit,
        error: Option<String>,
    },
    CreateSecretPassphrase {
        action: SecretAction,
        passphrase: TextEdit,
        confirm: TextEdit,
        error: Option<String>,
    },
    Appearance,
}

struct SentNote {
    id: u64,
    path: String,
    rev: u64,
}

pub struct State {
    // Connection
    pub phase: Phase,
    pub account: Option<Account>,
    pub branch: String,
    pub boot: Latest<Result<BootData, StorageError>>,
    pub persist: Latest<Result<(), StorageError>>,
    pub refresh: Latest<Result<BootData, StorageError>>,
    pub boot_started: bool,

    // Library
    pub notes: Vec<Note>,
    pub folders: BTreeSet<String>,
    pub selected_folder: Option<String>,
    pub selected_note: Option<u64>,
    pub collapsed: BTreeSet<String>,
    pub search: TextEdit,
    pub preview: bool,
    pub dialog: Option<Dialog>,
    pub next_id: u64,
    pub secret_key: Option<SecretKey>,

    // Persistence
    pub auto_save: bool,
    pub theme: Theme,
    applied_theme: Option<Theme>,
    settings_dirty: bool,
    settings_rev: u64,
    pending_ops: Vec<Op>,
    pending_deletes: Vec<String>,
    pub dirty: bool,
    after_save: Option<AfterUnsaved>,
    save_due: Option<f64>,
    save_in_flight: bool,
    pub saving: bool,
    pub save_error: Option<String>,
    inflight_notes: Vec<SentNote>,
    inflight_ops_len: usize,
    inflight_deletes_len: usize,
    inflight_settings_rev: Option<u64>,
    sync_after_save: bool,
    pub syncing: bool,
    pub sync_error: Option<String>,
    pub last_saved_ms: i64,
    pub selection_tick: u64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            phase: Phase::Loading,
            account: None,
            branch: String::new(),
            boot: Latest::default(),
            persist: Latest::default(),
            refresh: Latest::default(),
            boot_started: false,
            notes: Vec::new(),
            folders: BTreeSet::new(),
            selected_folder: None,
            selected_note: None,
            collapsed: BTreeSet::new(),
            search: TextEdit::new(""),
            preview: false,
            dialog: None,
            next_id: 1,
            secret_key: None,
            auto_save: true,
            theme: Theme::System,
            applied_theme: Some(Theme::System),
            settings_dirty: false,
            settings_rev: 0,
            pending_ops: Vec::new(),
            pending_deletes: Vec::new(),
            dirty: false,
            after_save: None,
            save_due: None,
            save_in_flight: false,
            saving: false,
            save_error: None,
            inflight_notes: Vec::new(),
            inflight_ops_len: 0,
            inflight_deletes_len: 0,
            inflight_settings_rev: None,
            sync_after_save: false,
            syncing: false,
            sync_error: None,
            last_saved_ms: 0,
            selection_tick: 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Path helpers (pure, unit tested)
// ---------------------------------------------------------------------------

pub fn folder_of(path: &str) -> &str {
    path.rsplit_once('/')
        .map(|(folder, _)| folder)
        .unwrap_or("")
}

pub fn file_name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn title_from_path(path: &str) -> String {
    let name = file_name_of(path);
    if name.len() >= 3 && name[name.len() - 3..].eq_ignore_ascii_case(".md") {
        name[..name.len() - 3].to_string()
    } else {
        name.to_string()
    }
}

pub fn join_folder(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_string()
    } else {
        format!("{folder}/{name}")
    }
}

pub fn sanitize_title(raw: &str) -> String {
    let mut out = String::new();
    let mut last_space = false;
    for ch in raw.trim().chars() {
        let mapped = match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        };
        if mapped == ' ' || mapped == '\t' {
            if !last_space && !out.is_empty() {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(mapped);
            last_space = false;
        }
    }
    let mut out = out.trim().trim_matches('.').trim().to_string();
    if out.starts_with('.') {
        out = out.trim_start_matches('.').trim().to_string();
    }
    if out.chars().count() > 80 {
        out = out
            .chars()
            .take(80)
            .collect::<String>()
            .trim_end()
            .to_string();
    }
    if out.is_empty() {
        "Untitled".into()
    } else {
        out
    }
}

pub fn sanitize_folder_name(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = collapsed.trim_matches('.').trim().to_string();
    if out.chars().count() > 60 {
        out = out
            .chars()
            .take(60)
            .collect::<String>()
            .trim_end()
            .to_string();
    }
    out
}

pub fn snippet_of(text: &str) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for (idx, ch) in flat.chars().enumerate() {
        if idx >= 140 {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

pub fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

fn unique_path_in(notes: &[Note], folder: &str, stem: &str, ignore_id: Option<u64>) -> String {
    let mut n = 1;
    loop {
        let name = if n == 1 {
            stem.to_string()
        } else {
            format!("{stem} {n}")
        };
        let candidate = join_folder(folder, &format!("{name}.md"));
        let taken = notes.iter().any(|other| {
            Some(other.id) != ignore_id && other.path.eq_ignore_ascii_case(&candidate)
        });
        if !taken {
            return candidate;
        }
        n += 1;
    }
}

fn desired_path_for(notes: &[Note], note: &Note) -> String {
    let stem = sanitize_title(&note.title.text);
    unique_path_in(notes, &note.folder, &stem, Some(note.id))
}

fn note_from_file(id: u64, folder: String, file: FileData) -> Note {
    let is_secret = storage::is_secret_path(&file.path);
    if is_secret {
        return Note {
            id,
            folder,
            path: file.path.clone(),
            remote_path: Some(file.path),
            title: TextEdit::new(""),
            edit: markdown::from_markdown(""),
            snippet: String::new(),
            words: 0,
            updated_ms: file.modified_ms,
            dirty: false,
            rev: 0,
            secret: true,
            locked: true,
            secret_raw: file.content,
        };
    }
    let title = title_from_path(&file.path);
    let edit = markdown::from_markdown(&file.content);
    Note {
        id,
        folder,
        path: file.path.clone(),
        remote_path: Some(file.path),
        title: TextEdit::new(title),
        snippet: snippet_of(&edit.text),
        words: word_count(&edit.text),
        edit,
        updated_ms: file.modified_ms,
        dirty: false,
        rev: 0,
        secret: false,
        locked: false,
        secret_raw: String::new(),
    }
}

/// Decrypt one locked secret note in place with the session key.
fn decrypt_secret_note(note: &mut Note, key: &SecretKey) -> Result<(), secret::SecretError> {
    if !note.secret || note.secret_raw.is_empty() {
        return Ok(());
    }
    let (title, body) = secret::open(key, &note.secret_raw)?;
    let edit = markdown::from_markdown(&body);
    let snippet = snippet_of(&edit.text);
    let words = word_count(&edit.text);
    note.title.replace_text(&title);
    note.edit = edit;
    note.snippet = snippet;
    note.words = words;
    note.locked = false;
    note.dirty = false;
    Ok(())
}

fn unique_secret_path(notes: &[Note], folder: &str) -> String {
    loop {
        let name = secret::opaque_secret_name()
            .unwrap_or_else(|_| format!("{:016x}.secret", storage::now_ms() as u64));
        let candidate = join_folder(folder, &name);
        if !notes
            .iter()
            .any(|n| n.path.eq_ignore_ascii_case(&candidate))
        {
            return candidate;
        }
    }
}

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

impl State {
    pub fn attach_waker(&self, waker: Waker) {
        self.boot.set_waker(waker.clone());
        self.persist.set_waker(waker.clone());
        self.refresh.set_waker(waker);
    }

    pub fn start_boot(&mut self) {
        if self.boot_started {
            return;
        }
        self.boot_started = true;
        // Warm starts paint the local checkout right away, then sync with GitHub in the
        // background. Cold starts show the splash until the initial clone finishes.
        if let Some(data) = storage::local_snapshot() {
            self.install_boot(data, false);
            self.phase = Phase::Ready;
            self.last_saved_ms = storage::now_ms();
            self.syncing = true;
        }
        self.boot.request((), |_| storage::boot());
    }

    pub fn retry_boot(&mut self) {
        self.boot_started = true;
        self.boot.request((), |_| storage::boot());
    }

    fn install_boot(&mut self, data: BootData, preserve: bool) {
        let selected_path = if preserve {
            self.selected_note
                .and_then(|id| self.note(id).map(|n| n.path.clone()))
        } else {
            None
        };
        let keep_folder = if preserve {
            self.selected_folder.clone()
        } else {
            None
        };
        self.account = Some(data.account);
        self.branch = data.branch;
        let mut folders: BTreeSet<String> = data.folders.into_iter().collect();
        let mut notes = Vec::with_capacity(data.files.len());
        for file in data.files {
            let folder = folder_of(&file.path).to_string();
            let mut parent = folder.as_str();
            while !parent.is_empty() {
                folders.insert(parent.to_string());
                parent = folder_of(parent);
            }
            let id = self.next_id;
            self.next_id += 1;
            let mut note = note_from_file(id, folder, file);
            if note.secret
                && !note.secret_raw.is_empty()
                && let Some(key) = self.secret_key.as_ref()
            {
                let _ = decrypt_secret_note(&mut note, key);
            }
            notes.push(note);
        }
        self.notes = notes;
        self.folders = folders;
        self.selected_folder = keep_folder.filter(|f| self.folders.contains(f));
        self.selected_note =
            selected_path.and_then(|p| self.notes.iter().find(|n| n.path == p).map(|n| n.id));
        if !preserve && self.selected_note.is_none() {
            self.selected_note = self
                .notes
                .iter()
                .find(|n| n.folder.is_empty() && n.display_title().eq_ignore_ascii_case("Welcome"))
                .map(|n| n.id);
        }
        self.pending_ops.clear();
        self.pending_deletes.clear();
        self.collapsed.retain(|f| self.folders.contains(f));
        self.auto_save = data.settings.auto_save;
        self.theme = data.settings.theme;
        self.settings_dirty = false;
        self.inflight_settings_rev = None;
        self.dirty = false;
        self.save_due = None;
        self.save_error = None;
        self.sync_after_save = false;
        if !self.notes.iter().any(|n| Some(n.id) == self.selected_note) {
            self.selected_note = None;
        }
        let kept_selection = preserve && self.selected_note.is_some();
        if self.selected_note.is_none() {
            self.selected_note = self.visible_notes().first().map(|n| n.id);
        }
        if self.selected_note.is_some() && !kept_selection {
            self.preview = true;
        }
        if let Some(Dialog::MoveNote { note_id }) = &self.dialog
            && !self.notes.iter().any(|n| n.id == *note_id)
        {
            self.dialog = None;
        }
    }

    pub fn note(&self, id: u64) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }

    pub fn selected(&self) -> Option<&Note> {
        self.selected_note.and_then(|id| self.note(id))
    }

    pub fn visible_notes(&self) -> Vec<&Note> {
        let query = self.search.text.trim().to_lowercase();
        let mut out: Vec<&Note> = self
            .notes
            .iter()
            .filter(|n| self.note_in_selected_folder(n))
            .filter(|n| query.is_empty() || note_matches(n, &query))
            .collect();
        out.sort_by(|a, b| {
            b.updated_ms.cmp(&a.updated_ms).then_with(|| {
                a.title
                    .text
                    .to_lowercase()
                    .cmp(&b.title.text.to_lowercase())
            })
        });
        out
    }

    fn note_in_selected_folder(&self, note: &Note) -> bool {
        match &self.selected_folder {
            None => true,
            Some(folder) => {
                note.folder == *folder || note.folder.starts_with(&format!("{folder}/"))
            }
        }
    }

    pub fn folder_count(&self, folder: &str) -> usize {
        let prefix = format!("{folder}/");
        self.notes
            .iter()
            .filter(|n| n.folder == folder || n.folder.starts_with(&prefix))
            .count()
    }

    pub fn total_count(&self) -> usize {
        self.notes.len()
    }

    /// Folders in tree order, skipping anything under a collapsed ancestor.
    pub fn visible_folders(&self) -> Vec<(&str, usize, bool)> {
        let mut out = Vec::new();
        for folder in &self.folders {
            if self.is_hidden_by_collapse(folder) {
                continue;
            }
            let depth = folder.matches('/').count();
            let has_children = self
                .folders
                .iter()
                .any(|f| f.starts_with(&format!("{folder}/")));
            out.push((folder.as_str(), depth, has_children));
        }
        out
    }

    fn is_hidden_by_collapse(&self, folder: &str) -> bool {
        let mut cur = folder;
        while let Some((parent, _)) = cur.rsplit_once('/') {
            if self.collapsed.contains(parent) {
                return true;
            }
            cur = parent;
        }
        false
    }

    pub fn has_search(&self) -> bool {
        !self.search.text.trim().is_empty()
    }

    // -----------------------------------------------------------------------
    // Preferences
    // -----------------------------------------------------------------------

    /// Flip auto-save; the setting is saved to `.open-notes.json` in the notes repository on the
    /// next poll (and combined with a pending notes save when auto-save is being turned on).
    pub fn toggle_auto_save(&mut self) {
        self.auto_save = !self.auto_save;
        self.save_due = None;
        self.save_error = None;
        self.settings_dirty = true;
        self.settings_rev = self.settings_rev.wrapping_add(1);
    }

    pub fn set_theme(&mut self, theme: Theme) {
        if self.theme == theme {
            return;
        }
        self.theme = theme;
        self.save_error = None;
        self.settings_dirty = true;
        self.settings_rev = self.settings_rev.wrapping_add(1);
    }

    pub fn open_appearance_dialog(&mut self) {
        self.dialog = Some(Dialog::Appearance);
    }

    fn has_manual_unsaved(&self) -> bool {
        !self.auto_save && self.dirty
    }

    // -----------------------------------------------------------------------
    // Selection
    // -----------------------------------------------------------------------

    pub fn select_folder(&mut self, folder: Option<String>, tx: &mut Tx) {
        let target = folder.filter(|f| self.folders.contains(f));
        if self.selected_folder == target {
            return;
        }
        if self.has_manual_unsaved() {
            self.open_unsaved_dialog(AfterUnsaved::SelectFolder(target), tx);
            return;
        }
        self.apply_select_folder(target, tx);
    }

    fn apply_select_folder(&mut self, folder: Option<String>, tx: &mut Tx) {
        self.selected_folder = folder.filter(|f| self.folders.contains(f));
        let current_visible = self
            .selected_note
            .is_some_and(|id| self.visible_notes().iter().any(|n| n.id == id));
        if !current_visible {
            self.selected_note = self.visible_notes().first().map(|n| n.id);
            self.preview = self.selected_note.is_some();
        }
        tx.instant();
    }

    pub fn select_note(&mut self, id: u64, tx: &mut Tx) {
        if !self.notes.iter().any(|n| n.id == id) {
            return;
        }
        if self.selected_note == Some(id) {
            self.preview = false;
            tx.focus("note-editor", false);
            return;
        }
        if self.has_manual_unsaved() {
            self.open_unsaved_dialog(AfterUnsaved::SelectNote(id), tx);
            return;
        }
        self.apply_select_note(id, tx);
    }

    fn apply_select_note(&mut self, id: u64, tx: &mut Tx) {
        let Some(folder) = self.note(id).map(|n| n.folder.clone()) else {
            return;
        };
        self.selected_note = Some(id);
        self.selected_folder = if folder.is_empty() {
            None
        } else {
            Some(folder)
        };
        self.preview = true;
        self.dialog = None;
        tx.focus("note-editor", false);
    }

    pub fn select_folder_in_tree(&mut self, folder: &str) {
        if self.folders.contains(folder) {
            self.selected_folder = Some(folder.to_string());
        }
    }

    pub fn note_matches_query(&self, note: &Note) -> bool {
        let query = self.search.text.trim().to_lowercase();
        query.is_empty() || note_matches(note, &query)
    }

    pub fn toggle_collapsed(&mut self, folder: &str) {
        if self.collapsed.contains(folder) {
            self.collapsed.remove(folder);
        } else {
            self.collapsed.insert(folder.to_string());
        }
    }

    // -----------------------------------------------------------------------
    // Editing
    // -----------------------------------------------------------------------

    fn mark_state_dirty(&mut self) {
        self.dirty = true;
        self.save_due = None;
        if self.save_error.is_some() {
            self.save_error = None;
        }
    }

    fn touch_note(&mut self, id: u64, bump_time: bool) {
        let now = storage::now_ms();
        let mut found = false;
        if let Some(note) = self.notes.iter_mut().find(|n| n.id == id) {
            if bump_time && !note.dirty {
                note.updated_ms = now;
            }
            note.dirty = true;
            note.rev = note.rev.wrapping_add(1);
            found = true;
        }
        if found {
            self.mark_state_dirty();
            self.selection_tick = self.selection_tick.wrapping_add(1);
        }
    }

    pub fn content_changed(&mut self, id: u64) {
        // Only the word count updates live; snippets refresh on save so the notes list can stay
        // memoized while typing.
        if let Some(note) = self.notes.iter_mut().find(|n| n.id == id) {
            note.words = word_count(&note.edit.text);
        }
        self.touch_note(id, true);
    }

    pub fn title_changed(&mut self, id: u64) {
        self.touch_note(id, true);
    }

    pub fn selection_changed(&mut self) {
        self.selection_tick = self.selection_tick.wrapping_add(1);
    }

    pub fn note_title_submitted(&mut self, tx: &mut Tx) {
        tx.focus("note-editor", false);
        if self.auto_save {
            self.save_now();
        }
    }

    pub fn toggle_mark(&mut self, mark: Mark, tx: &mut Tx) {
        let Some(id) = self.selected_note else { return };
        if let Some(note) = self.notes.iter_mut().find(|n| n.id == id) {
            note.edit.toggle_mark(mark);
        }
        self.touch_note(id, true);
        tx.focus("note-editor", false);
    }

    pub fn toggle_block(&mut self, block: Block, tx: &mut Tx) {
        let Some(id) = self.selected_note else { return };
        if let Some(note) = self.notes.iter_mut().find(|n| n.id == id) {
            note.edit.toggle_block(block);
        }
        self.touch_note(id, true);
        tx.focus("note-editor", false);
    }

    // -----------------------------------------------------------------------
    // Notes + folders
    // -----------------------------------------------------------------------

    pub fn new_note(&mut self, tx: &mut Tx) {
        if !matches!(self.phase, Phase::Ready) {
            return;
        }
        if self.has_manual_unsaved() {
            self.open_unsaved_dialog(AfterUnsaved::NewNote, tx);
            return;
        }
        self.apply_new_note(tx);
    }

    pub fn new_secret_note(&mut self, tx: &mut Tx) {
        if !matches!(self.phase, Phase::Ready) {
            return;
        }
        if self.has_manual_unsaved() {
            self.open_unsaved_dialog(AfterUnsaved::NewSecretNote, tx);
            return;
        }
        self.begin_new_secret_note(tx);
    }

    fn begin_new_secret_note(&mut self, tx: &mut Tx) {
        if self.secret_key.is_some() {
            self.apply_new_secret_note(tx);
            return;
        }
        let has_secret_notes = self.notes.iter().any(|n| n.secret);
        if has_secret_notes {
            self.dialog = Some(Dialog::UnlockSecret {
                action: SecretAction::NewSecretNote,
                passphrase: TextEdit::new("").secure(),
                error: None,
            });
        } else {
            self.dialog = Some(Dialog::CreateSecretPassphrase {
                action: SecretAction::NewSecretNote,
                passphrase: TextEdit::new("").secure(),
                confirm: TextEdit::new("").secure(),
                error: None,
            });
        }
    }

    fn apply_new_secret_note(&mut self, tx: &mut Tx) {
        let folder = "Secrets".to_string();
        self.folders.insert(folder.clone());
        let path = unique_secret_path(&self.notes, &folder);
        let id = self.next_id;
        self.next_id += 1;
        let note = Note {
            id,
            folder,
            path,
            remote_path: None,
            title: TextEdit::new("Untitled"),
            edit: markdown::from_markdown(""),
            snippet: String::new(),
            words: 0,
            updated_ms: storage::now_ms(),
            dirty: true,
            rev: 1,
            secret: true,
            locked: false,
            secret_raw: String::new(),
        };
        self.notes.insert(0, note);
        self.selected_folder = Some("Secrets".into());
        self.search.replace_text("");
        self.selected_note = Some(id);
        self.preview = false;
        self.dialog = None;
        self.mark_state_dirty();
        tx.instant();
        tx.focus("note-title", true);
    }

    pub fn open_unlock_secret_dialog(&mut self, note_id: u64) {
        if !self.notes.iter().any(|n| n.id == note_id && n.secret) {
            return;
        }
        self.dialog = Some(Dialog::UnlockSecret {
            action: SecretAction::OpenNote(note_id),
            passphrase: TextEdit::new("").secure(),
            error: None,
        });
    }

    pub fn submit_unlock_secret(&mut self, tx: &mut Tx) {
        let Some(Dialog::UnlockSecret {
            action, passphrase, ..
        }) = &self.dialog
        else {
            return;
        };
        let action = action.clone();
        let passphrase_text = passphrase.text.clone();
        if passphrase_text.is_empty() {
            if let Some(Dialog::UnlockSecret { error, .. }) = &mut self.dialog {
                *error = Some("Enter your passphrase.".into());
            }
            return;
        }
        let target_raw = match &action {
            SecretAction::OpenNote(id) => self
                .note(*id)
                .filter(|n| n.secret && !n.secret_raw.is_empty())
                .map(|n| n.secret_raw.clone()),
            SecretAction::NewSecretNote => None,
        };
        let Some(raw) = target_raw.or_else(|| {
            self.notes
                .iter()
                .find(|n| n.secret && !n.secret_raw.is_empty())
                .map(|n| n.secret_raw.clone())
        }) else {
            if let Some(Dialog::UnlockSecret { error, .. }) = &mut self.dialog {
                *error = Some("There are no encrypted notes to unlock.".into());
            }
            return;
        };
        let envelope = match secret::parse_envelope(&raw) {
            Ok(envelope) => envelope,
            Err(_) => {
                self.clear_secret_passphrase();
                if let Some(Dialog::UnlockSecret { error, .. }) = &mut self.dialog {
                    *error = Some("This secret note file is damaged and can't be opened.".into());
                }
                return;
            }
        };
        let key = match secret::derive_key(&passphrase_text, &envelope.salt, envelope.params) {
            Ok(key) => key,
            Err(_) => {
                self.clear_secret_passphrase();
                if let Some(Dialog::UnlockSecret { error, .. }) = &mut self.dialog {
                    *error = Some("Couldn't derive a key from that passphrase.".into());
                }
                return;
            }
        };
        if secret::open_envelope(&key, &envelope).is_err() {
            self.clear_secret_passphrase();
            if let Some(Dialog::UnlockSecret { error, .. }) = &mut self.dialog {
                *error = Some("That passphrase didn't unlock your secret notes.".into());
            }
            let _ = tx;
            return;
        }

        // Success: remember the key for this session and decrypt every secret note.
        let key = {
            for note in &mut self.notes {
                if note.secret && !note.secret_raw.is_empty() {
                    let _ = decrypt_secret_note(note, &key);
                }
            }
            key
        };
        self.secret_key = Some(key);
        self.clear_secret_passphrase();
        self.dialog = None;
        match action {
            SecretAction::OpenNote(id) => self.apply_select_note(id, tx),
            SecretAction::NewSecretNote => self.apply_new_secret_note(tx),
        }
    }

    pub fn submit_create_secret_passphrase(&mut self, tx: &mut Tx) {
        let Some(Dialog::CreateSecretPassphrase {
            action,
            passphrase,
            confirm,
            ..
        }) = &self.dialog
        else {
            return;
        };
        let action = action.clone();
        let passphrase_text = passphrase.text.clone();
        let confirm_text = confirm.text.clone();
        if passphrase_text.is_empty() {
            if let Some(Dialog::CreateSecretPassphrase { error, .. }) = &mut self.dialog {
                *error = Some("Enter a passphrase.".into());
            }
            return;
        }
        if passphrase_text.chars().count() < 8 {
            if let Some(Dialog::CreateSecretPassphrase { error, .. }) = &mut self.dialog {
                *error = Some("Use at least 8 characters for the passphrase.".into());
            }
            return;
        }
        if passphrase_text != confirm_text {
            if let Some(Dialog::CreateSecretPassphrase { error, .. }) = &mut self.dialog {
                *error = Some("The passphrases don't match.".into());
            }
            return;
        }
        let key = match secret::create_key(&passphrase_text) {
            Ok(key) => key,
            Err(_) => {
                if let Some(Dialog::CreateSecretPassphrase { error, .. }) = &mut self.dialog {
                    *error = Some("Couldn't create the encryption key.".into());
                }
                return;
            }
        };
        self.secret_key = Some(key);
        self.clear_secret_passphrase();
        self.dialog = None;
        match action {
            SecretAction::NewSecretNote => self.apply_new_secret_note(tx),
            SecretAction::OpenNote(id) => {
                if let Some(note) = self.notes.iter_mut().find(|n| n.id == id)
                    && note.secret
                    && !note.secret_raw.is_empty()
                    && let Some(key) = self.secret_key.as_ref()
                {
                    let _ = decrypt_secret_note(note, key);
                }
                self.apply_select_note(id, tx);
            }
        }
    }

    fn clear_secret_passphrase(&mut self) {
        if let Some(Dialog::UnlockSecret { passphrase, .. }) = &mut self.dialog {
            passphrase.replace_text("");
        }
        if let Some(Dialog::CreateSecretPassphrase {
            passphrase,
            confirm,
            ..
        }) = &mut self.dialog
        {
            passphrase.replace_text("");
            confirm.replace_text("");
        }
    }

    /// Drop the session key and clear every decrypted secret note. Refuses while a secret note
    /// has unsaved edits so plaintext is never discarded silently.
    pub fn lock_secrets(&mut self) -> bool {
        if self.notes.iter().any(|n| n.secret && !n.locked && n.dirty) {
            return false;
        }
        self.secret_key = None;
        for note in &mut self.notes {
            if note.secret {
                note.title.replace_text("");
                note.edit = markdown::from_markdown("");
                note.snippet.clear();
                note.words = 0;
                note.locked = true;
                note.dirty = false;
            }
        }
        true
    }

    fn apply_new_note(&mut self, tx: &mut Tx) {
        let folder = self.selected_folder.clone().unwrap_or_default();
        let path = unique_path_in(&self.notes, &folder, "Untitled", None);
        let id = self.next_id;
        self.next_id += 1;
        let note = Note {
            id,
            folder,
            path,
            remote_path: None,
            title: TextEdit::new("Untitled"),
            edit: markdown::from_markdown(""),
            snippet: String::new(),
            words: 0,
            updated_ms: storage::now_ms(),
            dirty: true,
            rev: 1,
            secret: false,
            locked: false,
            secret_raw: String::new(),
        };
        self.notes.insert(0, note);
        self.search.replace_text("");
        self.selected_note = Some(id);
        self.preview = false;
        self.dialog = None;
        self.mark_state_dirty();
        tx.instant();
        tx.focus("note-title", true);
    }

    pub fn delete_note(&mut self, id: u64, tx: &mut Tx) {
        let Some(pos) = self.notes.iter().position(|n| n.id == id) else {
            return;
        };
        let removed = self.notes.remove(pos);
        if let Some(path) = removed.remote_path
            && !self.pending_deletes.contains(&path)
        {
            self.pending_deletes.push(path);
        }
        if self.selected_note == Some(id) {
            self.selected_note = self.visible_notes().first().map(|n| n.id);
            self.preview = self.selected_note.is_some();
            if self.selected_note.is_some() {
                tx.focus("note-editor", false);
            }
        }
        self.mark_state_dirty();
    }

    pub fn open_new_folder_dialog(&mut self) {
        let parent = self.selected_folder.clone().unwrap_or_default();
        self.dialog = Some(Dialog::NewFolder {
            parent,
            name: TextEdit::new(""),
            error: None,
        });
    }

    pub fn open_rename_folder_dialog(&mut self) {
        let Some(folder) = self.selected_folder.clone() else {
            return;
        };
        let name = folder.rsplit('/').next().unwrap_or(&folder).to_string();
        self.dialog = Some(Dialog::RenameFolder {
            folder,
            name: TextEdit::new(name),
            error: None,
        });
    }

    pub fn open_delete_folder_dialog(&mut self) {
        let Some(folder) = self.selected_folder.clone() else {
            return;
        };
        let prefix = format!("{folder}/");
        let count = self
            .notes
            .iter()
            .filter(|n| n.folder == folder || n.folder.starts_with(&prefix))
            .count();
        self.dialog = Some(Dialog::DeleteFolder { folder, count });
    }

    pub fn open_delete_note_dialog(&mut self) {
        let Some(note) = self.selected() else { return };
        let note_id = note.id;
        let title = note.display_title();
        self.dialog = Some(Dialog::DeleteNote { note_id, title });
    }

    pub fn delete_note_now(&mut self, tx: &mut Tx) {
        let Some(Dialog::DeleteNote { note_id, .. }) = &self.dialog else {
            return;
        };
        let id = *note_id;
        self.dialog = None;
        self.delete_note(id, tx);
    }

    pub fn open_move_dialog(&mut self) {
        let Some(note_id) = self.selected_note else {
            return;
        };
        self.dialog = Some(Dialog::MoveNote { note_id });
    }

    pub fn open_link_dialog(&mut self) {
        let Some(note) = self.selected() else { return };
        let existing = note.edit.active_link().map(str::to_string);
        let selected = note.edit.selected().trim().to_string();
        let initial = existing
            .or_else(|| {
                if selected.starts_with("http://") || selected.starts_with("https://") {
                    Some(selected)
                } else {
                    None
                }
            })
            .unwrap_or_default();
        self.dialog = Some(Dialog::Link {
            url: TextEdit::new(initial),
            error: None,
        });
    }

    pub fn close_dialog(&mut self, tx: &mut Tx) {
        if matches!(self.dialog, Some(Dialog::Unsaved { saving: true, .. })) {
            return;
        }
        self.clear_secret_passphrase();
        let had = self.dialog.take().is_some();
        if had && self.selected_note.is_some() && matches!(self.phase, Phase::Ready) {
            tx.focus("note-editor", false);
        }
    }

    fn open_unsaved_dialog(&mut self, after: AfterUnsaved, _tx: &mut Tx) {
        if matches!(self.dialog, Some(Dialog::Unsaved { .. })) {
            return;
        }
        self.dialog = Some(Dialog::Unsaved {
            after,
            saving: false,
            error: None,
        });
    }

    /// Save the pending changes and then continue with the action that needed a clean state.
    pub fn unsaved_save(&mut self, tx: &mut Tx) {
        let Some(Dialog::Unsaved {
            after,
            saving,
            error,
        }) = &mut self.dialog
        else {
            return;
        };
        if *saving {
            return;
        }
        let after = after.clone();
        *saving = true;
        *error = None;
        self.save_error = None;
        self.dirty = true;
        self.save_due = None;
        self.after_save = Some(after.clone());
        if self.save_in_flight {
            return;
        }
        if !self.start_save() {
            self.after_save = None;
            self.dialog = None;
            self.run_after(after, tx);
        }
    }

    /// Close or quit without saving the pending changes. Only offered for window close and quit.
    pub fn unsaved_discard(&mut self, tx: &mut Tx) {
        let Some(Dialog::Unsaved { after, .. }) = &self.dialog else {
            return;
        };
        let after = after.clone();
        if !matches!(after, AfterUnsaved::CloseWindow | AfterUnsaved::Quit) {
            return;
        }
        self.dialog = None;
        self.after_save = None;
        self.dirty = false;
        self.save_due = None;
        self.save_error = None;
        self.sync_error = None;
        match after {
            AfterUnsaved::CloseWindow => tx.close_window(),
            AfterUnsaved::Quit => tx.quit(),
            _ => {}
        }
    }

    fn run_after(&mut self, after: AfterUnsaved, tx: &mut Tx) {
        match after {
            AfterUnsaved::SelectNote(id) => self.apply_select_note(id, tx),
            AfterUnsaved::SelectFolder(folder) => self.apply_select_folder(folder, tx),
            AfterUnsaved::NewNote => self.apply_new_note(tx),
            AfterUnsaved::NewSecretNote => self.begin_new_secret_note(tx),
            AfterUnsaved::CloseWindow => tx.close_window(),
            AfterUnsaved::Quit => tx.quit(),
        }
    }

    /// Window close / app quit: prompt when manual saving is on, otherwise flush pending edits.
    fn handle_close(&mut self, after: AfterUnsaved, tx: &mut Tx) -> bool {
        if !matches!(self.phase, Phase::Ready) {
            return true;
        }
        let unsaved = self.dirty || self.settings_dirty;
        if unsaved && (!self.auto_save || self.save_error.is_some()) {
            if self.save_in_flight || self.saving {
                self.after_save = Some(after);
                return false;
            }
            self.open_unsaved_dialog(after, tx);
            return false;
        }
        if self.save_in_flight || (self.auto_save && unsaved) {
            self.after_save = Some(after);
            if !self.save_in_flight && !self.start_persist(true) {
                self.after_save = None;
                return true;
            }
            return false;
        }
        true
    }

    pub fn submit_new_folder(&mut self) {
        let Some(Dialog::NewFolder {
            parent,
            name,
            error,
        }) = &mut self.dialog
        else {
            return;
        };
        let parent = parent.clone();
        let raw = name.text.clone();
        let cleaned = sanitize_folder_name(&raw);
        if cleaned.is_empty() {
            *error = Some("Give the folder a name.".into());
            return;
        }
        let path = join_folder(&parent, &cleaned);
        if self.folders.contains(&path) {
            *error = Some("A folder with that name already exists here.".into());
            return;
        }
        self.folders.insert(path.clone());
        self.pending_ops
            .push(Op::CreateFolder { path: path.clone() });
        self.dialog = None;
        self.selected_folder = Some(path);
        self.selected_note = self.visible_notes().first().map(|n| n.id);
        self.preview = self.selected_note.is_some();
        self.mark_state_dirty();
    }

    pub fn submit_rename_folder(&mut self) {
        let Some(Dialog::RenameFolder {
            folder,
            name,
            error,
        }) = &mut self.dialog
        else {
            return;
        };
        let old = folder.clone();
        let cleaned = sanitize_folder_name(&name.text);
        if cleaned.is_empty() {
            *error = Some("Give the folder a name.".into());
            return;
        }
        let parent = folder_of(&old).to_string();
        let new_path = join_folder(&parent, &cleaned);
        if new_path == old {
            self.dialog = None;
            return;
        }
        if self.folders.contains(&new_path) {
            *error = Some("A folder with that name already exists here.".into());
            return;
        }
        let old_prefix = format!("{old}/");
        self.folders = self
            .folders
            .iter()
            .map(|f| {
                if *f == old {
                    new_path.clone()
                } else if let Some(rest) = f.strip_prefix(&old_prefix) {
                    format!("{new_path}/{rest}")
                } else {
                    f.clone()
                }
            })
            .collect();
        for note in &mut self.notes {
            if note.folder == old {
                note.folder = new_path.clone();
                note.path = join_folder(&new_path, file_name_of(&note.path));
                mark_note_path_changed(note);
            } else if let Some(rest) = note.folder.strip_prefix(&old_prefix) {
                let rest = rest.to_string();
                note.folder = format!("{new_path}/{rest}");
                note.path = join_folder(&note.folder, file_name_of(&note.path));
                mark_note_path_changed(note);
            }
        }
        self.pending_ops.push(Op::RenameFolder {
            old: old.clone(),
            new: new_path.clone(),
        });
        if let Some(sel) = &self.selected_folder {
            if *sel == old {
                self.selected_folder = Some(new_path);
            } else if let Some(rest) = sel.strip_prefix(&old_prefix) {
                let rest = rest.to_string();
                self.selected_folder = Some(format!("{new_path}/{rest}"));
            }
        }
        self.dialog = None;
        self.mark_state_dirty();
    }

    pub fn delete_folder_now(&mut self, tx: &mut Tx) {
        let Some(Dialog::DeleteFolder { folder, .. }) = &self.dialog else {
            return;
        };
        let folder = folder.clone();
        let prefix = format!("{folder}/");
        let removed: Vec<u64> = self
            .notes
            .iter()
            .filter(|n| n.folder == folder || n.folder.starts_with(&prefix))
            .map(|n| n.id)
            .collect();
        self.notes
            .retain(|n| !(n.folder == folder || n.folder.starts_with(&prefix)));
        self.folders
            .retain(|f| *f != folder && !f.starts_with(&prefix));
        self.pending_ops.push(Op::DeleteFolder {
            path: folder.clone(),
        });
        if let Some(sel) = &self.selected_folder
            && (*sel == folder || sel.starts_with(&prefix))
        {
            self.selected_folder = None;
        }
        if self.selected_note.is_some_and(|id| removed.contains(&id)) {
            self.selected_note = None;
            self.selected_note = self.visible_notes().first().map(|n| n.id);
            self.preview = self.selected_note.is_some();
        }
        self.dialog = None;
        self.mark_state_dirty();
        let _ = tx;
    }

    pub fn move_note_to(&mut self, note_id: u64, folder: String) {
        let folder = if folder.is_empty() || self.folders.contains(&folder) {
            folder
        } else {
            return;
        };
        let mut moved = false;
        if let Some(note) = self.notes.iter_mut().find(|n| n.id == note_id)
            && note.folder != folder
        {
            note.folder = folder.clone();
            note.path = join_folder(&folder, file_name_of(&note.path));
            mark_note_path_changed(note);
            moved = true;
        }
        if moved {
            self.mark_state_dirty();
            let still_visible = self
                .notes
                .iter()
                .find(|n| n.id == note_id)
                .is_some_and(|n| self.note_in_selected_folder(n));
            if self.selected_note == Some(note_id) && !still_visible {
                self.selected_note = self.visible_notes().first().map(|n| n.id);
                self.preview = self.selected_note.is_some();
            }
        }
        self.dialog = None;
    }

    pub fn submit_link(&mut self) {
        let Some(Dialog::Link { url, error }) = &mut self.dialog else {
            return;
        };
        let raw = url.text.trim().to_string();
        if raw.is_empty() {
            *error = Some("Enter a web address.".into());
            return;
        }
        let normalized = if raw.starts_with("http://")
            || raw.starts_with("https://")
            || raw.starts_with("mailto:")
        {
            raw
        } else {
            format!("https://{raw}")
        };
        let Some(id) = self.selected_note else { return };
        self.dialog = None;
        if let Some(note) = self.notes.iter_mut().find(|n| n.id == id) {
            note.edit.set_link(Some(&normalized));
        }
        self.touch_note(id, true);
    }

    pub fn remove_link(&mut self) {
        let Some(id) = self.selected_note else { return };
        self.dialog = None;
        if let Some(note) = self.notes.iter_mut().find(|n| n.id == id) {
            note.edit.set_link(None);
        }
        self.touch_note(id, true);
    }

    pub fn toggle_preview(&mut self) {
        self.preview = !self.preview;
    }

    // -----------------------------------------------------------------------
    // Persistence + sync
    // -----------------------------------------------------------------------

    /// Turn the in-memory library into filesystem operations. Updates each dirty note's desired
    /// path (sanitized title + folder, de-duplicated) before snapshotting its Markdown content.
    fn collect_save_ops(&mut self) -> (Vec<Op>, Vec<SentNote>) {
        let mut ops: Vec<Op> = self.pending_ops.clone();
        for path in &self.pending_deletes {
            ops.push(Op::DeleteNote { path: path.clone() });
        }
        let desired: Vec<String> = self
            .notes
            .iter()
            .map(|n| {
                if n.secret {
                    // Secret filenames are opaque and never follow the title.
                    n.path.clone()
                } else {
                    desired_path_for(&self.notes, n)
                }
            })
            .collect();
        let mut sent = Vec::new();
        let secret_key = self.secret_key.as_ref();
        for (note, new_path) in self.notes.iter_mut().zip(desired) {
            if note.secret && note.locked {
                // Locked notes hold no plaintext and are never written.
                note.dirty = false;
                continue;
            }
            let path_changed = note.remote_path.as_deref() != Some(new_path.as_str());
            if note.dirty || path_changed {
                note.path = new_path.clone();
                let content = if note.secret {
                    let Some(key) = secret_key else {
                        note.locked = true;
                        note.dirty = false;
                        continue;
                    };
                    let title = note.title.text.clone();
                    let body = markdown::to_markdown(&note.edit);
                    let Ok(envelope) = secret::seal(key, &title, &body) else {
                        continue;
                    };
                    note.secret_raw = envelope.clone();
                    envelope
                } else {
                    markdown::to_markdown(&note.edit)
                };
                ops.push(Op::SaveNote {
                    old_path: note.remote_path.clone(),
                    new_path: new_path.clone(),
                    content,
                });
                sent.push(SentNote {
                    id: note.id,
                    path: new_path,
                    rev: note.rev,
                });
            }
        }
        (ops, sent)
    }

    fn start_save(&mut self) -> bool {
        self.start_persist(true)
    }

    /// Start a persistence job. With `include_notes` false only a pending settings change is
    /// written, which lets manual-save mode persist the Auto-save switch without saving the note.
    fn start_persist(&mut self, include_notes: bool) -> bool {
        if self.save_in_flight || !matches!(self.phase, Phase::Ready) {
            return false;
        }
        self.save_due = None;
        let mut ops: Vec<Op> = Vec::new();
        let mut sent = Vec::new();
        let ops_len = if include_notes {
            let (note_ops, note_sent) = self.collect_save_ops();
            ops = note_ops;
            sent = note_sent;
            self.pending_ops.len()
        } else {
            0
        };
        let del_len = if include_notes {
            self.pending_deletes.len()
        } else {
            0
        };
        let settings_sent = self.settings_dirty;
        if settings_sent {
            ops.push(Op::SaveSettings {
                content: storage::settings_json(&storage::Settings {
                    auto_save: self.auto_save,
                    theme: self.theme,
                }),
            });
        }
        if ops.is_empty() {
            if include_notes {
                self.dirty = false;
            }
            self.save_due = None;
            return false;
        }
        let author = self.account.clone().unwrap_or(Account {
            login: "open-notes".into(),
            name: "Open Notes".into(),
        });
        self.inflight_notes = sent;
        self.inflight_ops_len = ops_len;
        self.inflight_deletes_len = del_len;
        self.inflight_settings_rev = settings_sent.then_some(self.settings_rev);
        self.save_in_flight = true;
        self.saving = true;
        self.save_error = None;
        let job = PersistJob { author, ops };
        self.persist.request((), move |_| storage::persist(job));
        true
    }

    /// Flush pending changes immediately (Cmd+S, switching actions that need the repo clean).
    pub fn save_now(&mut self) -> bool {
        if !matches!(self.phase, Phase::Ready) {
            return false;
        }
        if self.save_error.is_some() {
            self.save_error = None;
        }
        if self.save_in_flight {
            return false;
        }
        self.dirty = true;
        self.start_save()
    }

    pub fn retry_pending(&mut self) {
        if self.save_in_flight || self.syncing {
            return;
        }
        if self.save_error.is_some()
            || self.dirty
            || self.settings_dirty
            || !self.pending_ops.is_empty()
            || !self.pending_deletes.is_empty()
        {
            self.save_error = None;
            self.sync_error = None;
            self.dirty = true;
            self.start_save();
        } else if self.sync_error.is_some() {
            self.begin_refresh_now();
        }
    }

    pub fn sync_now(&mut self) {
        if self.syncing {
            return;
        }
        self.sync_error = None;
        if self.save_in_flight || self.saving {
            self.sync_after_save = true;
            return;
        }
        if self.save_error.is_some() {
            self.save_error = None;
            self.dirty = true;
        }
        if self.dirty
            || self.settings_dirty
            || !self.pending_ops.is_empty()
            || !self.pending_deletes.is_empty()
        {
            self.sync_after_save = true;
            if !self.start_save() {
                self.sync_after_save = false;
                self.begin_refresh_now();
            }
            return;
        }
        self.begin_refresh_now();
    }

    fn begin_refresh_now(&mut self) {
        if self.syncing || !matches!(self.phase, Phase::Ready) {
            return;
        }
        self.syncing = true;
        self.sync_error = None;
        self.refresh.request((), |_| storage::refresh());
    }

    fn finish_save(&mut self, res: Result<(), StorageError>, tx: &mut Tx) {
        self.saving = false;
        self.save_in_flight = false;
        let sent = std::mem::take(&mut self.inflight_notes);
        let ops_len = std::mem::take(&mut self.inflight_ops_len);
        let del_len = std::mem::take(&mut self.inflight_deletes_len);
        let settings_rev = self.inflight_settings_rev.take();
        match res {
            Ok(()) => {
                self.save_error = None;
                self.last_saved_ms = storage::now_ms();
                if ops_len > 0 {
                    let n = ops_len.min(self.pending_ops.len());
                    self.pending_ops.drain(..n);
                }
                if del_len > 0 {
                    let n = del_len.min(self.pending_deletes.len());
                    self.pending_deletes.drain(..n);
                }
                if let Some(rev) = settings_rev
                    && self.settings_rev == rev
                {
                    self.settings_dirty = false;
                }
                for saved in sent {
                    if let Some(note) = self.notes.iter_mut().find(|n| n.id == saved.id) {
                        note.remote_path = Some(saved.path.clone());
                        if note.rev == saved.rev {
                            note.dirty = false;
                        }
                        note.snippet = snippet_of(&note.edit.text);
                        note.words = word_count(&note.edit.text);
                    } else {
                        // The note was deleted while this save was in flight; remove its file next.
                        if !self.pending_deletes.contains(&saved.path) {
                            self.pending_deletes.push(saved.path);
                        }
                    }
                }
                let notes_dirty = self
                    .notes
                    .iter()
                    .any(|n| n.dirty || n.remote_path.as_deref() != Some(n.path.as_str()));
                self.dirty =
                    notes_dirty || !self.pending_ops.is_empty() || !self.pending_deletes.is_empty();
                self.save_due = None;
                if !self.dirty
                    && !self.settings_dirty
                    && !self.save_in_flight
                    && self.sync_after_save
                {
                    self.sync_after_save = false;
                    self.begin_refresh_now();
                }
                if let Some(after) = self.after_save.take() {
                    let leaving = matches!(after, AfterUnsaved::CloseWindow | AfterUnsaved::Quit);
                    let more = self.dirty || self.settings_dirty;
                    if leaving && more {
                        if !self.auto_save || self.save_error.is_some() {
                            self.dialog = None;
                            self.open_unsaved_dialog(after, tx);
                        } else {
                            self.after_save = Some(after.clone());
                            if !self.start_persist(true) {
                                self.after_save = None;
                                if matches!(self.dialog, Some(Dialog::Unsaved { .. })) {
                                    self.dialog = None;
                                }
                                self.run_after(after, tx);
                            }
                        }
                    } else {
                        if matches!(self.dialog, Some(Dialog::Unsaved { .. })) {
                            self.dialog = None;
                        }
                        self.run_after(after, tx);
                    }
                }
            }
            Err(err) => {
                let message = err.message().to_string();
                self.save_error = Some(message.clone());
                self.dirty = true;
                self.save_due = None;
                self.sync_after_save = false;
                self.after_save = None;
                if let Some(Dialog::Unsaved { saving, error, .. }) = &mut self.dialog {
                    *saving = false;
                    *error = Some(message);
                }
            }
        }
    }

    fn finish_refresh(&mut self, res: Result<BootData, StorageError>) {
        self.syncing = false;
        match res {
            Ok(data) => {
                if self.dirty
                    || self.settings_dirty
                    || self.save_in_flight
                    || !self.pending_ops.is_empty()
                    || !self.pending_deletes.is_empty()
                {
                    self.sync_after_save = true;
                    return;
                }
                self.sync_error = None;
                self.install_boot(data, true);
                self.last_saved_ms = storage::now_ms();
            }
            Err(err) => {
                self.sync_error = Some(err.message().to_string());
                if self.sync_after_save {
                    self.sync_after_save = false;
                }
            }
        }
    }

    /// Status label for the repository pill and editor footer.
    pub fn sync_label(&self) -> &'static str {
        if self.syncing {
            "Syncing…"
        } else if self.saving {
            "Saving…"
        } else if self.save_error.is_some() || self.sync_error.is_some() {
            "Sync issue"
        } else if self.dirty || self.settings_dirty {
            "Unsaved changes"
        } else {
            "Synced"
        }
    }

    pub fn settings_dirty(&self) -> bool {
        self.settings_dirty
    }

    pub fn repo_slug(&self) -> String {
        let login = self
            .account
            .as_ref()
            .map(|a| a.login.as_str())
            .unwrap_or("you");
        format!("{login}/{}", storage::REPO_NAME)
    }

    /// True when no background work or unsaved edits are pending (used by headless `--settle`).
    pub fn is_settled(&self) -> bool {
        !matches!(self.phase, Phase::Loading)
            && (self.save_error.is_some()
                || self.sync_error.is_some()
                || (!self.saving
                    && !self.save_in_flight
                    && !self.syncing
                    && !self.settings_dirty
                    && (!self.auto_save || !self.dirty)))
    }

    /// Whether there are edits that a manual save would flush right now.
    pub fn has_unsaved_changes(&self) -> bool {
        self.dirty && !self.syncing
    }
}

/// Window close request hook: prompts when manual saving is on.
pub fn on_close_request(s: &mut State, tx: &mut Tx) -> CloseResponse {
    if matches!(s.dialog, Some(Dialog::Unsaved { .. })) {
        return CloseResponse::Defer;
    }
    if s.handle_close(AfterUnsaved::CloseWindow, tx) {
        CloseResponse::Close
    } else {
        CloseResponse::Defer
    }
}

/// App quit request hook: prompts when manual saving is on.
pub fn on_quit_request(s: &mut State, tx: &mut Tx) -> QuitResponse {
    if matches!(s.dialog, Some(Dialog::Unsaved { .. })) {
        return QuitResponse::Defer;
    }
    if s.handle_close(AfterUnsaved::Quit, tx) {
        QuitResponse::Quit
    } else {
        QuitResponse::Defer
    }
}

fn mark_note_path_changed(note: &mut Note) {
    if note.secret && note.locked {
        return;
    }
    note.dirty = true;
    note.rev = note.rev.wrapping_add(1);
}

fn note_matches(note: &Note, query: &str) -> bool {
    if note.secret && note.locked {
        return false;
    }
    if note.title.text.to_lowercase().contains(query) {
        return true;
    }
    note.edit.text.to_lowercase().contains(query)
}

// ---------------------------------------------------------------------------
// Poll: deliver background results and run the autosave debounce
// ---------------------------------------------------------------------------

pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if s.applied_theme != Some(s.theme) {
        tx.set_color_scheme(s.theme.color_scheme());
        s.applied_theme = Some(s.theme);
        changed = true;
    }
    if let Some(res) = s.boot.take() {
        changed = true;
        match res {
            Ok(data) => {
                if matches!(s.phase, Phase::Ready) {
                    // We already painted the local checkout. Replace it unless the user already
                    // has edits; in that case remember to refresh after their next save.
                    s.syncing = false;
                    s.sync_error = None;
                    if s.dirty
                        || s.settings_dirty
                        || s.save_in_flight
                        || !s.pending_ops.is_empty()
                        || !s.pending_deletes.is_empty()
                    {
                        s.account = Some(data.account);
                        s.branch = data.branch;
                        s.sync_after_save = true;
                        s.last_saved_ms = storage::now_ms();
                    } else {
                        s.install_boot(data, true);
                        s.last_saved_ms = storage::now_ms();
                    }
                } else {
                    s.install_boot(data, false);
                    s.phase = Phase::Ready;
                    s.last_saved_ms = storage::now_ms();
                }
            }
            Err(err) => {
                if matches!(s.phase, Phase::Ready) {
                    s.syncing = false;
                    s.sync_error = Some(err.message().to_string());
                } else {
                    s.phase = match err {
                        StorageError::Auth(m) => Phase::Auth(m),
                        other => Phase::Error(other.message().to_string()),
                    };
                }
            }
        }
    }
    if let Some(res) = s.persist.take() {
        changed = true;
        s.finish_save(res, tx);
    }
    if let Some(res) = s.refresh.take() {
        changed = true;
        s.finish_refresh(res);
    }
    if matches!(s.phase, Phase::Ready) {
        if s.settings_dirty && !s.save_in_flight && s.save_error.is_none() {
            let include_notes = s.auto_save && s.dirty;
            if s.start_persist(include_notes) {
                changed = true;
            }
        }
        if s.auto_save && s.dirty && !s.save_in_flight && s.save_error.is_none() {
            match s.save_due {
                None => {
                    let delay = if s.sync_after_save {
                        0.05
                    } else {
                        AUTOSAVE_DELAY_SECS
                    };
                    s.save_due = Some(now + delay);
                    tx.wake_after(Duration::from_secs_f64(delay));
                }
                Some(due) if now + 0.0005 >= due => {
                    s.save_due = None;
                    if s.start_save() {
                        changed = true;
                    } else {
                        s.dirty = false;
                    }
                }
                Some(_) => {}
            }
        } else {
            s.save_due = None;
        }
    }
    if changed {
        tx.instant();
    }
    changed
}

// ---------------------------------------------------------------------------
// Demo scenes for headless screenshots and docs
// ---------------------------------------------------------------------------

impl State {
    pub fn demo() -> Self {
        let mut s = State {
            phase: Phase::Ready,
            boot_started: true,
            ..State::default()
        };
        s.account = Some(Account {
            login: "octocat".into(),
            name: "The Octocat".into(),
        });
        s.branch = "main".into();
        let now = storage::now_ms();
        s.folders = ["Ideas", "Work", "Journal", "Archive"]
            .iter()
            .map(|f| f.to_string())
            .collect();
        let make = |id: &mut u64, folder: &str, title: &str, md: &str, ago_ms: i64| -> Note {
            let nid = *id;
            *id += 1;
            let path = join_folder(folder, &format!("{title}.md"));
            let edit = markdown::from_markdown(md);
            Note {
                id: nid,
                folder: folder.to_string(),
                path: path.clone(),
                remote_path: Some(path),
                title: TextEdit::new(title),
                snippet: snippet_of(&edit.text),
                words: word_count(&edit.text),
                edit,
                updated_ms: now - ago_ms,
                dirty: false,
                rev: 0,
                secret: false,
                locked: false,
                secret_raw: String::new(),
            }
        };
        let welcome = concat!(
            "Open Notes is a calm place to think. Every note you write here is saved as a plain **Markdown** file in a private GitHub repository, so your words stay portable and versioned.\n\n",
            "## A small ritual\n\n",
            "- Click **New note** to start writing; it becomes a Markdown file in your repository.\n",
            "- Use the toolbar to style headings, quotes, lists and code.\n",
            "- Group related notes into folders in the sidebar.\n",
            "- Every change is committed and pushed for you after a short pause.\n\n",
            "> Good notes are less about capturing everything and more about keeping what matters.\n\n",
            "## Under the hood\n\n",
            "Notes live in `octocat/open-notes` as `.md` files. Folders are directories, so you can read, edit, or clone them anywhere.\n\n",
            "```text\nopen-notes/\n  Welcome.md\n  Ideas/\n    Reading list.md\n  Work/\n    Launch checklist.md\n```\n",
        );
        let reading = concat!(
            "Books and essays worth returning to.\n\n",
            "## On the shelf\n\n",
            "- *The Creative Act* — Rick Rubin\n",
            "- *Thinking in Systems* — Donella Meadows\n",
            "- *Several Short Sentences About Writing* — Verlyn Klinkenborg\n\n",
            "## To find\n\n",
            "1. Something on slow productivity.\n",
            "2. A good essay about keeping a commonplace book.\n",
        );
        let launch = concat!(
            "## This week\n\n",
            "- Final pass on the welcome note\n",
            "- Organize loose notes into *Work*\n",
            "- Share the repository with the team\n\n",
            "**Owner:** The Octocat  \n",
            "**Status:** On track\n",
        );
        let journal = concat!(
            "A quiet morning with coffee and a blank page.\n\n",
            "The best part of writing notes by hand used to be the lack of ceremony. Open Notes tries to keep that feeling: open it, type, close it. The repository on GitHub is there when you want to look, but it never asks for attention.\n\n",
            "> Make the common case effortless.\n",
        );
        s.notes = vec![
            make(&mut s.next_id, "", "Welcome", welcome, 0),
            make(
                &mut s.next_id,
                "Ideas",
                "Reading list",
                reading,
                1000 * 60 * 42,
            ),
            make(
                &mut s.next_id,
                "Work",
                "Launch checklist",
                launch,
                1000 * 60 * 60 * 5,
            ),
            make(
                &mut s.next_id,
                "Journal",
                "Morning pages",
                journal,
                1000 * 60 * 60 * 26,
            ),
        ];
        s.selected_note = s.notes.first().map(|n| n.id);
        s.last_saved_ms = now;
        s
    }

    /// Adds a locked secret note for the headless `secret` and `unlock` scenes.
    pub fn add_locked_demo_secret(&mut self) -> u64 {
        let key = secret::create_key("demo passphrase").expect("demo key");
        let raw = key
            .seal(
                "API keys",
                "## Staging\n\n- TOKEN=not-a-real-token\n- DB_PASSWORD=not-a-real-password\n",
            )
            .expect("demo envelope");
        let id = self.next_id;
        self.next_id += 1;
        self.folders.insert("Secrets".into());
        let path = format!("Secrets/{id:016x}.secret");
        let now = storage::now_ms();
        self.notes.insert(
            0,
            Note {
                id,
                folder: "Secrets".into(),
                path: path.clone(),
                remote_path: Some(path),
                title: TextEdit::new(""),
                edit: markdown::from_markdown(""),
                snippet: String::new(),
                words: 0,
                updated_ms: now,
                dirty: false,
                rev: 0,
                secret: true,
                locked: true,
                secret_raw: raw,
            },
        );
        self.selected_note = Some(id);
        self.preview = false;
        id
    }

    pub fn scene_loading() -> Self {
        State {
            boot_started: true,
            ..State::default()
        }
    }

    pub fn scene_auth(message: impl Into<String>) -> Self {
        let mut s = Self::scene_loading();
        s.phase = Phase::Auth(message.into());
        s
    }

    pub fn scene_error(message: impl Into<String>) -> Self {
        let mut s = Self::scene_loading();
        s.phase = Phase::Error(message.into());
        s
    }

    pub fn demo_empty() -> Self {
        let mut s = State {
            phase: Phase::Ready,
            boot_started: true,
            ..State::default()
        };
        s.account = Some(Account {
            login: "octocat".into(),
            name: "The Octocat".into(),
        });
        s.branch = "main".into();
        s.last_saved_ms = storage::now_ms();
        s
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
