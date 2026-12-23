use crate::actions::sanitize_stderr;
use crate::git::{self, GitError};
use crate::prefs::{load_prefs_from_path, CommandError};
use crate::scanner;
use crate::status::validate_path_under_root;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemoteRepo {
    pub name: String,
    pub full_name: String,
    pub description: Option<String>,
    pub clone_url: String,
    pub html_url: String,
    pub is_private: bool,
    pub already_cloned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListRemoteReposResponse {
    pub owner: String,
    pub repos: Vec<RemoteRepo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CloneRepoResponse {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoPullRequest {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub is_draft: bool,
    pub head_branch: String,
    pub base_branch: String,
    pub author: Option<String>,
    pub url: String,
    pub updated_at: String,
    pub review_decision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoWorkflowRun {
    pub id: u64,
    pub title: String,
    pub workflow_name: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub head_branch: String,
    pub event: String,
    pub url: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoGithubActivity {
    pub pull_requests: Vec<RepoPullRequest>,
    pub workflow_runs: Vec<RepoWorkflowRun>,
}

#[derive(Debug, Deserialize)]
struct GhAuthor {
    login: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhPrItem {
    number: u64,
    title: String,
    state: String,
    #[serde(default)]
    is_draft: bool,
    head_ref_name: String,
    base_ref_name: String,
    author: Option<GhAuthor>,
    url: String,
    updated_at: String,
    review_decision: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhRunItem {
    database_id: u64,
    display_title: String,
    workflow_name: String,
    status: String,
    conclusion: Option<String>,
    head_branch: String,
    event: String,
    url: String,
    created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhRepoItem {
    name: String,
    name_with_owner: String,
    description: Option<String>,
    ssh_url: Option<String>,
    url: String,
    is_private: bool,
}

/// Parses `gh repo list --json ...` output and marks repos already cloned in `local_names`.
pub fn parse_gh_repo_list(
    json_str: &str,
    local_names: &HashSet<String>,
) -> Result<Vec<RemoteRepo>, CommandError> {
    let items: Vec<GhRepoItem> = serde_json::from_str(json_str).map_err(|err| {
        CommandError::new(
            "gh_parse_failed",
            format!("Could not parse GitHub CLI response: {err}"),
        )
    })?;

    let mut repos: Vec<RemoteRepo> = items
        .into_iter()
        .map(|item| {
            let already_cloned = local_names.contains(&item.name.to_lowercase());
            let clone_url = item
                .ssh_url
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("{}.git", item.url));
            RemoteRepo {
                name: item.name,
                full_name: item.name_with_owner,
                description: item.description.filter(|d| !d.trim().is_empty()),
                clone_url,
                html_url: item.url,
                is_private: item.is_private,
                already_cloned,
            }
        })
        .collect();

    repos.sort_by(|a, b| {
        a.already_cloned
            .cmp(&b.already_cloned)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(repos)
}

/// Validates that a repository directory name is a single safe path segment.
pub fn validate_clone_dir_name(name: &str) -> Result<String, CommandError> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
    {
        return Err(CommandError::validation_failed(
            "Invalid repository folder name.",
            "name",
            "Name must be a single folder name without path separators.",
        ));
    }
    Ok(trimmed.to_string())
}

fn fetch_gh_for_owner(
    owner: &str,
    local_names: &HashSet<String>,
) -> Result<Vec<RemoteRepo>, CommandError> {
    let mut args = vec!["repo", "list"];
    if !owner.is_empty() {
        args.push(owner);
    }
    args.extend([
        "--limit",
        "100",
        "--json",
        "name,nameWithOwner,description,sshUrl,url,isPrivate",
    ]);

    let output = Command::new("gh").args(&args).output().map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            CommandError::new(
                "gh_not_found",
                "GitHub CLI (gh) was not found on PATH. Install it with 'brew install gh'.",
            )
        } else {
            CommandError::new("gh_failed", format!("Failed to run gh: {err}"))
        }
    })?;

    if !output.status.success() {
        let stderr = sanitize_stderr(&String::from_utf8_lossy(&output.stderr));
        let lower = stderr.to_lowercase();
        if lower.contains("not logged into")
            || lower.contains("auth login")
            || lower.contains("authentication")
        {
            return Err(CommandError::new(
                "gh_auth_required",
                "GitHub CLI is not authenticated. Run 'gh auth login' in Terminal.",
            ));
        }
        return Err(CommandError::new(
            "gh_failed",
            if stderr.is_empty() {
                "GitHub CLI failed to list repositories.".to_string()
            } else {
                stderr
            },
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_gh_repo_list(&stdout, local_names)
}

/// Lists GitHub repositories for `owner` or all configured `github_accounts` (ephemeral).
pub fn list_remote_repos_from_prefs(
    prefs_path: &Path,
    owner: Option<&str>,
) -> Result<ListRemoteReposResponse, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;
    let root = Path::new(&root_str);

    let local_names: HashSet<String> = scanner::scan_directory(root)
        .map(|res| {
            res.repos
                .into_iter()
                .map(|r| r.name.to_lowercase())
                .collect()
        })
        .unwrap_or_default();

    let owners: Vec<String> = if let Some(explicit) = owner.map(str::trim).filter(|s| !s.is_empty())
    {
        vec![explicit.to_string()]
    } else if !prefs.github_accounts.is_empty() {
        prefs.github_accounts.clone()
    } else {
        let fallback = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if fallback.is_empty() {
            vec![]
        } else {
            vec![fallback]
        }
    };

    if owners.is_empty() {
        return Ok(ListRemoteReposResponse {
            owner: String::new(),
            repos: Vec::new(),
        });
    }

    let mut seen_full = HashSet::new();
    let mut combined = Vec::new();
    let mut first_err: Option<CommandError> = None;

    for target_owner in &owners {
        match fetch_gh_for_owner(target_owner, &local_names) {
            Ok(list) => {
                for repo in list {
                    if seen_full.insert(repo.full_name.to_lowercase()) {
                        combined.push(repo);
                    }
                }
            }
            Err(err) => {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }
    }

    if combined.is_empty() {
        if let Some(err) = first_err {
            return Err(err);
        }
    }

    combined.sort_by(|a, b| {
        a.already_cloned
            .cmp(&b.already_cloned)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(ListRemoteReposResponse {
        owner: owners.join(", "),
        repos: combined,
    })
}

/// Clones `clone_url` into `<root_path>/<name>` using argv-only `git clone`.
pub fn clone_remote_repo_from_prefs(
    prefs_path: &Path,
    clone_url: &str,
    name: &str,
) -> Result<CloneRepoResponse, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;
    let root = Path::new(&root_str);
    if !root.is_dir() {
        return Err(CommandError::new(
            "root_missing",
            "Library root folder does not exist.",
        ));
    }

    let safe_name = validate_clone_dir_name(name)?;
    let trimmed_url = clone_url.trim();
    if trimmed_url.is_empty() {
        return Err(CommandError::validation_failed(
            "Clone URL cannot be empty.",
            "clone_url",
            "Clone URL is required.",
        ));
    }

    let target = root.join(&safe_name);
    if target.exists() {
        return Err(CommandError::new(
            "path_exists",
            format!("Folder '{}' already exists in this workspace.", safe_name),
        ));
    }

    match git::run(root, &["clone", trimmed_url, &safe_name]) {
        Ok(_) => Ok(CloneRepoResponse {
            name: safe_name,
            path: target.to_string_lossy().into_owned(),
        }),
        Err(GitError::NotFound) => Err(CommandError::new(
            "git_not_found",
            "git executable was not found on PATH.",
        )),
        Err(GitError::Io(msg)) | Err(GitError::NonZero { stderr: msg, .. }) => {
            Err(CommandError::new("git_failed", sanitize_stderr(&msg)))
        }
    }
}

/// Parses `gh pr list --json ...` output into `RepoPullRequest` items.
pub fn parse_gh_pr_list(json_str: &str) -> Result<Vec<RepoPullRequest>, CommandError> {
    let items: Vec<GhPrItem> = serde_json::from_str(json_str).map_err(|err| {
        CommandError::new(
            "gh_parse_failed",
            format!("Could not parse GitHub PR response: {err}"),
        )
    })?;

    Ok(items
        .into_iter()
        .map(|item| RepoPullRequest {
            number: item.number,
            title: item.title,
            state: item.state,
            is_draft: item.is_draft,
            head_branch: item.head_ref_name,
            base_branch: item.base_ref_name,
            author: item
                .author
                .and_then(|a| a.login)
                .filter(|s| !s.trim().is_empty()),
            url: item.url,
            updated_at: item.updated_at,
            review_decision: item.review_decision.filter(|s| !s.trim().is_empty()),
        })
        .collect())
}

/// Parses `gh run list --json ...` output into `RepoWorkflowRun` items.
pub fn parse_gh_run_list(json_str: &str) -> Result<Vec<RepoWorkflowRun>, CommandError> {
    let items: Vec<GhRunItem> = serde_json::from_str(json_str).map_err(|err| {
        CommandError::new(
            "gh_parse_failed",
            format!("Could not parse GitHub Actions response: {err}"),
        )
    })?;

    Ok(items
        .into_iter()
        .map(|item| RepoWorkflowRun {
            id: item.database_id,
            title: item.display_title,
            workflow_name: item.workflow_name,
            status: item.status,
            conclusion: item.conclusion.filter(|s| !s.trim().is_empty()),
            head_branch: item.head_branch,
            event: item.event,
            url: item.url,
            created_at: item.created_at,
        })
        .collect())
}

fn map_gh_stderr(stderr: &str, fallback: &str) -> CommandError {
    let clean = sanitize_stderr(stderr);
    let lower = clean.to_lowercase();
    if lower.contains("not logged into")
        || lower.contains("auth login")
        || lower.contains("authentication")
    {
        return CommandError::new(
            "gh_auth_required",
            "GitHub CLI is not authenticated. Run 'gh auth login' in Terminal.",
        );
    }
    if lower.contains("none of the git remotes")
        || lower.contains("no git remotes")
        || lower.contains("could not resolve to a repository")
    {
        return CommandError::new(
            "gh_no_github_remote",
            "This repository does not point to a GitHub remote.",
        );
    }
    CommandError::new(
        "gh_failed",
        if clean.is_empty() {
            fallback.to_string()
        } else {
            clean
        },
    )
}

fn run_gh_in_repo(repo_path: &Path, args: &[&str], fallback: &str) -> Result<String, CommandError> {
    let output = Command::new("gh")
        .args(args)
        .current_dir(repo_path)
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                CommandError::new(
                    "gh_not_found",
                    "GitHub CLI (gh) was not found on PATH. Install it with 'brew install gh'.",
                )
            } else {
                CommandError::new("gh_failed", format!("Failed to run gh: {err}"))
            }
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(map_gh_stderr(&stderr, fallback));
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Fetches recent pull requests and GitHub Actions workflow runs for `target_path`.
pub fn get_repo_github_activity_from_prefs(
    prefs_path: &Path,
    target_path: &str,
) -> Result<RepoGithubActivity, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;
    let root = Path::new(&root_str);
    let canonical = validate_path_under_root(root, Path::new(target_path))?;

    let (pr_res, run_res) = std::thread::scope(|s| {
        let pr_handle = s.spawn(|| {
            let stdout = run_gh_in_repo(
                &canonical,
                &[
                    "pr",
                    "list",
                    "--state",
                    "all",
                    "--limit",
                    "12",
                    "--json",
                    "number,title,state,isDraft,headRefName,baseRefName,author,url,updatedAt,reviewDecision",
                ],
                "GitHub CLI failed to list pull requests.",
            )?;
            parse_gh_pr_list(&stdout)
        });

        let run_handle = s.spawn(|| {
            let stdout = run_gh_in_repo(
                &canonical,
                &[
                    "run",
                    "list",
                    "--limit",
                    "12",
                    "--json",
                    "databaseId,displayTitle,workflowName,status,conclusion,headBranch,event,url,createdAt",
                ],
                "GitHub CLI failed to list workflow runs.",
            )?;
            parse_gh_run_list(&stdout)
        });

        (
            pr_handle
                .join()
                .unwrap_or_else(|_| Err(CommandError::new("gh_failed", "PR worker panicked."))),
            run_handle.join().unwrap_or_else(|_| {
                Err(CommandError::new("gh_failed", "Actions worker panicked."))
            }),
        )
    });

    match (pr_res, run_res) {
        (Ok(pull_requests), Ok(workflow_runs)) => Ok(RepoGithubActivity {
            pull_requests,
            workflow_runs,
        }),
        (Ok(pull_requests), Err(_)) => Ok(RepoGithubActivity {
            pull_requests,
            workflow_runs: Vec::new(),
        }),
        (Err(_), Ok(workflow_runs)) => Ok(RepoGithubActivity {
            pull_requests: Vec::new(),
            workflow_runs,
        }),
        (Err(err), Err(_)) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gh_repo_list_and_marks_cloned_repos() {
        let json = r#"[
          {
            "name": "myplaystore",
            "nameWithOwner": "uminocelo/myplaystore",
            "description": "Local repo store",
            "sshUrl": "git@github.com:uminocelo/myplaystore.git",
            "url": "https://github.com/uminocelo/myplaystore",
            "isPrivate": false
          },
          {
            "name": "awesome-cli",
            "nameWithOwner": "uminocelo/awesome-cli",
            "description": "",
            "sshUrl": "",
            "url": "https://github.com/uminocelo/awesome-cli",
            "isPrivate": true
          }
        ]"#;

        let mut local = HashSet::new();
        local.insert("myplaystore".to_string());

        let repos = parse_gh_repo_list(json, &local).unwrap();
        assert_eq!(repos.len(), 2);
        // Not-yet-cloned repos come first.
        assert_eq!(repos[0].name, "awesome-cli");
        assert!(!repos[0].already_cloned);
        assert_eq!(
            repos[0].clone_url,
            "https://github.com/uminocelo/awesome-cli.git"
        );
        assert!(repos[0].is_private);

        assert_eq!(repos[1].name, "myplaystore");
        assert!(repos[1].already_cloned);
    }

    #[test]
    fn validate_clone_dir_name_rejects_traversal() {
        assert!(validate_clone_dir_name("../evil").is_err());
        assert!(validate_clone_dir_name("a/b").is_err());
        assert!(validate_clone_dir_name("").is_err());
        assert_eq!(validate_clone_dir_name("my-app").unwrap(), "my-app");
    }

    #[test]
    fn parses_gh_pr_list_items() {
        let json = r#"[
          {
            "number": 42,
            "title": "feat: add git graph lanes",
            "state": "OPEN",
            "isDraft": false,
            "headRefName": "feat/git-graph",
            "baseRefName": "develop",
            "author": { "login": "uminocelo" },
            "url": "https://github.com/uminocelo/myplaystore/pull/42",
            "updatedAt": "2026-12-22T22:10:00Z",
            "reviewDecision": "APPROVED"
          }
        ]"#;

        let prs = parse_gh_pr_list(json).unwrap();
        assert_eq!(prs.len(), 1);
        assert_eq!(prs[0].number, 42);
        assert_eq!(prs[0].state, "OPEN");
        assert_eq!(prs[0].head_branch, "feat/git-graph");
        assert_eq!(prs[0].base_branch, "develop");
        assert_eq!(prs[0].author.as_deref(), Some("uminocelo"));
        assert_eq!(prs[0].review_decision.as_deref(), Some("APPROVED"));
    }

    #[test]
    fn parses_gh_run_list_items() {
        let json = r#"[
          {
            "databaseId": 9901,
            "displayTitle": "CI Build",
            "workflowName": "Rust & Svelte CI",
            "status": "completed",
            "conclusion": "success",
            "headBranch": "develop",
            "event": "push",
            "url": "https://github.com/uminocelo/myplaystore/actions/runs/9901",
            "createdAt": "2026-12-22T22:15:00Z"
          }
        ]"#;

        let runs = parse_gh_run_list(json).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].id, 9901);
        assert_eq!(runs[0].workflow_name, "Rust & Svelte CI");
        assert_eq!(runs[0].status, "completed");
        assert_eq!(runs[0].conclusion.as_deref(), Some("success"));
        assert_eq!(runs[0].head_branch, "develop");
    }
}
