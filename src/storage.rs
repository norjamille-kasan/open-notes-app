//! GitHub-backed storage for Open Notes.
//!
//! The repository `open-notes` under the machine's signed-in GitHub account is the single source
//! of truth. Every note is a Markdown file in that repo and every folder is a directory. This
//! module talks to GitHub through the `gh` CLI (account, repo creation) and `git` (local checkout,
//! pull, commit, push). It is blocking and always runs off the UI thread through `rune::Latest`.

use std::collections::{BTreeSet, HashMap};
use std::env;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

pub const REPO_NAME: &str = "open-notes";

/// Serializes every repository/git operation across worker threads so a background sync and an
/// autosave never run `git` commands against the same checkout at once.
static REPO_LOCK: Mutex<()> = Mutex::new(());

fn lock_repo() -> MutexGuard<'static, ()> {
    REPO_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Hidden settings file kept in the root of the notes repository.
pub const SETTINGS_FILE: &str = ".open-notes.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub auto_save: bool,
    pub theme: crate::theme::Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_save: true,
            theme: crate::theme::Theme::System,
        }
    }
}

pub fn settings_json(settings: &Settings) -> String {
    format!(
        "{{\n  \"version\": 1,\n  \"auto_save\": {},\n  \"theme\": \"{}\"\n}}\n",
        settings.auto_save,
        settings.theme.as_str()
    )
}

pub fn parse_settings(src: &str) -> Settings {
    let mut settings = Settings::default();
    if let Some(pos) = src.find("\"auto_save\"") {
        let rest = &src[pos + "\"auto_save\"".len()..];
        if let Some(colon) = rest.find(':') {
            let value = rest[colon + 1..].trim_start();
            if value.starts_with("true") {
                settings.auto_save = true;
            } else if value.starts_with("false") {
                settings.auto_save = false;
            }
        }
    }
    if let Some(pos) = src.find("\"theme\"") {
        let rest = &src[pos + "\"theme\"".len()..];
        if let Some(colon) = rest.find(':') {
            let value = rest[colon + 1..].trim_start();
            if let Some(value) = value.strip_prefix('"')
                && let Some(name) = value.split('"').next()
                && let Some(theme) = crate::theme::Theme::parse(name)
            {
                settings.theme = theme;
            }
        }
    }
    settings
}

fn read_settings(dir: &Path) -> Settings {
    fs::read_to_string(dir.join(SETTINGS_FILE))
        .map(|src| parse_settings(&src))
        .unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub login: String,
    pub name: String,
}

impl Account {
    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            &self.login
        } else {
            &self.name
        }
    }
}

pub fn is_secret_path(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.len() >= 7 && name[name.len() - 7..].eq_ignore_ascii_case(".secret")
}

#[derive(Clone, Debug)]
pub struct FileData {
    pub path: String,
    pub content: String,
    pub modified_ms: i64,
}

#[derive(Clone, Debug)]
pub struct BootData {
    pub account: Account,
    pub files: Vec<FileData>,
    pub folders: Vec<String>,
    pub branch: String,
    pub repo_dir: PathBuf,
    pub settings: Settings,
}

#[derive(Clone, Debug)]
pub enum Op {
    CreateFolder {
        path: String,
    },
    RenameFolder {
        old: String,
        new: String,
    },
    DeleteFolder {
        path: String,
    },
    SaveNote {
        old_path: Option<String>,
        new_path: String,
        content: String,
    },
    DeleteNote {
        path: String,
    },
    SaveSettings {
        content: String,
    },
}

#[derive(Clone, Debug)]
pub struct PersistJob {
    pub author: Account,
    pub ops: Vec<Op>,
}

#[derive(Clone, Debug)]
pub enum StorageError {
    Auth(String),
    Other(String),
}

