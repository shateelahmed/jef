//! `jef pr <branch> [base]` (alias `jef mr`): open a pull request (GitHub, with `gh`) or a
//! merge request (GitLab, with `glab`) from `branch` into `base` in every repository.
//!
//! The steps, in order:
//! 1. Look at each repository's origin in parallel: host kind, base, whether origin has the
//!    branch (else whether it is local, to push first).
//! 2. Check that every tool needed is installed and logged in for its host; stop if not.
//! 3. Look for open requests from the branch into the base (in parallel) and skip those.
//! 4. Print the plan, ask whether to push branches that are only local, then ask once for
//!    the request's details (flags answer the questions; `--yes` takes the defaults).
//! 5. `-n` prints the commands and stops. Otherwise confirm, then push and create in
//!    repository order with a progress line, and end with a summary in requests.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, IsTerminal};
use std::time::Duration;

use crate::cli::PrArgs;
use crate::context::Context;
use crate::error::{Error, Result};
use crate::forge::{self, Web};
use crate::forge_cli::{self, Details, Tool};
use crate::git::{check_branch_name, Git};
use crate::origin::{self, Problem};
use crate::out::{self, Out};
use crate::repos::Repo;
use crate::ui::color::{self, GREEN, RED, YELLOW};
use crate::ui::{ask, browser, progress, report};

/// The assignee that means "the user the tool is logged in as".
const ME: &str = "@me";

/// What one repository's lookup found.
enum Plan {
    /// Nothing to do here, and why.
    Skip(String),
    /// The lookup failed, and why.
    Fail(String),
    /// A request can be opened.
    Ready(Target),
}

/// A repository a request will be opened in.
struct Target {
    tool: Tool,
    web: Web,
    base: String,
    /// The branch is only local and has to be pushed first.
    push: bool,
    /// The subject of the branch's latest commit, for the default title.
    subject: Option<String>,
}

