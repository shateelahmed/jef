//! `jef merged`: list (and with `-D` delete) the local and remote branches already merged into
//! the default branch.
//!
//! One scan per repository (fetch, then read-only checks; in parallel), then the listing, the
//! dry run or the plan, confirmation and a compare-and-delete: a branch is only removed when it
//! still points at the commit the scan saw.

use std::collections::HashSet;
use std::process::{Command, Stdio};
use std::time::Duration;

use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::cli::MergedArgs;
use crate::context::Context;
use crate::error::{Error, Result};
use crate::git::Git;
use crate::parallel::{Counts, Outcome};
use crate::repos::Repo;
use crate::ui::color::{self, GREEN, RED, YELLOW};
use crate::ui::tree::{Group, Item, Node};
use crate::ui::{progress, report};

/// Why a merged branch is listed but not deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kept {
    /// Checked out in a worktree.
    CheckedOut,
    /// No commits of its own (only without `--include-empty`).
    NoCommits,
}

/// What happened to a branch the deletion tried to remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Deleted,
    /// It moved since the scan and was kept.
    Changed,
    Failed,
}

#[derive(Debug, Clone)]
struct Branch {
    name: String,
    /// The commit at scan time.
    sha: String,
    kept: Option<Kept>,
    fate: Option<Fate>,
    /// git's output when the branch could not be deleted.
    error: String,
}

impl Branch {
    fn new(name: String, sha: String, kept: Option<Kept>) -> Self {
        Branch {
            name,
            sha,
            kept,
            fate: None,
            error: String::new(),
        }
    }
    fn deletable(&self) -> bool {
        self.kept.is_none()
    }
    fn counted(&self, mode: Counting) -> bool {
        match mode {
            Counting::All => true,
            Counting::Deletable => self.deletable(),
            Counting::Deleted => self.fate == Some(Fate::Deleted),
        }
    }
}

/// Which branches the counts of a list include.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Counting {
    /// The listing: every branch shown.
    All,
    /// The plan and the dry run: branches that will be deleted.
    Deletable,
    /// The result: branches that were deleted.
    Deleted,
}

/// The scan of one repository.
#[derive(Debug, Clone, Default)]
struct Scan {
    /// Neither origin/<default> nor <default> exists.
    nobase: bool,
    fetch_failed: bool,
    local: Vec<Branch>,
    remote: Vec<Branch>,
}

impl Scan {
    fn has_merged(&self) -> bool {
        !self.local.is_empty() || !self.remote.is_empty()
    }
    fn has_problem(&self) -> bool {
        self.nobase || self.fetch_failed
    }
    fn shown(&self) -> bool {
        self.has_merged() || self.has_problem()
    }
    fn deletable(&self) -> usize {
        self.counted(Counting::Deletable)
    }
    fn counted(&self, mode: Counting) -> usize {
        self.local
            .iter()
            .chain(&self.remote)
            .filter(|b| b.counted(mode))
            .count()
    }
}

/// The settings every scan shares.
struct Settings<'a> {
    default_branch: &'a str,
    protected: GlobSet,
    want_local: bool,
    want_remote: bool,
    include_empty: bool,
    merge_tree: bool,
}