impl StorageError {
    pub fn message(&self) -> &str {
        match self {
            StorageError::Auth(m) | StorageError::Other(m) => m,
        }
    }
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl From<String> for StorageError {
    fn from(e: String) -> Self {
        StorageError::Other(e)
    }
}

impl From<io::Error> for StorageError {
    fn from(e: io::Error) -> Self {
        StorageError::Other(format!("Local repository error: {e}"))
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Entry points (run on `Latest` worker threads)
// ---------------------------------------------------------------------------

/// Detect the signed-in GitHub account, make sure `open-notes` exists, sync the local checkout,
/// and return every Markdown file and folder in it. Creates the repo and starter notes on first run.
pub fn boot() -> Result<BootData, StorageError> {
    let _guard = lock_repo();
    boot_locked()
}

fn boot_locked() -> Result<BootData, StorageError> {
    // The account lookup and repository lookup are independent network calls; overlap them so
    // startup waits for one round trip instead of two.
    let (account_res, repo_res) = std::thread::scope(|scope| {
        let account = scope.spawn(detect_account);
        let repo = scope.spawn(|| view_repo_named(None));
        (account.join(), repo.join())
    });
    let account =
        account_res.map_err(|_| StorageError::Other("GitHub account check failed".into()))??;
    let existing =
        repo_res.map_err(|_| StorageError::Other("GitHub repository check failed".into()))??;
    let repo = match existing {
        Some(repo) => repo,
        None => ensure_repo(&account)?,
    };
    let dir = repo_dir();
    ensure_checkout(&account, &repo, &dir)?;
    ensure_settings_file(&account, &dir)?;
    let (files, folders) = load_tree(&dir)?;
    let settings = read_settings(&dir);
    Ok(BootData {
        account,
        files,
        folders,
        branch: repo.branch,
        repo_dir: dir,
        settings,
    })
}

/// Pull remote changes and push any local commits, then re-read the working tree. Used by the
/// Sync button once local edits have been saved.
pub fn refresh() -> Result<BootData, StorageError> {
    let _guard = lock_repo();
    refresh_locked()
}

fn refresh_locked() -> Result<BootData, StorageError> {
    let account = detect_account()?;
    let dir = repo_dir();
    if !dir.join(".git").exists() {
        return boot_locked();
    }
    let branch = current_branch(&dir)?;
    reconcile_with_remote(&dir, &branch, &account)?;
    ensure_settings_file(&account, &dir)?;
    let (files, folders) = load_tree(&dir)?;
    let settings = read_settings(&dir);
    Ok(BootData {
        account,
        files,
        folders,
        branch,
        repo_dir: dir,
        settings,
    })
}

/// Apply note and folder operations to the checkout, commit them, and push.
pub fn persist(job: PersistJob) -> Result<(), StorageError> {
    let _guard = lock_repo();
    let dir = repo_dir();
    persist_in(&dir, &job)
}

fn persist_in(dir: &Path, job: &PersistJob) -> Result<(), StorageError> {
    if !dir.join(".git").exists() {
        return Err(StorageError::Other(
            "The local open-notes checkout is missing. Press Sync to restore it.".into(),
        ));
    }
    let branch = current_branch(dir)?;
    apply_ops(dir, &job.ops)?;
    let message = commit_message(&job.ops);
    commit_all(dir, &job.author, &message)?;
    reconcile_with_remote(dir, &branch, &job.author)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Account + repository
// ---------------------------------------------------------------------------

struct RepoInfo {
    branch: String,
    is_empty: bool,
}

fn detect_account() -> Result<Account, StorageError> {
    let out = gh(&["api", "user", "--jq", r#"[.login, (.name // "")] | @tsv"#]).map_err(|e| {
        if is_auth_problem(&e) || e.contains("not logged") || e.contains("no oauth token") || e.contains("not been found") {
            StorageError::Auth(
                "GitHub CLI is not signed in. Run `gh auth login` in a terminal, then press Try again.".into(),
            )
        } else {
            StorageError::Auth(format!("Couldn't reach your GitHub account: {}", short_error(&e)))
        }
    })?;
    let line = out.lines().next().unwrap_or("").trim();
    let mut parts = line.splitn(2, '\t');
    let login = parts.next().unwrap_or("").trim().to_string();
    let name = parts.next().unwrap_or("").trim().to_string();
    if login.is_empty() {
        return Err(StorageError::Auth(
            "GitHub CLI is not signed in. Run `gh auth login` in a terminal, then press Try again."
                .into(),
        ));
    }
    Ok(Account { login, name })
}

fn view_repo_named(spec: Option<&str>) -> Result<Option<RepoInfo>, StorageError> {
    let jq = r#"[.nameWithOwner, (.defaultBranchRef.name // ""), (.isEmpty | tostring)] | @tsv"#;
    let mut args: Vec<&str> = vec!["repo", "view"];
    if let Some(spec) = spec {
        args.push(spec);
    }
    args.extend([
        "--json",
        "nameWithOwner,defaultBranchRef,isEmpty",
        "--jq",
        jq,
    ]);
    let out = match gh(&args) {
        Ok(out) => out,
        Err(e) if is_missing_repo(&e) => return Ok(None),
        Err(e) if is_auth_problem(&e) => {
            return Err(StorageError::Auth(format!(
                "GitHub didn't recognize this sign-in: {}",
                short_error(&e)
            )));
        }
        Err(e) => {
            return Err(StorageError::Other(format!(
                "Couldn't check open-notes on GitHub: {}",
                short_error(&e)
            )));
        }
    };
    let line = out.lines().next().unwrap_or("").trim();
    let cols: Vec<&str> = line.split('\t').collect();
    let full = cols.first().copied().unwrap_or("").trim();
    let mut branch = cols.get(1).copied().unwrap_or("").trim().to_string();
    let is_empty = cols.get(2).is_some_and(|v| v.trim() == "true");
    if branch.is_empty() {
        branch = gh(&["api", &format!("repos/{full}"), "--jq", ".default_branch"])
            .map(|s| s.trim().to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "main".into());
    }
    Ok(Some(RepoInfo { branch, is_empty }))
}

fn ensure_repo(account: &Account) -> Result<RepoInfo, StorageError> {
    let spec = format!("{}/{}", account.login, REPO_NAME);
    if let Some(info) = view_repo_named(Some(&spec))? {
        return Ok(info);
    }
    gh(&[
        "repo",
        "create",
        REPO_NAME,
        "--private",
        "--description",
        "Markdown notes synced by Open Notes",
    ])
    .map_err(|e| {
        if is_auth_problem(&e) {
            StorageError::Auth(format!(
                "GitHub refused to create the repository: {}",
                short_error(&e)
            ))
        } else {
            StorageError::Other(format!(
                "Couldn't create the GitHub repository open-notes: {}",
                short_error(&e)
            ))
        }
    })?;
    view_repo_named(Some(&spec))?.ok_or_else(|| {
        StorageError::Other("open-notes was created but GitHub didn't return it yet".into())
    })
}

// ---------------------------------------------------------------------------
// Paths
// ---------------------------------------------------------------------------

pub fn repo_dir() -> PathBuf {
    if let Some(dir) = env::var_os("OPEN_NOTES_DIR") {
        return PathBuf::from(dir);
    }
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from(".open-notes-data"));
    base.join("open-notes").join("repo")
}

fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel = rel.trim_matches('/');
    if rel.is_empty() {
        return Err("Empty path".into());
    }
    let mut out = root.to_path_buf();
    for part in rel.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains('\\') {
            return Err(format!("Unsafe path: {rel}"));
        }
        out.push(part);
    }
    Ok(out)
}

fn to_rel(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

// ---------------------------------------------------------------------------
// Checkout lifecycle
// ---------------------------------------------------------------------------

fn ensure_checkout(account: &Account, repo: &RepoInfo, dir: &Path) -> Result<(), StorageError> {
    let url = format!("https://github.com/{}/{}", account.login, REPO_NAME);
    if !dir.join(".git").exists() {
        if let Some(parent) = dir.parent() {
            fs::create_dir_all(parent)?;
        }
        if repo.is_empty {
            fs::create_dir_all(dir)?;
            git(dir, &["init", "-b", &repo.branch])?;
            git(dir, &["remote", "add", "origin", &url])?;
            write_starter_notes(dir)?;
            commit_all(dir, account, "Open Notes: create notebook")?;
            push_with_recovery(dir, &repo.branch, account)?;
            return Ok(());
        }
        // Non-empty remote: clone. The directory must not already contain files.
        if dir.exists()
            && fs::read_dir(dir)
                .map(|mut it| it.next().is_some())
                .unwrap_or(false)
        {
            return Err(StorageError::Other(format!(
                "{} already exists but isn't a Git checkout. Move it aside or remove it, then press Try again.",
                dir.display()
            )));
        }
        if let Some(parent) = dir.parent() {
            fs::create_dir_all(parent)?;
        }
        let dir_str = dir.to_string_lossy().into_owned();
        if let Err(e) = run_git(None, &["clone", "--quiet", &url, &dir_str], account) {
            if is_auth_problem(&e) {
                return Err(StorageError::Auth(format!(
                    "Git couldn't authenticate to GitHub. Run `gh auth setup-git`, then press Try again. ({e})"
                )));
            }
            return Err(StorageError::Other(format!("Couldn't clone {url}: {e}")));
        }
        // Clones normally land on the remote's default branch already.
        let current = current_branch(dir).unwrap_or_default();
        if !current.is_empty() && current != repo.branch {
            let _ = git(dir, &["checkout", &repo.branch]);
        }
        return Ok(());
    }

    // Existing local checkout: make sure it points at the expected repository and branch, commit
    // any leftover working-tree edits from an earlier interrupted session, then pull + push.
    let origin = git(dir, &["remote", "get-url", "origin"]).unwrap_or_default();
    if origin.trim().is_empty() {
        git(dir, &["remote", "add", "origin", &url])?;
    } else if !origin.contains(&format!("{}/{}", account.login, REPO_NAME)) {
        git(dir, &["remote", "set-url", "origin", &url])?;
    }
    let current = current_branch(dir).unwrap_or_default();
    if current != repo.branch {
        let exists = git(
            dir,
            &[
                "show-ref",
                "--verify",
                &format!("refs/heads/{}", repo.branch),
            ],
        )
        .is_ok();
        if exists {
            git(dir, &["checkout", &repo.branch])?;
        } else {
            git(dir, &["checkout", "-b", &repo.branch])?;
        }
    }
    if !working_tree_clean(dir)? {
        let _ = commit_all(dir, account, "Open Notes: recover local changes")?;
    }
    reconcile_with_remote(dir, &repo.branch, account)?;
    Ok(())
}

fn current_branch(dir: &Path) -> Result<String, StorageError> {
    let out = git(dir, &["symbolic-ref", "--short", "HEAD"]).map_err(|e| {
        StorageError::Other(format!("Local repository has no checked-out branch: {e}"))
    })?;
    let b = out.trim().to_string();
    if b.is_empty() {
        return Err(StorageError::Other(
            "Local repository has no checked-out branch".into(),
        ));
    }
    Ok(b)
}

/// Bring local and remote into agreement: rebase local commits on top of the remote branch, then
/// push. A rebase conflict is aborted so the local checkout stays usable and reports a clear error.
fn reconcile_with_remote(dir: &Path, branch: &str, account: &Account) -> Result<(), StorageError> {
    if let Err(e) = run_git(Some(dir), &["fetch", "origin", "--prune"], account) {
        return Err(StorageError::Other(format!(
            "Couldn't reach GitHub: {}",
            first_line(&e)
        )));
    }
    let remote_ref = format!("refs/remotes/origin/{branch}");
    let has_remote = git(dir, &["rev-parse", "--verify", "--quiet", &remote_ref]).is_ok();
    if has_remote
        && let Err(e) = run_git(Some(dir), &["rebase", &format!("origin/{branch}")], account)
    {
        let _ = git(dir, &["rebase", "--abort"]);
        if is_auth_problem(&e) {
            return Err(StorageError::Auth(format!(
                "Git couldn't authenticate to GitHub: {}",
                first_line(&e)
            )));
        }
        return Err(StorageError::Other(
                "GitHub has changes that conflict with notes saved on this machine. Open the repository to resolve the conflict, then press Sync."
                    .into(),
            ));
    }
    push_with_recovery(dir, branch, account)
}

fn push_with_recovery(dir: &Path, branch: &str, account: &Account) -> Result<(), StorageError> {
    let refspec = format!("HEAD:{branch}");
    match run_git(Some(dir), &["push", "--quiet", "origin", &refspec], account) {
        Ok(_) => Ok(()),
        Err(first) => {
            if is_auth_problem(&first) {
                return Err(StorageError::Auth(format!(
                    "Git couldn't authenticate to GitHub. Run `gh auth setup-git`, then try again. ({})",
                    first_line(&first)
                )));
            }
            // The remote may have moved between fetch and push. Rebase once and retry.
            if run_git(Some(dir), &["fetch", "origin", "--prune"], account).is_err() {
                return Err(StorageError::Other(format!(
                    "Couldn't push to GitHub: {}",
                    first_line(&first)
                )));
            }
            let remote_ref = format!("refs/remotes/origin/{branch}");
            if git(dir, &["rev-parse", "--verify", "--quiet", &remote_ref]).is_ok()
                && let Err(e) =
                    run_git(Some(dir), &["rebase", &format!("origin/{branch}")], account)
            {
                let _ = git(dir, &["rebase", "--abort"]);
                if is_auth_problem(&e) {
                    return Err(StorageError::Auth(format!(
                        "Git couldn't authenticate to GitHub: {}",
                        first_line(&e)
                    )));
                }
                return Err(StorageError::Other(
                        "GitHub has changes that conflict with notes saved on this machine. Open the repository to resolve the conflict, then press Sync."
                            .into(),
                    ));
            }
            run_git(Some(dir), &["push", "--quiet", "origin", &refspec], account)
                .map(|_| ())
                .map_err(|e| {
                    StorageError::Other(format!("Couldn't push to GitHub: {}", first_line(&e)))
                })
        }
    }
}

fn write_starter_notes(dir: &Path) -> Result<(), StorageError> {
    let welcome = concat!(
        "Open Notes keeps every note as a plain Markdown file in this repository, so your writing stays yours: readable on GitHub, editable anywhere, and versioned with every save.\n\n",
        "**A few things to try**\n\n",
        "- Select text and use the toolbar to make it bold, italic, or a link.\n",
        "- Shape a note with headings, lists, quotes and code blocks.\n",
        "- Use folders in the sidebar to keep projects apart.\n",
        "- Press New note to start writing. Each save is committed and pushed for you.\n\n",
        "> Write something worth keeping.\n",
    );
    let reading = "A quiet place for links and books to come back to.\n\n- A book you want to read\n- An essay worth rereading\n- A walk worth taking\n";
    let project = concat!(
        "## What lives here\n\n",
        "- Notes are `.md` files in the GitHub repository `open-notes`.\n",
        "- Folders are directories in that repository.\n",
        "- Saves become commits, so history is your safety net.\n\n",
        "```text\nopen-notes/\n  Welcome.md\n  Ideas/\n    Reading list.md\n    Projects/\n      Open Notes.md\n```\n",
    );
    let files = [
        (dir.join("Welcome.md"), welcome),
        (dir.join("Ideas").join("Reading list.md"), reading),
        (
            dir.join("Ideas").join("Projects").join("Open Notes.md"),
            project,
        ),
    ];
    for (path, body) in files {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, body)?;
    }
    fs::write(dir.join(SETTINGS_FILE), settings_json(&Settings::default()))?;
    Ok(())
}

/// Make sure an existing checkout has the settings file. Older notebooks get it on their next
/// launch; fresh notebooks are seeded with it when created.
fn ensure_settings_file(account: &Account, dir: &Path) -> Result<(), StorageError> {
    let path = dir.join(SETTINGS_FILE);
    if path.is_file() {
        return Ok(());
    }
    fs::write(&path, settings_json(&Settings::default()))?;
    let branch = current_branch(dir)?;
    commit_all(dir, account, "Add Open Notes settings")?;
    reconcile_with_remote(dir, &branch, account)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Instant local snapshot (used before the background GitHub sync finishes)
// ---------------------------------------------------------------------------

/// Read the local checkout without any network or child processes. The app paints these notes
/// immediately on warm launches while [`boot`] syncs with GitHub in the background.
pub fn local_snapshot() -> Option<BootData> {
    local_snapshot_in(&repo_dir())
}

fn local_snapshot_in(dir: &Path) -> Option<BootData> {
    if !dir.join(".git").is_dir() || !dir.join(SETTINGS_FILE).is_file() {
        return None;
    }
    let account = local_account(dir);
    let branch = local_branch(dir).unwrap_or_else(|| "main".into());
    let (mut files, folders) = scan_tree(dir).ok()?;
    files.sort_by_key(|a| a.path.to_lowercase());
    let settings = read_settings(dir);
    Some(BootData {
        account,
        files,
        folders,
        branch,
        repo_dir: dir.to_path_buf(),
        settings,
    })
}

fn local_account(dir: &Path) -> Account {
    let login = fs::read_to_string(dir.join(".git/config"))
        .ok()
        .and_then(|cfg| login_from_git_config(&cfg))
        .unwrap_or_else(|| "GitHub".into());
    Account {
        login,
        name: String::new(),
    }
}

fn login_from_git_config(cfg: &str) -> Option<String> {
    for line in cfg.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "url" {
            continue;
        }
        let value = value.trim();
        let Some(pos) = value.find("github.com") else {
            continue;
        };
        let rest = value[pos + "github.com".len()..].trim_start_matches(['/', ':']);
        let owner = rest.split('/').next().unwrap_or("").trim();
        if !owner.is_empty() && owner != "open-notes" {
            return Some(owner.to_string());
        }
    }
    None
}

fn local_branch(dir: &Path) -> Option<String> {
    let head = fs::read_to_string(dir.join(".git/HEAD")).ok()?;
    let branch = head.trim().strip_prefix("ref: refs/heads/")?.trim();
    (!branch.is_empty()).then(|| branch.to_string())
}

// ---------------------------------------------------------------------------
// Loading the tree
// ---------------------------------------------------------------------------

fn scan_tree(dir: &Path) -> Result<(Vec<FileData>, Vec<String>), StorageError> {
    let mut files = Vec::new();
    let mut folders = BTreeSet::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let entries = match fs::read_dir(&cur) {
            Ok(it) => it,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                let rel = to_rel(dir, &path);
                if rel == ".git" || rel.starts_with(".git/") {
                    continue;
                }
                folders.insert(rel);
                stack.push(path);
            } else if ft.is_file()
                && (name.to_ascii_lowercase().ends_with(".md")
                    || name.to_ascii_lowercase().ends_with(".secret"))
            {
                let content = fs::read(&path)
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default();
                let modified_ms = entry
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0);
                files.push(FileData {
                    path: to_rel(dir, &path),
                    content,
                    modified_ms,
                });
            }
        }
    }
    Ok((files, folders.into_iter().collect()))
}