/// Run `jef pr`.
pub fn run(ctx: &Context, args: &PrArgs) -> Result<()> {
    let branch = args.branch.as_str();
    check_branch_name(branch)?;
    let base = args
        .base
        .clone()
        .or_else(|| ctx.config.default_branch.clone())
        .filter(|b| !b.is_empty());
    if let Some(base) = &base {
        check_branch_name(base)?;
    }
    let workspace = ctx.workspace()?;
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Branch", branch);
    report::banner(
        "Merging into",
        base.as_deref()
            .unwrap_or("each repository's default branch"),
    );
    report::banner("Dry run", args.dry_run);

    let forges = &ctx.config.forges;
    let mut plans = ctx.parallel().run(&workspace.repos, |repo, _out| {
        plan(repo, branch, base.as_deref(), forges)
    });

    check_tools(&plans)?;

    // open requests from the branch into the base
    let found = ctx.parallel().run(&workspace.repos, |repo, _out| {
        let i = index_of(&workspace.repos, repo);
        match &plans[i] {
            Plan::Ready(target) if !target.push => existing(repo, target, branch),
            _ => Ok(None),
        }
    });
    for (plan, found) in plans.iter_mut().zip(found) {
        let Plan::Ready(target) = plan else { continue };
        let request = target.tool.request();
        match found {
            Ok(Some(url)) => *plan = Plan::Skip(format!("a {request} is already open: {url}")),
            Ok(None) => {}
            Err(e) => *plan = Plan::Fail(format!("Could not check for an open {request}: {e}")),
        }
    }

    // the plan
    for (repo, plan) in workspace.repos.iter().zip(&plans) {
        let mut out = Out::streaming();
        report::repo_header(&mut out, &repo.name);
        match plan {
            Plan::Skip(reason) => out.line(format!("Skipped: {reason}")),
            Plan::Fail(reason) => out.line(reason),
            Plan::Ready(t) if t.push => out.line(format!(
                "Will push {branch} to origin, then open a {} into {}",
                t.tool.request(),
                t.base
            )),
            Plan::Ready(t) => out.line(format!("Will open a {} into {}", t.tool.request(), t.base)),
        }
    }
    // a blank line before the first question (the plan ends with a repository's lines)
    let asked = Cell::new(false);

    // branches only local: push them, or skip those repositories
    let local_only: Vec<&str> = workspace
        .repos
        .iter()
        .zip(&plans)
        .filter(|(_, p)| matches!(p, Plan::Ready(t) if t.push))
        .map(|(r, _)| r.name.as_str())
        .collect();
    let ready = plans.iter().filter(|p| matches!(p, Plan::Ready(_))).count();
    let interactive = !args.yes;
    if interactive && ready > 0 && needs_questions(args, &plans, local_only.len()) {
        require_terminal()?;
    }
    if !local_only.is_empty() {
        let push = if args.push {
            true
        } else if args.yes {
            false
        } else if args.dry_run {
            true
        } else {
            before_question(&asked);
            ctx.exclude_wait(|| {
                ask::yes_no(
                    &format!(
                        "Push {branch} to origin in {} ({})?",
                        repositories(local_only.len()),
                        local_only.join(", ")
                    ),
                    false,
                )
            })?
        };
        if !push {
            for plan in &mut plans {
                if matches!(plan, Plan::Ready(t) if t.push) {
                    *plan = Plan::Skip(format!("{branch} is not on origin (not pushed)"));
                }
            }
        }
    }

    let targets: Vec<(&Repo, &Target)> = workspace
        .repos
        .iter()
        .zip(&plans)
        .filter_map(|(r, p)| match p {
            Plan::Ready(t) => Some((r, t)),
            _ => None,
        })
        .collect();
    let failed_before = plans.iter().filter(|p| matches!(p, Plan::Fail(_))).count();
    let skipped = plans.iter().filter(|p| matches!(p, Plan::Skip(_))).count();
    if targets.is_empty() {
        println!("\nNothing to open.");
        return finish(0, failed_before, skipped, args.dry_run, ctx.elapsed());
    }

    let details = ctx.exclude_wait(|| details(args, &targets, &asked))?;
    let users = assignees(&details, &targets);

    if args.dry_run {
        for (repo, target) in &targets {
            let mut out = Out::streaming();
            report::repo_header(&mut out, &repo.name);
            if target.push {
                out.line(format!(
                    "Would run: {}",
                    forge_cli::display("git", &push_args(branch))
                ));
            }
            match users.get(&(target.tool, target.web.host.clone())) {
                Some(Ok(assignees)) => {
                    let args = forge_cli::create_args(
                        target.tool,
                        &target.web,
                        branch,
                        &target.base,
                        &details,
                        assignees,
                    );
                    out.line(format!(
                        "Would run: {}",
                        forge_cli::display(target.tool.name(), &args)
                    ));
                    if target.tool == Tool::Gh && details.auto_merge {
                        out.line(format!(
                            "Would run: {}",
                            forge_cli::display(
                                "gh",
                                &forge_cli::auto_merge_args(&target.web, "<new pull request>")
                            )
                        ));
                    }
                }
                Some(Err(e)) => out.line(e),
                None => {}
            }
        }
        return finish(targets.len(), failed_before, skipped, true, ctx.elapsed());
    }

    if !asked.get() {
        println!();
    }
    ctx.confirm(
        &format!("Open {}?", requests(&targets)),
        "open them",
        "pushed or opened",
        args.yes,
    )?;

    let _progress = progress::start_counting(targets.len(), "requests created");
    let (mut created, mut failed) = (0, failed_before);
    for (repo, target) in &targets {
        let mut out = Out::streaming();
        report::repo_header(&mut out, &repo.name);
        progress::working(&repo.name);
        let ok = open_request(
            repo,
            target,
            branch,
            &details,
            users.get(&(target.tool, target.web.host.clone())),
            args.open,
            &mut out,
        );
        progress::idle(&repo.name);
        progress::step(1, usize::from(ok));
        if ok {
            created += 1;
        } else {
            failed += 1;
        }
    }
    drop(_progress);
    finish(created, failed, skipped, false, ctx.elapsed())
}