/// Run `jef merged`.
pub fn run(ctx: &Context, args: &MergedArgs) -> Result<()> {
    let default_branch = ctx
        .config
        .default_branch
        .as_deref()
        .filter(|b| !b.is_empty())
        .ok_or_else(|| {
            Error::config(format!(
                "default_branch is not set in {}",
                ctx.config_path.display()
            ))
        })?;
    let protected = protected_set(&ctx.config.protected_branches)?;
    let workspace = ctx.workspace()?;

    // neither -l nor -r, or both, means both
    let (want_local, want_remote) = match (args.local, args.remote) {
        (true, false) => (true, false),
        (false, true) => (false, true),
        _ => (true, true),
    };
    let scope = match (want_local, want_remote) {
        (true, true) => "local and remote",
        (true, false) => "local",
        _ => "remote",
    };
    let protected_text = if ctx.config.protected_branches.is_empty() {
        "default branch only".to_string()
    } else {
        ctx.config.protected_branches.join(", ")
    };
    report::banner("Target directory", workspace.target.display());
    report::banner("Branches", scope);
    report::banner("Repositories", ctx.selection_label());
    report::banner("Delete", args.delete);
    report::banner("Dry run", args.dry_run);
    report::banner("Protected", protected_text);

    let merge_tree = git_supports_merge_tree();
    if !merge_tree {
        println!(
            "{}",
            color::yellow("Note: this git is older than 2.38, so squash and rebase merged branches cannot be detected; only branches that are ancestors of the default branch are listed.")
        );
    }

    let settings = Settings {
        default_branch,
        protected,
        want_local,
        want_remote,
        include_empty: args.delete && args.include_empty,
        merge_tree,
    };
    let mut scans = ctx
        .parallel()
        .run(&workspace.repos, |repo, _out| scan_repo(repo, &settings));
    let repos = &workspace.repos;

    let mut counts = Counts::default();
    let found = scans.iter().any(Scan::has_merged);
    if !args.delete {
        print_total("", &scans, Counting::All);
        for (repo, scan) in repos.iter().zip(&scans) {
            if !scan.shown() {
                counts.add(Outcome::Skipped);
                continue;
            }
            println!();
            print!(
                "{}",
                render(&repo.name, scan, "", default_branch, true, Counting::All)
            );
            counts.add(if scan.fetch_failed {
                Outcome::Failed
            } else if scan.has_merged() {
                Outcome::Done
            } else {
                Outcome::Skipped
            });
        }
    } else if args.dry_run {
        println!("\nWould delete these merged branches:");
        print_total("  ", &scans, Counting::Deletable);
        let mut first = true;
        for (repo, scan) in repos.iter().zip(&scans) {
            if !scan.shown() {
                continue;
            }
            if !first {
                println!();
            }
            first = false;
            print!(
                "{}",
                render(
                    &repo.name,
                    scan,
                    "  ",
                    default_branch,
                    true,
                    Counting::Deletable
                )
            );
        }
        if !found {
            println!("\nNo merged branches found");
        }
        return finish_branches(&scans, true, ctx.elapsed());
    } else {
        let branch_count: usize = scans.iter().map(Scan::deletable).sum();
        let repo_count = scans.iter().filter(|s| s.deletable() > 0).count();
        if branch_count > 0 {
            println!("\nWill delete these merged branches:");
            print_total("  ", &scans, Counting::Deletable);
            let mut first = true;
            for (repo, scan) in repos.iter().zip(&scans) {
                if scan.deletable() == 0 {
                    continue;
                }
                if !first {
                    println!();
                }
                first = false;
                print!(
                    "{}",
                    render(
                        &repo.name,
                        scan,
                        "  ",
                        default_branch,
                        false,
                        Counting::Deletable
                    )
                );
            }
            println!();
            let question = format!(
                "Delete {} in {}?",
                plural(branch_count, "branch", "branches"),
                plural(repo_count, "repository", "repositories")
            );
            ctx.confirm(&question, "delete", "deleted", args.yes)?;
        }
        // the plan ends with a blank line unless a question followed it
        if !(branch_count > 0 && args.yes) {
            println!();
        }
        // delete everywhere first: the Total line counts what was deleted
        {
            let _progress = progress::start_counting(branch_count, "branches deleted");
            for (repo, scan) in repos.iter().zip(scans.iter_mut()) {
                if scan.deletable() > 0 {
                    progress::working(&repo.name);
                    delete_repo(repo, scan);
                    progress::idle(&repo.name);
                }
            }
        }
        println!("Deleted merged branches:");
        print_total("  ", &scans, Counting::Deleted);
        let mut first = true;
        for (repo, scan) in repos.iter().zip(&scans) {
            if !scan.shown() {
                continue;
            }
            if !first {
                println!();
            }
            first = false;
            print!(
                "{}",
                render(
                    &repo.name,
                    scan,
                    "  ",
                    default_branch,
                    true,
                    Counting::Deleted
                )
            );
        }
        if !found {
            println!("\nNo merged branches found");
        }
        return finish_branches(&scans, false, ctx.elapsed());
    }

    if !found {
        println!("\nNo merged branches found");
    }
    report::finish(&counts, ctx.elapsed())
}

