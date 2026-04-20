//! Text parsers for Git command output used by the repository module.

use std::collections::BTreeMap;

use super::{GitCommit, GitCommitFileChange, GitReferenceTip, GitRemote};

pub(super) fn parse_remotes(output: &str) -> Vec<GitRemote> {
    let mut remotes = BTreeMap::<String, GitRemote>::new();

    for line in output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        let Some(url) = parts.next() else {
            continue;
        };
        let Some(kind) = parts.next() else {
            continue;
        };

        let entry = remotes
            .entry(name.to_string())
            .or_insert_with(|| GitRemote {
                name: name.to_string(),
                fetch_url: None,
                push_url: None,
            });

        match kind {
            "(fetch)" => entry.fetch_url = Some(url.to_string()),
            "(push)" => entry.push_url = Some(url.to_string()),
            _ => {}
        }
    }

    remotes.into_values().collect()
}

pub(super) fn parse_commits(output: &str) -> Vec<GitCommit> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\x1f');
            let id = fields.next()?;
            let short_id = fields.next()?;
            let author = fields.next()?;
            let date = fields.next()?;
            let summary = fields.next()?;

            Some(GitCommit {
                id: id.to_string(),
                short_id: short_id.to_string(),
                author: author.to_string(),
                date: date.to_string(),
                summary: summary.to_string(),
            })
        })
        .collect()
}

pub(super) fn parse_reference_tips(output: &str) -> Vec<GitReferenceTip> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\x1f');
            let name = fields.next()?;
            let id = fields.next()?;
            let short_id = fields.next()?;
            let author = fields.next()?;
            let date = fields.next()?;
            let summary = fields.next()?;

            if name.ends_with("/HEAD") {
                return None;
            }

            Some(GitReferenceTip {
                name: name.to_string(),
                commit: GitCommit {
                    id: id.to_string(),
                    short_id: short_id.to_string(),
                    author: author.to_string(),
                    date: date.to_string(),
                    summary: summary.to_string(),
                },
            })
        })
        .collect()
}

pub(super) fn parse_commit_file_changes(output: &str) -> Vec<GitCommitFileChange> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let additions = fields.next()?;
            let deletions = fields.next()?;
            let path = fields.next()?;

            Some(GitCommitFileChange {
                path: path.to_string(),
                additions: parse_optional_numstat(additions),
                deletions: parse_optional_numstat(deletions),
            })
        })
        .collect()
}

fn parse_optional_numstat(value: &str) -> Option<u32> {
    value.parse::<u32>().ok()
}

#[cfg(test)]
mod tests {
    use super::{parse_commit_file_changes, parse_commits, parse_reference_tips, parse_remotes};

    #[test]
    fn parse_remotes_groups_fetch_and_push_urls() {
        let remotes = parse_remotes(
            "origin\thttps://example.com/repo.git (fetch)\norigin\thttps://example.com/repo.git (push)\nbackup\tgit@example.com:repo.git (fetch)\n",
        );

        assert_eq!(remotes.len(), 2);
        assert_eq!(remotes[0].name, "backup");
        assert_eq!(
            remotes[0].fetch_url.as_deref(),
            Some("git@example.com:repo.git")
        );
        assert_eq!(remotes[0].push_url, None);
        assert_eq!(remotes[1].name, "origin");
        assert_eq!(
            remotes[1].fetch_url.as_deref(),
            Some("https://example.com/repo.git")
        );
        assert_eq!(
            remotes[1].push_url.as_deref(),
            Some("https://example.com/repo.git")
        );
    }

    #[test]
    fn parse_commits_extracts_commit_fields() {
        let commits = parse_commits(
            "abcd1234\x1fabcd123\x1fLinus\x1f2026-04-20\x1fInitial commit\nffff9999\x1fffff999\x1fAlice\x1f2026-04-19\x1fFix bug\n",
        );

        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].short_id, "abcd123");
        assert_eq!(commits[0].author, "Linus");
        assert_eq!(commits[1].summary, "Fix bug");
    }

    #[test]
    fn parse_reference_tips_skips_symbolic_head() {
        let tips = parse_reference_tips(
            "origin/HEAD\x1faaaa\x1faaaa\x1fbot\x1f2026-04-20\x1fHEAD\norigin/main\x1fbbbb\x1fbbbb\x1fLinus\x1f2026-04-20\x1fCommit one\n",
        );

        assert_eq!(tips.len(), 1);
        assert_eq!(tips[0].name, "origin/main");
        assert_eq!(tips[0].commit.short_id, "bbbb");
    }

    #[test]
    fn parse_commit_file_changes_handles_text_and_binary_files() {
        let changes = parse_commit_file_changes("12\t3\tsrc/main.rs\n-\t-\tassets/logo.png\n");

        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].path, "src/main.rs");
        assert_eq!(changes[0].additions, Some(12));
        assert_eq!(changes[0].deletions, Some(3));
        assert_eq!(changes[1].path, "assets/logo.png");
        assert_eq!(changes[1].additions, None);
        assert_eq!(changes[1].deletions, None);
    }
}