fn load_tree(dir: &Path) -> Result<(Vec<FileData>, Vec<String>), StorageError> {
    let (mut files, folders) = scan_tree(dir)?;
    let history = git_history_ms(dir);
    for file in &mut files {
        if let Some(ts) = history.get(&file.path) {
            file.modified_ms = *ts;
        }
    }
    files.sort_by_key(|a| a.path.to_lowercase());
    Ok((files, folders))
}

/// Map each path to the timestamp (ms) of its most recent commit in the last 200 commits.
fn git_history_ms(dir: &Path) -> HashMap<String, i64> {
    let mut map = HashMap::new();
    let Ok(out) = run_git(
        None,
        &[
            "-C",
            &dir.to_string_lossy(),
            "-c",
            "core.quotepath=false",
            "log",
            "-n",
            "200",
            "--format=__T%ct",
            "--name-only",
            "--diff-filter=AMR",
        ],
        &Account {
            login: "open-notes".into(),
            name: String::new(),
        },
    ) else {
        return map;
    };
    let mut ts = 0i64;
    for line in out.lines() {
        if let Some(rest) = line.strip_prefix("__T") {
            ts = rest.trim().parse::<i64>().unwrap_or(0) * 1000;
        } else {
            let path = line.trim();
            if !path.is_empty() && !path.starts_with(' ') && ts > 0 {
                map.entry(path.to_string()).or_insert(ts);
            }
        }
    }
    map
}