/// The protected_branches patterns as a glob set (`*` also matches `/`, like a shell `case`).
fn protected_set(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = Glob::new(pattern).map_err(|e| {
            Error::config(format!("Invalid protected_branches entry '{pattern}': {e}"))
        })?;
        builder.add(glob);
    }
    builder
        .build()
        .map_err(|e| Error::config(format!("Invalid protected_branches: {e}")))
}

/// True when git is 2.38 or newer (needed for `merge-tree --write-tree`). Unknown: assume yes.
fn git_supports_merge_tree() -> bool {
    let out = Command::new("git")
        .arg("--version")
        .stdin(Stdio::null())
        .output();
    let Ok(out) = out else { return true };
    version_at_least(&String::from_utf8_lossy(&out.stdout), 2, 38).unwrap_or(true)
}

/// Parse "git version X.Y..." and compare with major.minor.
fn version_at_least(text: &str, major: u32, minor: u32) -> Option<bool> {
    let rest = text.trim().strip_prefix("git version ")?;
    let mut parts = rest.split(|c: char| !c.is_ascii_digit());
    let x: u32 = parts.next()?.parse().ok()?;
    let y: u32 = parts.next()?.parse().ok()?;
    Some((x, y) >= (major, minor))
}

/// Refs under `prefix` as (sha, name without the prefix).
fn refs(git: &Git, prefix: &str) -> Vec<(String, String)> {
    git.stdout(["for-each-ref", "--format=%(objectname) %(refname)", prefix])
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let (sha, name) = line.split_once(' ')?;
            let name = name.strip_prefix(prefix)?.strip_prefix('/')?;
            Some((sha.to_string(), name.to_string()))
        })
        .collect()
}

/// Fetch, then find the merged branches of one repository.
fn scan_repo(repo: &Repo, s: &Settings) -> Scan {
    let git = Git::new(&repo.path);
    let mut scan = Scan {
        fetch_failed: !git.ok(["fetch", "--prune", "origin"]),
        ..Scan::default()
    };
    let remote_base = format!("refs/remotes/origin/{}", s.default_branch);
    let local_base = format!("refs/heads/{}", s.default_branch);
    let base = if git.ref_exists(&remote_base) {
        remote_base
    } else if git.ref_exists(&local_base) {
        local_base
    } else {
        scan.nobase = true;
        return scan;
    };
    let base_tree = git
        .stdout(["rev-parse", &format!("{base}^{{tree}}")])
        .unwrap_or_default();
    let origin_head = git
        .stdout([
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ])
        .map(|h| h.strip_prefix("origin/").unwrap_or(&h).to_string())
        .unwrap_or_default();
    let skip = |name: &str| {
        name.is_empty()
            || name == s.default_branch
            || name == origin_head
            || s.protected.is_match(name)
    };
    // Some(true): merged as an ancestor; Some(false): merging would change nothing
    let merged = |full_ref: &str| -> Option<bool> {
        if git.ok(["merge-base", "--is-ancestor", full_ref, &base]) {
            return Some(true);
        }
        if !s.merge_tree {
            return None;
        }
        let out = git
            .output(["merge-tree", "--write-tree", &base, full_ref])
            .ok()?;
        (out.success && !base_tree.is_empty() && out.stdout.lines().next() == Some(&base_tree))
            .then_some(false)
    };
    let mut first_parent: Option<HashSet<String>> = None;
    let mut empty_tip = |sha: &str| {
        first_parent
            .get_or_insert_with(|| {
                git.stdout(["rev-list", "--first-parent", &base])
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_string)
                    .collect()
            })
            .contains(sha)
    };

    if s.want_local {
        let busy: HashSet<String> = git
            .stdout(["worktree", "list", "--porcelain"])
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.strip_prefix("branch refs/heads/"))
            .map(str::to_string)
            .collect();
        for (sha, name) in refs(&git, "refs/heads") {
            if skip(&name) {
                continue;
            }
            let Some(ancestor) = merged(&format!("refs/heads/{name}")) else {
                continue;
            };
            let empty = ancestor && empty_tip(&sha);
            let kept = if busy.contains(&name) {
                Some(Kept::CheckedOut)
            } else if empty && !s.include_empty {
                Some(Kept::NoCommits)
            } else {
                None
            };
            scan.local.push(Branch::new(name, sha, kept));
        }
    }

    if s.want_remote && !scan.fetch_failed {
        for (sha, name) in refs(&git, "refs/remotes/origin") {
            if name == "HEAD" || skip(&name) {
                continue;
            }
            let Some(ancestor) = merged(&format!("refs/remotes/origin/{name}")) else {
                continue;
            };
            let empty = ancestor && empty_tip(&sha);
            let kept = (empty && !s.include_empty).then_some(Kept::NoCommits);
            scan.remote.push(Branch::new(name, sha, kept));
        }
    }
    scan
}

