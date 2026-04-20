//! Repository scanning and Git data loading for local repositories.

mod parsing;

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{anyhow, Context, Result};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use self::parsing::{
    parse_commit_file_changes, parse_commits, parse_reference_tips, parse_remotes,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveOption {
    pub label: String,
    pub root: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitRepositorySummary {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitRemote {
    pub name: String,
    pub fetch_url: Option<String>,
    pub push_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitCommit {
    pub id: String,
    pub short_id: String,
    pub author: String,
    pub date: String,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitRepositoryDetails {
    pub summary: GitRepositorySummary,
    pub branch: String,
    pub branches: Vec<String>,
    pub remotes: Vec<GitRemote>,
    pub remote_branches: Vec<GitReferenceTip>,
    pub local_commits: Vec<GitCommit>,
    pub remote_commits: Vec<GitCommit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitReferenceTip {
    pub name: String,
    pub commit: GitCommit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitCommitFileChange {
    pub path: String,
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
}

const COMMIT_HISTORY_LIMIT: usize = 60;

pub fn available_drives() -> Vec<DriveOption> {
    let mut drives = Vec::new();

    for letter in b'A'..=b'Z' {
        let label = format!("{}:", letter as char);
        let root = PathBuf::from(format!("{label}\\"));
        if root.exists() {
            drives.push(DriveOption { label, root });
        }
    }

    drives
}

pub fn scan_git_repositories(root: &Path) -> Result<Vec<GitRepositorySummary>> {
    if !root.exists() {
        return Err(anyhow!("scan root does not exist: {}", root.display()));
    }

    let mut repositories = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];

    while let Some((current, depth)) = stack.pop() {
        if current.join(".git").exists() {
            repositories.push(GitRepositorySummary::from_path(&current));
            continue;
        }

        let entries = match fs::read_dir(&current) {
            Ok(entries) => entries,
            Err(_) => continue,
        };

        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => continue,
            };

            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(_) => continue,
            };

            if file_type.is_symlink() {
                continue;
            }

            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();

            if file_type.is_dir() {
                if should_skip_scan_directory(name.as_ref(), depth) {
                    continue;
                }
                stack.push((path, depth + 1));
            }
        }
    }

    repositories.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.path.cmp(&right.path))
    });
    repositories.dedup_by(|left, right| left.path == right.path);

    Ok(repositories)
}

pub fn load_repository_details(path: &Path) -> Result<GitRepositoryDetails> {
    let branch = read_branch(path)?;
    let remote_branches = read_remote_branch_tips(path)?;
    let remote_commits = if remote_branches.is_empty() {
        Vec::new()
    } else {
        read_remote_commits(path)?
    };

    Ok(GitRepositoryDetails {
        summary: GitRepositorySummary::from_path(path),
        branch: branch.clone(),
        branches: read_local_branches(path)?,
        remotes: read_remotes(path)?,
        remote_branches,
        local_commits: read_local_commits_for_reference(path, &branch)?,
        remote_commits,
    })
}

pub fn clear_all_remotes(path: &Path) -> Result<usize> {
    let remote_names = list_remote_names(path)?;
    for remote_name in &remote_names {
        run_git(path, &["remote", "remove", remote_name])?;
    }
    Ok(remote_names.len())
}

pub fn load_commit_file_changes(path: &Path, commit_id: &str) -> Result<Vec<GitCommitFileChange>> {
    let output = run_git(path, &["show", "--numstat", "--format=", commit_id])?;
    Ok(parse_commit_file_changes(&output))
}

pub fn load_commit_file_patch(path: &Path, commit_id: &str, file_path: &str) -> Result<String> {
    run_git(
        path,
        &[
            "show",
            "--format=",
            "--unified=3",
            commit_id,
            "--",
            file_path,
        ],
    )
}

pub fn load_local_commits_for_reference(path: &Path, reference: &str) -> Result<Vec<GitCommit>> {
    read_local_commits_for_reference(path, reference)
}

impl GitRepositorySummary {
    fn from_path(path: &Path) -> Self {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| path.to_string_lossy().to_string());

        Self {
            name,
            path: path.to_path_buf(),
        }
    }
}

fn read_branch(path: &Path) -> Result<String> {
    let branch = run_git(path, &["branch", "--show-current"])?;
    let branch = branch.trim();

    if branch.is_empty() {
        return Ok("detached HEAD".to_string());
    }

    Ok(branch.to_string())
}

fn read_remotes(path: &Path) -> Result<Vec<GitRemote>> {
    let output = run_git(path, &["remote", "-v"])?;
    Ok(parse_remotes(&output))
}