// ---------------------------------------------------------------------------
// Applying operations
// ---------------------------------------------------------------------------

fn apply_ops(dir: &Path, ops: &[Op]) -> Result<(), StorageError> {
    for op in ops {
        match op {
            Op::CreateFolder { path } => {
                let p = safe_join(dir, path).map_err(StorageError::Other)?;
                fs::create_dir_all(&p)?;
                let keep = p.join(".gitkeep");
                if !keep.exists() {
                    fs::write(keep, "")?;
                }
            }
            Op::RenameFolder { old, new } => {
                let old_p = safe_join(dir, old).map_err(StorageError::Other)?;
                let new_p = safe_join(dir, new).map_err(StorageError::Other)?;
                if old_p.exists() {
                    if let Some(parent) = new_p.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    if new_p.exists() {
                        move_dir_contents(&old_p, &new_p)?;
                        let _ = fs::remove_dir_all(&old_p);
                    } else {
                        fs::rename(&old_p, &new_p)?;
                    }
                } else {
                    fs::create_dir_all(&new_p)?;
                    let keep = new_p.join(".gitkeep");
                    if !keep.exists() {
                        fs::write(keep, "")?;
                    }
                }
            }
            Op::DeleteFolder { path } => {
                let p = safe_join(dir, path).map_err(StorageError::Other)?;
                if p.exists() {
                    fs::remove_dir_all(&p)?;
                }
            }
            Op::SaveNote {
                old_path,
                new_path,
                content,
            } => {
                let new_p = safe_join(dir, new_path).map_err(StorageError::Other)?;
                if let Some(parent) = new_p.parent() {
                    fs::create_dir_all(parent)?;
                }
                let body = if content.is_empty() || content.ends_with('\n') {
                    content.clone()
                } else {
                    format!("{content}\n")
                };
                fs::write(&new_p, body)?;
                if let Some(old) = old_path
                    && old != new_path
                    && let Ok(old_p) = safe_join(dir, old)
                    && old_p.is_file()
                {
                    let _ = fs::remove_file(&old_p);
                    prune_empty_dirs(old_p.parent(), dir);
                }
            }
            Op::DeleteNote { path } => {
                let p = safe_join(dir, path).map_err(StorageError::Other)?;
                if p.is_file() {
                    fs::remove_file(&p)?;
                    prune_empty_dirs(p.parent(), dir);
                }
            }
            Op::SaveSettings { content } => {
                let p = safe_join(dir, SETTINGS_FILE).map_err(StorageError::Other)?;
                fs::write(&p, content)?;
            }
        }
    }
    Ok(())
}