/// The summary of `--delete` in branches (`dry_run`: what would be deleted); exit 3 when a
/// branch could not be deleted or a fetch failed.
fn finish_branches(scans: &[Scan], dry_run: bool, elapsed: Duration) -> Result<()> {
    let branches = || scans.iter().flat_map(|s| s.local.iter().chain(&s.remote));
    let count = |f: &dyn Fn(&Branch) -> bool| branches().filter(|b| f(b)).count();
    let unfetched = scans.iter().filter(|s| s.fetch_failed).count();
    let refused = count(&|b| b.fate == Some(Fate::Failed));
    let kept = count(&|b| b.kept.is_some() || b.fate == Some(Fate::Changed));
    let mut line = if dry_run {
        format!(
            "Summary: {}, {}",
            color::paint(GREEN, format!("{} to delete", count(&Branch::deletable))),
            color::paint(YELLOW, format!("{kept} kept")),
        )
    } else {
        let refused_text = format!("{refused} could not be deleted");
        format!(
            "Summary: {}, {}, {}",
            color::paint(
                GREEN,
                format!("{} deleted", count(&|b| b.fate == Some(Fate::Deleted)))
            ),
            if refused > 0 {
                color::paint(RED, refused_text)
            } else {
                refused_text
            },
            color::paint(YELLOW, format!("{kept} kept")),
        )
    };
    if unfetched > 0 {
        let text = format!(
            "{} could not be fetched",
            plural(unfetched, "repository", "repositories")
        );
        line.push_str(&format!(", {}", color::paint(RED, text)));
    }
    line.push_str(&format!(" in {}", report::format_duration(elapsed)));
    println!("\n{line}");
    if refused + unfetched > 0 {
        return Err(Error::RepoFailures(refused + unfetched));
    }
    Ok(())
}

/// Delete the deletable branches of one repository as a compare-and-delete, recording each
/// branch's fate in the scan and stepping the progress line.
fn delete_repo(repo: &Repo, scan: &mut Scan) {
    let git = Git::new(&repo.path);

    for branch in scan.local.iter_mut().filter(|b| b.deletable()) {
        let full = format!("refs/heads/{}", branch.name);
        let fate = if git.ok(["update-ref", "-d", &full, &branch.sha]) {
            // what git branch -D also removes
            let _ = git.ok([
                "config",
                "--remove-section",
                &format!("branch.{}", branch.name),
            ]);
            Fate::Deleted
        } else {
            match git.stdout(["rev-parse", "--verify", "--quiet", &full]) {
                None => Fate::Deleted, // already gone
                Some(current) if current != branch.sha => Fate::Changed,
                Some(_) => Fate::Failed,
            }
        };
        branch.fate = Some(fate);
        progress::step(1, usize::from(fate == Fate::Deleted));
    }

    let targets: Vec<usize> = (0..scan.remote.len())
        .filter(|&i| scan.remote[i].deletable())
        .collect();
    if !targets.is_empty() {
        // one push for all of them; a server can refuse the whole push over one branch
        // (GitLab's protected branches, a pre-receive hook), so retry what is left one by one
        let output = push_delete(&git, scan.remote.as_slice(), &targets);
        settle_remote(&git, &mut scan.remote, &targets, &output);
        let left: Vec<usize> = targets
            .iter()
            .copied()
            .filter(|&i| scan.remote[i].fate == Some(Fate::Failed))
            .collect();
        let settled = targets.len() - left.len();
        let deleted = targets
            .iter()
            .filter(|&&i| scan.remote[i].fate == Some(Fate::Deleted))
            .count();
        progress::step(settled, deleted);
        if targets.len() > 1 {
            for i in left {
                let output = push_delete(&git, scan.remote.as_slice(), &[i]);
                settle_remote(&git, &mut scan.remote, &[i], &output);
                progress::step(1, usize::from(scan.remote[i].fate == Some(Fate::Deleted)));
            }
        } else {
            progress::step(left.len(), 0);
        }
    }
}