fn read_local_branches(path: &Path) -> Result<Vec<String>> {
    let output = run_git(
        path,
        &[
            "for-each-ref",
            "refs/heads",
            "--format=%(refname:short)",
            "--sort=refname",
        ],
    )?;

    Ok(output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect())
}

fn read_local_commits_for_reference(path: &Path, reference: &str) -> Result<Vec<GitCommit>> {
    if reference.trim().is_empty() || !has_reference(path, reference)? {
        return Ok(Vec::new());
    }

    let output = run_git(
        path,
        &[
            "log",
            reference,
            &format!("--max-count={COMMIT_HISTORY_LIMIT}"),
            "--date=short",
            "--pretty=format:%H%x1f%h%x1f%an%x1f%ad%x1f%s",
        ],
    )?;
    Ok(parse_commits(&output))
}

fn read_remote_commits(path: &Path) -> Result<Vec<GitCommit>> {
    let output = run_git(
        path,
        &[
            "log",
            "--remotes",
            &format!("--max-count={COMMIT_HISTORY_LIMIT}"),
            "--date=short",
            "--pretty=format:%H%x1f%h%x1f%an%x1f%ad%x1f%s",
        ],
    )?;
    Ok(parse_commits(&output))
}

fn read_remote_branch_tips(path: &Path) -> Result<Vec<GitReferenceTip>> {
    let output = run_git(
        path,
        &[
            "for-each-ref",
            "refs/remotes",
            "--format=%(refname:short)%x1f%(objectname)%x1f%(objectname:short)%x1f%(authorname)%x1f%(authordate:short)%x1f%(subject)",
        ],
    )?;
    Ok(parse_reference_tips(&output))
}

fn list_remote_names(path: &Path) -> Result<Vec<String>> {
    let output = run_git(path, &["remote"])?;
    Ok(output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect())
}

fn has_reference(path: &Path, reference: &str) -> Result<bool> {
    let output = git_command(path)
        .args(["rev-parse", "--verify", reference])
        .output()
        .with_context(|| {
            format!(
                "failed to execute git while checking reference {reference} in {}",
                path.display()
            )
        })?;

    Ok(output.status.success())
}

fn run_git(path: &Path, args: &[&str]) -> Result<String> {
    let output = git_command(path)
        .args(args)
        .output()
        .with_context(|| format!("failed to execute git in {}", path.display()))?;

    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"));
    }

    Err(anyhow!(
        "git command failed in {}: {}",
        path.display(),
        stderr_or_stdout(&output.stderr, &output.stdout)
    ))
}

fn git_command(path: &Path) -> Command {
    let mut command = Command::new("git");
    command.current_dir(path);
    #[cfg(windows)]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn should_skip_scan_directory(name: &str, depth: usize) -> bool {
    const ALWAYS_SKIP: &[&str] = &[
        ".git",
        "node_modules",
        "target",
        "dist",
        "build",
        "out",
        "AppData",
        ".gradle",
        ".idea",
        ".vscode",
        ".cargo",
        ".rustup",
        ".nuget",
        ".pnpm-store",
        "__pycache__",
        ".venv",
        "venv",
    ];
    const ROOT_SKIP: &[&str] = &[
        "$Recycle.Bin",
        "System Volume Information",
        "Windows",
        "Program Files",
        "Program Files (x86)",
        "ProgramData",
        "PerfLogs",
        "Recovery",
    ];

    if ALWAYS_SKIP
        .iter()
        .any(|candidate| name.eq_ignore_ascii_case(candidate))
    {
        return true;
    }

    depth == 0
        && ROOT_SKIP
            .iter()
            .any(|candidate| name.eq_ignore_ascii_case(candidate))
}

fn stderr_or_stdout(stderr: &[u8], stdout: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr).trim().to_string();
    if !stderr.is_empty() {
        return stderr;
    }

    String::from_utf8_lossy(stdout).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::scan_git_repositories;
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp_dir(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("git-tool-{name}-{nonce}"))
    }

    #[test]
    fn scan_git_repositories_finds_repository_roots() {
        let root = temp_dir("scan");
        let repo_a = root.join("alpha");
        let repo_b = root.join("nested").join("beta");
        fs::create_dir_all(repo_a.join(".git")).expect("alpha repo should be created");
        fs::create_dir_all(repo_b.join(".git")).expect("beta repo should be created");

        let repositories = scan_git_repositories(&root).expect("scan should succeed");

        assert_eq!(repositories.len(), 2);
        assert!(repositories
            .iter()
            .any(|repository| repository.name == "alpha"));
        assert!(repositories
            .iter()
            .any(|repository| repository.name == "beta"));

        let _ = fs::remove_dir_all(&root);
    }
}