fn move_dir_contents(from: &Path, to: &Path) -> Result<(), StorageError> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)?.flatten() {
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            if dst.exists() {
                move_dir_contents(&src, &dst)?;
                let _ = fs::remove_dir_all(&src);
            } else {
                fs::rename(&src, &dst)?;
            }
        } else if dst.exists() {
            // The destination copy wins only if it has content; otherwise take the source file.
            let dst_empty = fs::metadata(&dst).map(|m| m.len() == 0).unwrap_or(false);
            if dst_empty {
                let _ = fs::remove_file(&dst);
                fs::rename(&src, &dst)?;
            } else {
                let _ = fs::remove_file(&src);
            }
        } else {
            fs::rename(&src, &dst)?;
        }
    }
    Ok(())
}

fn prune_empty_dirs(start: Option<&Path>, root: &Path) {
    let mut cur = start.map(|p| p.to_path_buf());
    while let Some(dir) = cur {
        if dir == root || !dir.starts_with(root) {
            break;
        }
        let empty = fs::read_dir(&dir)
            .map(|mut it| it.next().is_none())
            .unwrap_or(false);
        if !empty {
            break;
        }
        if fs::remove_dir(&dir).is_err() {
            break;
        }
        cur = dir.parent().map(|p| p.to_path_buf());
    }
}

