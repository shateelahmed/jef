//! Repository discovery: the first-level directories of the target directory that contain a
//! `.git` entry (directory or file), sorted by name, minus `skip_dirs`; and the `-m` filter.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// One repository of the target directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    /// The directory name, e.g. `order-service`.
    pub name: String,
    /// The full path of the repository directory.
    pub path: PathBuf,
}

/// Every repository of `target` (sorted by name in byte order), without those named in
/// `skip_dirs`. Hidden directories are ignored, like the shell glob `*/` did.
pub fn discover(target: &Path, skip_dirs: &[String]) -> Result<Vec<Repo>> {
    let entries = fs::read_dir(target).map_err(|e| {
        Error::config(format!(
            "Cannot read the target directory {}: {e}",
            target.display()
        ))
    })?;
    let mut repos: Vec<Repo> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_string();
            let path = entry.path();
            let wanted = !name.starts_with('.')
                && !skip_dirs.contains(&name)
                && path.is_dir()
                && path.join(".git").exists();
            wanted.then_some(Repo { name, path })
        })
        .collect();
    repos.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    Ok(repos)
}

/// Split `-m` values on commas and whitespace; empty pieces are dropped.
pub fn split_names(values: &[String]) -> Vec<String> {
    values
        .iter()
        .flat_map(|v| v.split(|c: char| c == ',' || c.is_whitespace()))
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .collect()
}

/// Keep only the repositories named with `-m` (raw values; nothing given keeps all), in repository
/// order. An unknown name, or values that hold no name at all, is a usage error (exit 2).
pub fn filter(repos: Vec<Repo>, values: &[String]) -> Result<Vec<Repo>> {
    if values.is_empty() {
        return Ok(repos);
    }
    let names = split_names(values);
    if names.is_empty() {
        return Err(Error::usage(
            "option '-m/--repo' needs at least one repository name",
        ));
    }
    if let Some(unknown) = names.iter().find(|n| !repos.iter().any(|r| &r.name == *n)) {
        return Err(Error::usage(format!(
            "unknown repository '{unknown}' (not a git repository in the target directory, or listed in skip_dirs)"
        )));
    }
    Ok(repos
        .into_iter()
        .filter(|r| names.contains(&r.name))
        .collect())
}

/// How the banner shows the `-m` selection: "all", or the values as given (space joined).
pub fn selection_label(values: &[String]) -> String {
    let given: Vec<&str> = values
        .iter()
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .collect();
    if given.is_empty() {
        "all".to_string()
    } else {
        given.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for name in ["beta", "alpha", "skipme", "Zed", ".hidden"] {
            fs::create_dir_all(dir.path().join(name).join(".git")).unwrap();
        }
        fs::create_dir(dir.path().join("plain")).unwrap();
        fs::create_dir(dir.path().join("worktree")).unwrap();
        fs::write(dir.path().join("worktree").join(".git"), "gitdir: /x").unwrap();
        fs::write(dir.path().join("loose-file"), "x").unwrap();
        fs::create_dir_all(dir.path().join("plain").join("nested").join(".git")).unwrap();
        dir
    }

    fn names(repos: &[Repo]) -> Vec<&str> {
        repos.iter().map(|r| r.name.as_str()).collect()
    }

    #[test]
    fn discovers_sorted_first_level_repos() {
        let ws = workspace();
        let repos = discover(ws.path(), &s(&["skipme"])).unwrap();
        assert_eq!(names(&repos), ["Zed", "alpha", "beta", "worktree"]);
        assert_eq!(repos[1].path, ws.path().join("alpha"));
    }

    #[test]
    fn missing_target_is_a_config_error() {
        let e = discover(Path::new("/no/such/dir/here"), &[]).unwrap_err();
        assert_eq!(e.exit_code(), 1);
    }

    #[test]
    fn splits_on_commas_and_whitespace() {
        assert_eq!(
            split_names(&s(&["a,b", "c d", " ,e,, "])),
            ["a", "b", "c", "d", "e"]
        );
    }

    #[test]
    fn filter_keeps_repo_order() {
        let ws = workspace();
        let repos = discover(ws.path(), &[]).unwrap();
        let kept = filter(repos, &s(&["beta,alpha", "beta"])).unwrap();
        assert_eq!(names(&kept), ["alpha", "beta"]);
    }

    #[test]
    fn filter_rejects_unknown_and_skipped_names() {
        let ws = workspace();
        let repos = discover(ws.path(), &s(&["skipme"])).unwrap();
        for bad in ["nosuch", "skipme", "plain"] {
            let e = filter(repos.clone(), &s(&["alpha", bad])).unwrap_err();
            assert_eq!(e.exit_code(), 2);
            assert_eq!(
                e.to_string(),
                format!("unknown repository '{bad}' (not a git repository in the target directory, or listed in skip_dirs)")
            );
        }
        assert_eq!(filter(repos, &s(&[","])).unwrap_err().exit_code(), 2);
    }

    #[test]
    fn selection_labels() {
        assert_eq!(selection_label(&[]), "all");
        assert_eq!(selection_label(&s(&["a,b", "c"])), "a,b c");
    }
}