/// Look at one repository's origin.
fn plan(repo: &Repo, branch: &str, base: Option<&str>, forges: &BTreeMap<String, String>) -> Plan {
    let git = Git::new(&repo.path);
    let found = match origin::lookup(&git, branch, base, forges) {
        Ok(found) => found,
        Err(Problem::Skip(reason)) => return Plan::Skip(reason),
        Err(Problem::Fail(reason)) => return Plan::Fail(reason),
    };
    let Some(base) = found.base.clone() else {
        return Plan::Skip("origin has no default branch (no HEAD, main or master)".to_string());
    };
    if base == branch {
        return Plan::Skip(format!("{branch} is the branch it would be merged into"));
    }
    if !found.has(&base) {
        return Plan::Skip(format!("{base} is not on origin"));
    }
    let Some(tool) = Tool::for_kind(found.kind) else {
        return Plan::Skip(format!(
            "jef can't open requests on Bitbucket; compare at {}",
            forge::compare_url(&found.web, found.kind, branch, &base)
        ));
    };
    let local = git.local_branch_exists(branch);
    let on_origin = found.has(branch);
    if !on_origin && !local {
        return Plan::Skip(format!("{branch} is neither on origin nor local"));
    }
    let tip = if local {
        format!("refs/heads/{branch}")
    } else {
        format!("refs/remotes/origin/{branch}")
    };
    let subject = git
        .stdout(["log", "-1", "--format=%s", tip.as_str()])
        .filter(|s| !s.is_empty());
    Plan::Ready(Target {
        tool,
        web: found.web,
        base,
        push: !on_origin,
        subject,
    })
}

fn index_of(repos: &[Repo], repo: &Repo) -> usize {
    repos
        .iter()
        .position(|r| std::ptr::eq(r, repo))
        .expect("the repository is one of the list")
}