pub(crate) fn commit_message(ops: &[Op]) -> String {
    let meaningful: Vec<&Op> = ops
        .iter()
        .filter(|op| match op {
            Op::CreateFolder { .. } | Op::RenameFolder { .. } | Op::DeleteFolder { .. } => true,
            Op::SaveNote {
                old_path, new_path, ..
            } => old_path.as_deref() != Some(new_path.as_str()),
            Op::DeleteNote { .. } => true,
            Op::SaveSettings { .. } => false,
        })
        .collect();
    let total = ops.len();
    if total == 1 {
        return match &ops[0] {
            Op::SaveNote {
                old_path: None,
                new_path,
                ..
            } => format!("Add {}", note_title(new_path)),
            Op::SaveNote {
                old_path: Some(old),
                new_path,
                ..
            } if old != new_path => {
                if folder_of(old) != folder_of(new_path) {
                    format!(
                        "Move {} to {}",
                        note_title(old),
                        folder_label(folder_of(new_path))
                    )
                } else if is_secret_path(old) || is_secret_path(new_path) {
                    "Update secret note".into()
                } else {
                    format!("Rename {} to {}", note_title(old), note_title(new_path))
                }
            }
            Op::SaveNote { new_path, .. } => format!("Update {}", note_title(new_path)),
            Op::DeleteNote { path } => format!("Delete {}", note_title(path)),
            Op::CreateFolder { path } => format!("Create folder {}", path),
            Op::RenameFolder { old, new } => format!("Rename folder {} to {}", old, new),
            Op::DeleteFolder { path } => format!("Delete folder {}", path),
            Op::SaveSettings { .. } => "Update settings".to_string(),
        };
    }
    if ops
        .iter()
        .all(|op| matches!(op, Op::SaveNote { .. } | Op::SaveSettings { .. }))
    {
        let notes = ops
            .iter()
            .filter(|op| matches!(op, Op::SaveNote { .. }))
            .count();
        let settings = ops.iter().any(|op| matches!(op, Op::SaveSettings { .. }));
        if notes == 0 {
            "Update settings".to_string()
        } else if settings {
            format!(
                "Update {} note{} and settings",
                notes,
                if notes == 1 { "" } else { "s" }
            )
        } else {
            format!("Update {} notes", notes)
        }
    } else if meaningful
        .iter()
        .all(|op| matches!(op, Op::DeleteNote { .. }))
    {
        format!("Delete {} notes", ops.len())
    } else {
        "Organize notes".to_string()
    }
}