/// `git push origin --delete` of the remote branches at `targets`, each leased to its scanned
/// commit: (whether git succeeded, its combined output).
fn push_delete(git: &Git, remote: &[Branch], targets: &[usize]) -> (bool, String) {
    let mut push: Vec<String> = vec!["push".into(), "origin".into(), "--delete".into()];
    for &i in targets {
        let b = &remote[i];
        push.push(format!(
            "--force-with-lease=refs/heads/{}:{}",
            b.name, b.sha
        ));
    }
    push.extend(
        targets
            .iter()
            .map(|&i| format!("refs/heads/{}", remote[i].name)),
    );
    git.output_combined(&push).unwrap_or_default()
}

/// Ask origin which of the branches at `targets` are gone and record each one's fate;
/// git's output goes with the branches that could not be deleted.
fn settle_remote(git: &Git, remote: &mut [Branch], targets: &[usize], push: &(bool, String)) {
    let (push_ok, push_output) = push;
    let mut ls = vec!["ls-remote".to_string(), "origin".to_string()];
    ls.extend(
        targets
            .iter()
            .map(|&i| format!("refs/heads/{}", remote[i].name)),
    );
    let state = git.output(&ls).ok().filter(|o| o.success).map(|o| o.stdout);
    for &i in targets {
        let b = &mut remote[i];
        let fate = match &state {
            None if *push_ok => Fate::Deleted,
            None => Fate::Failed,
            Some(state) => {
                let wanted = format!("refs/heads/{}", b.name);
                let now = state.lines().find_map(|l| {
                    let mut parts = l.split_whitespace();
                    let sha = parts.next()?;
                    (parts.next()? == wanted).then_some(sha)
                });
                match now {
                    None => Fate::Deleted,
                    Some(sha) if sha != b.sha => Fate::Changed,
                    Some(_) => Fate::Failed,
                }
            }
        };
        b.fate = Some(fate);
        b.error = if fate == Fate::Failed {
            push_output.trim_end().to_string()
        } else {
            String::new()
        };
    }
}

/// "1 branch", "3 branches".
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// "<indent>Total: N branches in M repositories" over the branches `mode` counts; nothing when
/// there are none.
fn print_total(indent: &str, scans: &[Scan], mode: Counting) {
    let shown: Vec<usize> = scans
        .iter()
        .map(|s| s.counted(mode))
        .filter(|&n| n > 0)
        .collect();
    let total: usize = shown.iter().sum();
    if total == 0 {
        return;
    }
    println!(
        "{indent}Total: {} in {}",
        plural(total, "branch", "branches"),
        plural(shown.len(), "repository", "repositories")
    );
}