/// Stop (exit 1) when a tool that is needed is missing or not logged in, saying what to do.
fn check_tools(plans: &[Plan]) -> Result<()> {
    let needed: BTreeSet<(Tool, &str)> = plans
        .iter()
        .filter_map(|p| match p {
            Plan::Ready(t) => Some((t.tool, t.web.host.as_str())),
            _ => None,
        })
        .collect();
    let tools: BTreeSet<Tool> = needed.iter().map(|(tool, _)| *tool).collect();
    let mut problems = Vec::new();
    let mut missing = BTreeSet::new();
    for tool in tools {
        if !tool.installed() {
            problems.push(format!(
                "{} is not installed. Install it: {}",
                tool.name(),
                tool.install_hint()
            ));
            missing.insert(tool);
        }
    }
    for (tool, host) in &needed {
        if !missing.contains(tool) && !tool.logged_in(host) {
            problems.push(format!(
                "{} is not logged in to {host}. Log in: {}",
                tool.name(),
                tool.login_hint(host)
            ));
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(Error::config(format!(
        "\n{}\nNothing was pushed or opened.",
        problems.join("\n")
    )))
}

/// The open request from `branch` into the target's base, if there is one.
fn existing(
    repo: &Repo,
    target: &Target,
    branch: &str,
) -> std::result::Result<Option<String>, String> {
    let args = forge_cli::list_args(target.tool, &target.web, branch, &target.base);
    let output = target
        .tool
        .command(&args, &repo.path)
        .output()
        .map_err(|e| format!("could not start {}: {e}", target.tool.name()))?;
    if !output.status.success() {
        return Err(first_line(&String::from_utf8_lossy(&output.stderr)));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(forge_cli::existing_url(target.tool, &target.web, &stdout))
}

/// True when anything is left to ask (so a terminal is needed).
fn needs_questions(args: &PrArgs, plans: &[Plan], local_only: usize) -> bool {
    let has = |tool| {
        plans
            .iter()
            .any(|p| matches!(p, Plan::Ready(t) if t.tool == tool))
    };
    (local_only > 0 && !args.push && !args.dry_run)
        || args.title.is_none()
        || args.body.is_none()
        || args.reviewer.is_none()
        || args.assignee.is_none()
        || args.draft.is_none()
        || args.label.is_none()
        || (has(Tool::Glab) && (args.squash.is_none() || args.delete_branch.is_none()))
        || (has(Tool::Gh) && args.auto_merge.is_none())
        || !args.dry_run
}

fn require_terminal() -> Result<()> {
    if io::stdin().is_terminal() {
        return Ok(());
    }
    Err(Error::NoTerminal(
        "Not running in a terminal. Re-run with --yes (and --title) to open the requests. \
         Nothing was pushed or opened."
            .to_string(),
    ))
}

/// Print the blank line that separates the plan from the questions, before the first one.
fn before_question(asked: &Cell<bool>) {
    if !asked.replace(true) {
        println!();
    }
}

/// The request's details: from the flags, else asked, else (with `--yes`) the defaults.
/// `asked` is set when a question is asked.
fn details(args: &PrArgs, targets: &[(&Repo, &Target)], asked: &Cell<bool>) -> Result<Details> {
    let ask = !args.yes;
    let has = |tool| targets.iter().any(|(_, t)| t.tool == tool);
    let default_title = targets
        .iter()
        .find_map(|(_, t)| t.subject.clone())
        .unwrap_or_default();

    let title = match &args.title {
        Some(title) => title.trim().to_string(),
        None if ask => loop {
            before_question(asked);
            let title = ask::text("Title", &default_title)?;
            if !title.is_empty() {
                break title;
            }
        },
        None => default_title,
    };
    if title.is_empty() {
        return Err(Error::usage(
            "a title is needed: pass --title (the branch has no commit subject to use)",
        ));
    }
    let text = |flag: &Option<String>, question: &str| -> Result<String> {
        match flag {
            Some(value) => Ok(value.clone()),
            None if ask => {
                before_question(asked);
                ask::text(question, "")
            }
            None => Ok(String::new()),
        }
    };
    let yes_no = |flag: Option<bool>, question: &str, default: bool| -> Result<bool> {
        match flag {
            Some(value) => Ok(value),
            None if ask => {
                before_question(asked);
                ask::yes_no(question, default)
            }
            None => Ok(default),
        }
    };

    let body = text(&args.body, "Description (optional)")?;
    let reviewers = list(&text(
        &args.reviewer,
        "Reviewers, comma-separated (optional)",
    )?);
    let assignee = text(
        &args.assignee,
        "Assignees, comma-separated (Enter for yourself, 'none' for nobody)",
    )?;
    let assignees = match assignee.trim() {
        "" => vec![ME.to_string()],
        a if a.eq_ignore_ascii_case("none") => Vec::new(),
        a => list(a),
    };
    let draft = yes_no(args.draft, "Open as drafts?", false)?;
    let labels = list(&text(&args.label, "Labels, comma-separated (optional)")?);
    let (squash, delete_branch) = if has(Tool::Glab) {
        (
            yes_no(args.squash, "GitLab: squash commits when merging?", true)?,
            yes_no(
                args.delete_branch,
                "GitLab: delete the source branch when merging?",
                true,
            )?,
        )
    } else {
        (true, true)
    };
    let auto_merge = if has(Tool::Gh) {
        yes_no(
            args.auto_merge,
            "GitHub: turn on auto-merge (squash, delete the branch)? \
             It merges by itself once approvals and checks pass",
            false,
        )?
    } else {
        false
    };
    let details = Details {
        title,
        body,
        reviewers,
        assignees,
        draft,
        labels,
        squash,
        delete_branch,
        auto_merge,
    };
    Ok(details)
}

/// Comma-separated names, trimmed, empty ones dropped.
fn list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// The assignees each (tool, host) takes: `@me` stays for gh; glab gets the logged-in
/// username (one `glab api user` per host), or an error for that host.
fn assignees(
    details: &Details,
    targets: &[(&Repo, &Target)],
) -> BTreeMap<(Tool, String), std::result::Result<Vec<String>, String>> {
    let mut map = BTreeMap::new();
    for (repo, target) in targets {
        let key = (target.tool, target.web.host.clone());
        if map.contains_key(&key) {
            continue;
        }
        let resolved = if target.tool == Tool::Glab && details.assignees.iter().any(|a| a == ME) {
            glab_username(repo, &target.web.host).map(|me| {
                details
                    .assignees
                    .iter()
                    .map(|a| if a == ME { me.clone() } else { a.clone() })
                    .collect()
            })
        } else {
            Ok(details.assignees.clone())
        };
        map.insert(key, resolved);
    }
    map
}

fn glab_username(repo: &Repo, host: &str) -> std::result::Result<String, String> {
    let output = Tool::Glab
        .command(&forge_cli::glab_user_args(host), &repo.path)
        .output()
        .map_err(|e| format!("could not start glab: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    match forge_cli::json_field(&stdout, "username") {
        Some(name) if output.status.success() && !name.is_empty() => Ok(name),
        _ => Err(format!(
            "Could not find your GitLab username on {host} to assign the merge request: {}",
            first_line(&String::from_utf8_lossy(&output.stderr))
        )),
    }
}

fn push_args(branch: &str) -> Vec<String> {
    ["push", "-u", "origin", branch]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// Push if needed, create the request, then auto-merge and open it as asked. True when the
/// request was created.
fn open_request(
    repo: &Repo,
    target: &Target,
    branch: &str,
    details: &Details,
    users: Option<&std::result::Result<Vec<String>, String>>,
    open: bool,
    out: &mut Out,
) -> bool {
    let assignees = match users {
        Some(Ok(assignees)) => assignees,
        Some(Err(e)) => {
            out.line(e);
            return false;
        }
        None => &details.assignees,
    };
    if target.push {
        let git = Git::new(&repo.path);
        match git.output_combined(push_args(branch)) {
            Ok((true, _)) => out.line(format!("Pushed {branch} to origin")),
            Ok((false, text)) => {
                out.line(format!("Could not push {branch}:"));
                indent(out, &text);
                return false;
            }
            Err(e) => {
                out.line(format!("Could not push {branch}: {e}"));
                return false;
            }
        }
    }

    let tool = target.tool;
    let args = forge_cli::create_args(tool, &target.web, branch, &target.base, details, assignees);
    let (ok, text) = match out::capture(&mut tool.command(&args, &repo.path)) {
        Ok((status, text)) => (status.success(), text),
        Err(e) => (false, format!("could not start {}: {e}", tool.name())),
    };
    if !ok {
        out.line(format!("Could not open the {}:", tool.request()));
        indent(out, &text);
        return false;
    }
    let Some(url) = forge_cli::created_url(&text) else {
        out.line(format!("Opened the {}", tool.request()));
        return true;
    };
    out.line(format!("Opened {url}"));

    if tool == Tool::Gh && details.auto_merge {
        let args = forge_cli::auto_merge_args(&target.web, &url);
        match out::capture(&mut tool.command(&args, &repo.path)) {
            Ok((status, _)) if status.success() => out.line(
                "Auto-merge is on: squash and delete the branch once approvals and checks pass",
            ),
            Ok((_, text)) => out.line(color::paint(
                YELLOW,
                format!(
                    "Warning: auto-merge was not turned on: {}",
                    first_line(&text)
                ),
            )),
            Err(e) => out.line(color::paint(
                YELLOW,
                format!("Warning: auto-merge was not turned on: could not start gh: {e}"),
            )),
        }
    }
    if open {
        if let Err(e) = browser::open(&url) {
            out.line(color::paint(
                YELLOW,
                format!("Warning: could not open {url}: {e}"),
            ));
        }
    }
    true
}

fn indent(out: &mut Out, text: &str) {
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        out.line(format!("  {line}"));
    }
}

fn first_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("no details")
        .to_string()
}

/// "1 repository" / "N repositories".
fn repositories(n: usize) -> String {
    if n == 1 {
        "1 repository".to_string()
    } else {
        format!("{n} repositories")
    }
}

/// "2 pull requests", "1 merge request", "3 pull/merge requests".
fn requests(targets: &[(&Repo, &Target)]) -> String {
    let tools: BTreeSet<Tool> = targets.iter().map(|(_, t)| t.tool).collect();
    let noun = match tools.iter().collect::<Vec<_>>()[..] {
        [Tool::Gh] => "pull request",
        [Tool::Glab] => "merge request",
        _ => "pull/merge request",
    };
    let n = targets.len();
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

/// "Summary: N created, F failed, S skipped" ("to create" with `-n`); exit 3 when any failed.
fn finish(
    created: usize,
    failed: usize,
    skipped: usize,
    dry_run: bool,
    elapsed: Duration,
) -> Result<()> {
    let created = if dry_run {
        format!("{created} to create")
    } else {
        format!("{created} created")
    };
    let failed_text = format!("{failed} failed");
    println!(
        "\nSummary: {}, {}, {} in {}",
        color::paint(GREEN, created),
        if failed > 0 {
            color::paint(RED, failed_text)
        } else {
            failed_text
        },
        color::paint(YELLOW, format!("{skipped} skipped")),
        report::format_duration(elapsed),
    );
    if failed > 0 {
        return Err(Error::RepoFailures(failed));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comma_lists() {
        assert_eq!(list(" ana, ,bo ,"), ["ana", "bo"]);
        assert!(list("").is_empty());
    }

    #[test]
    fn counted_nouns() {
        assert_eq!(repositories(1), "1 repository");
        assert_eq!(repositories(3), "3 repositories");
    }
}