fn note_title(path: &str) -> String {
    if is_secret_path(path) {
        return "secret note".into();
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md")
        .or_else(|| name.strip_suffix(".MD"))
        .unwrap_or(name)
        .to_string()
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/')
        .map(|(folder, _)| folder)
        .unwrap_or("")
}

fn folder_label(folder: &str) -> String {
    if folder.is_empty() {
        "Notes".into()
    } else {
        folder.to_string()
    }
}

// ---------------------------------------------------------------------------
// Process helpers
// ---------------------------------------------------------------------------

fn find_bin(name: &str) -> Option<PathBuf> {
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let cand = dir.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    let mut dirs: Vec<PathBuf> = vec![
        PathBuf::from("/usr/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/home/linuxbrew/.linuxbrew/bin"),
    ];
    if let Some(home) = env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local").join("bin"));
    }
    for dir in dirs {
        let cand = dir.join(name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn gh(args: &[&str]) -> Result<String, String> {
    let Some(bin) = find_bin("gh") else {
        return Err("GitHub CLI (gh) isn't installed. Install it from https://cli.github.com, run `gh auth login`, then try again.".into());
    };
    let out = Command::new(&bin)
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Couldn't run gh: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let msg = if !stderr.trim().is_empty() {
            stderr
        } else {
            stdout
        };
        Err(msg.trim().to_string())
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    run_git(
        Some(dir),
        args,
        &Account {
            login: "open-notes".into(),
            name: String::new(),
        },
    )
}

fn run_git(dir: Option<&Path>, args: &[&str], _account: &Account) -> Result<String, String> {
    let Some(bin) = find_bin("git") else {
        return Err("git isn't installed".into());
    };
    let mut cmd = Command::new(&bin);
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
    cmd.args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_SEQUENCE_EDITOR", "true")
        .env("GIT_MERGE_AUTOEDIT", "no")
        .stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("Couldn't run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let msg = if !stderr.trim().is_empty() {
            stderr
        } else {
            stdout
        };
        Err(msg.trim().to_string())
    }
}

fn commit_all(dir: &Path, account: &Account, message: &str) -> Result<bool, StorageError> {
    if working_tree_clean(dir)? {
        return Ok(false);
    }
    git(dir, &["add", "-A"])?;
    let author_name = account.display_name().to_string();
    let author_email = format!("{}@users.noreply.github.com", account.login);
    let name_arg = format!("user.name={author_name}");
    let email_arg = format!("user.email={author_email}");
    git(
        dir,
        &[
            "-c",
            "commit.gpgsign=false",
            "-c",
            &name_arg,
            "-c",
            &email_arg,
            "commit",
            "--quiet",
            "-m",
            message,
        ],
    )?;
    Ok(true)
}

fn working_tree_clean(dir: &Path) -> Result<bool, StorageError> {
    let out = git(dir, &["status", "--porcelain"])?;
    Ok(out.trim().is_empty())
}

fn is_missing_repo(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("could not resolve to a repository")
        || lower.contains("repository not found")
        || lower.contains("http 404")
        || lower.contains("not found")
}

fn is_auth_problem(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("authentication")
        || lower.contains("not logged")
        || lower.contains("gh auth login")
        || lower.contains("bad credentials")
        || lower.contains("http 401")
        || lower.contains("http 403")
        || lower.contains("permission denied")
        || lower.contains("could not read username")
        || lower.contains("terminal prompts disabled")
        || lower.contains("no oauth token")
}

fn first_line(s: &str) -> String {
    s.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or(s)
        .trim()
        .to_string()
}

/// A short, single-paragraph form of a CLI error, safe for banners and cards.
fn short_error(s: &str) -> String {
    let joined = s
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(3)
        .collect::<Vec<_>>()
        .join(" ");
    if joined.chars().count() > 280 {
        let cut: String = joined.chars().take(277).collect();
        format!("{}…", cut.trim_end())
    } else {
        joined
    }
}

#[cfg(test)]
#[path = "storage_tests.rs"]
mod tests;