/// The note after a branch.
fn note(b: &Branch) -> String {
    match (b.fate, b.kept) {
        (Some(Fate::Failed), _) => format!(" {}", color::paint(RED, "(could not delete)")),
        (Some(Fate::Changed), _) => {
            format!(" {}", color::paint(YELLOW, "(changed since scan, kept)"))
        }
        (_, Some(Kept::CheckedOut)) => format!(" {}", color::paint(YELLOW, "(checked out, kept)")),
        (_, Some(Kept::NoCommits)) => format!(" {}", color::paint(YELLOW, "(no commits, kept)")),
        _ => String::new(),
    }
}

/// The repository's block: name (with count), problems when asked for, local and remote groups.
fn render(
    name: &str,
    scan: &Scan,
    indent: &str,
    default_branch: &str,
    problems: bool,
    mode: Counting,
) -> String {
    let counted = |branches: &[Branch]| branches.iter().filter(|b| b.counted(mode)).count();
    let item = |text: String, b: &Branch| Item {
        text,
        note: note(b),
        details: b.error.lines().map(str::to_string).collect(),
    };
    let mut groups = Vec::new();
    if !scan.local.is_empty() {
        groups.push(Group {
            label: Some("local".into()),
            items: scan.local.iter().map(|b| item(b.name.clone(), b)).collect(),
            count: Some(counted(&scan.local)),
        });
    }
    if !scan.remote.is_empty() {
        groups.push(Group {
            label: Some("remote".into()),
            items: scan
                .remote
                .iter()
                .map(|b| item(format!("origin/{}", b.name), b))
                .collect(),
            count: Some(counted(&scan.remote)),
        });
    }
    let count = scan.counted(mode);
    let node = Node {
        name: name.to_string(),
        count: (count > 0).then_some(count),
        groups,
    };
    let text = node.render(indent);
    if !problems || !scan.has_problem() {
        return text;
    }
    let (head, rest) = text.split_once('\n').unwrap_or((&text, ""));
    let mut out = format!("{head}\n");
    if scan.nobase {
        out.push_str(&format!(
            "{indent}  Neither origin/{default_branch} nor {default_branch} exists in {name}. skipping...\n"
        ));
    }
    if scan.fetch_failed {
        out.push_str(&format!(
            "{indent}  {}\n",
            color::red(format!("Could not fetch origin in {name}"))
        ));
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_versions() {
        assert_eq!(version_at_least("git version 2.38.0\n", 2, 38), Some(true));
        assert_eq!(
            version_at_least("git version 2.54.0 (Apple Git-157)", 2, 38),
            Some(true)
        );
        assert_eq!(version_at_least("git version 2.30.1", 2, 38), Some(false));
        assert_eq!(
            version_at_least("git version 3.0.0.windows.1", 2, 38),
            Some(true)
        );
        assert_eq!(version_at_least("nonsense", 2, 38), None);
    }

    #[test]
    fn protected_patterns_match_names_only() {
        let set = protected_set(&["dev".into(), "release/*".into(), "qa*".into()]).unwrap();
        assert!(set.is_match("dev"));
        assert!(set.is_match("release/1.0"));
        assert!(set.is_match("qa-two"));
        assert!(!set.is_match("feat"));
        assert!(!set.is_match("devx"));
        assert!(protected_set(&["[".into()]).unwrap_err().exit_code() == 1);
    }

    #[test]
    fn block_with_problems_and_counts() {
        let scan = Scan {
            fetch_failed: true,
            local: vec![Branch::new(
                "feat".into(),
                "x".into(),
                Some(Kept::CheckedOut),
            )],
            ..Scan::default()
        };
        assert_eq!(
            render("alpha", &scan, "  ", "main", true, Counting::All),
            "  alpha (1)\n    Could not fetch origin in alpha\n    local (1)\n      - feat (checked out, kept)\n"
        );
        // when deleting, a kept branch is listed but not counted
        assert_eq!(
            render("alpha", &scan, "  ", "main", false, Counting::Deletable),
            "  alpha\n    local\n      - feat (checked out, kept)\n"
        );
        let only_problem = Scan {
            nobase: true,
            ..Scan::default()
        };
        assert_eq!(
            render("beta", &only_problem, "", "main", true, Counting::All),
            "beta\n  Neither origin/main nor main exists in beta. skipping...\n"
        );
    }
}
