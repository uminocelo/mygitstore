use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitOutput {
    pub status_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError {
    NotFound,
    Io(String),
    NonZero {
        status_code: Option<i32>,
        stderr: String,
    },
}

/// Runs `git` with argv-only arguments (no shell interpolation) in `cwd`.
pub fn run(cwd: &Path, args: &[&str]) -> Result<GitOutput, GitError> {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                GitError::NotFound
            } else {
                GitError::Io(err.to_string())
            }
        })?;

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let status_code = output.status.code();

    if output.status.success() {
        Ok(GitOutput {
            status_code,
            stdout,
            stderr,
        })
    } else {
        Err(GitError::NonZero {
            status_code,
            stderr: stderr.trim().to_string(),
        })
    }
}
