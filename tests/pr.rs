//! `jef pr <branch> [base]` (alias `jef mr`): the branch-pull-request spec scenarios.
//!
//! `gh` and `glab` are replaced through `JEF_GH` / `JEF_GLAB` by a shell script that records
//! every call in a log (one line per call, each argument in brackets) and answers like the
//! real tool. Its behaviour is steered by environment variables:
//! `FAKE_AUTH_FAIL=1` (not logged in), `FAKE_EXISTING=<text>` (an open request exists where
//! the `--repo` argument contains the text), `FAKE_FAIL=<text>` (creating fails there) and
//! `FAKE_MERGE_FAIL=1` (auto-merge refused).

mod common;

use common::Fixture;

#[test]
fn invalid_branch_name_is_a_usage_error() {
    let f = Fixture::new();
    f.jef(&["pr", "", "-n", "-y"]).assert().code(2);
}

#[cfg(unix)]
mod with_fake_tools {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::common::{self, stderr_of, stdout_of, Fixture};

    const FAKE: &str = r#"#!/bin/sh
tool=$(basename "$0")
{ printf '%s' "$tool"; for a in "$@"; do printf ' [%s]' "$a"; done; echo; } >> "$FAKE_LOG"
repo=""; prev=""
for a in "$@"; do
  if [ "$prev" = "--repo" ]; then repo="$a"; fi
  prev="$a"
done
case "$1 $2" in
  "--version "*) exit 0 ;;
  "auth status") [ "${FAKE_AUTH_FAIL:-}" = 1 ] && exit 1; exit 0 ;;
  "api user") echo '{"id": 5, "username": "me-user"}'; exit 0 ;;
  "pr list")
    case "$repo" in *"${FAKE_EXISTING:-@none@}"*) echo "https://github.com/acme/x/pull/9" ;; esac
    exit 0 ;;
  "mr list")
    case "$repo" in *"${FAKE_EXISTING:-@none@}"*) echo '[{"id": 1, "iid": 9}]' ;; *) echo '[]' ;; esac
    exit 0 ;;
  "pr create"|"mr create")
    case "$repo" in *"${FAKE_FAIL:-@none@}"*) echo "boom: could not create" >&2; exit 1 ;; esac
    echo "https://new.example/$repo/1"
    exit 0 ;;
  "pr merge")
    if [ "${FAKE_MERGE_FAIL:-}" = 1 ]; then echo "auto-merge is not allowed" >&2; exit 1; fi
    exit 0 ;;
esac
exit 0
"#;

    /// A fixture whose repositories' origins look like web hosts (git still reaches the local
    /// bare origins through url.<origin>.insteadOf), with fake tools and a call log.
    struct Setup {
        f: Fixture,
        bin: PathBuf,
        log: PathBuf,
    }

    impl Setup {
        /// alpha on GitHub, beta on a GitLab named in `[forges]`, gamma on GitHub.
        fn new() -> Self {
            let f = Fixture::new();
            f.write_config(&format!(
                "target_dir = {}\nskip_dirs = [\"skipme\"]\ndefault_branch = \"main\"\n\
                 [forges]\n\"git.example.com\" = \"gitlab\"\n",
                common::toml_string(&f.ws)
            ));
            web_origin(&f, "alpha", "https://github.com/acme/alpha.git");
            web_origin(&f, "beta", "git@git.example.com:team/beta.git");
            web_origin(&f, "gamma", "https://github.com/acme/gamma.git");
            let bin = f.root.join("fakebin");
            fs::create_dir(&bin).unwrap();
            for tool in ["gh", "glab"] {
                let path = bin.join(tool);
                fs::write(&path, FAKE).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            }
            let log = f.root.join("calls.log");
            fs::write(&log, "").unwrap();
            Setup { f, bin, log }
        }

        fn push(&self, repo: &str, branch: &str) {
            self.f.add_local_branch(repo, branch);
            self.f.git_in(repo, &["push", "-q", "origin", branch]);
        }

        fn jef(&self, args: &[&str]) -> assert_cmd::Command {
            let mut cmd = self.f.jef(args);
            cmd.env("JEF_GH", self.bin.join("gh"))
                .env("JEF_GLAB", self.bin.join("glab"))
                .env("FAKE_LOG", &self.log);
            cmd
        }

        fn calls(&self) -> String {
            fs::read_to_string(&self.log).unwrap()
        }

        /// The logged calls that create something.
        fn creates(&self) -> Vec<String> {
            self.calls()
                .lines()
                .filter(|l| l.contains("[create]") || l.contains("[merge]"))
                .map(str::to_string)
                .collect()
        }
    }

    fn web_origin(f: &Fixture, repo: &str, url: &str) {
        let origin = f.origin(repo);
        let key = format!("url.{}.insteadOf", origin.to_str().unwrap());
        f.git_in(repo, &["config", key.as_str(), url]);
        f.git_in(repo, &["remote", "set-url", "origin", url]);
    }

    #[test]
    fn opens_requests_on_both_hosts() {
        let s = Setup::new();
        s.push("alpha", "feature");
        s.push("beta", "feature");
        let out = s
            .jef(&["pr", "feature", "main", "-y", "--title", "Add login"])
            .output()
            .unwrap();
        let stdout = stdout_of(&out);
        assert_eq!(out.status.code(), Some(0), "{stdout}{}", stderr_of(&out));
        assert!(
            stdout.contains("Working directory alpha\nWill open a pull request into main"),
            "{stdout}"
        );
        assert!(stdout.contains("Working directory beta\nWill open a merge request into main"));
        assert!(stdout
            .contains("Working directory gamma\nSkipped: feature is neither on origin nor local"));
        assert!(stdout.contains("Opened https://new.example/github.com/acme/alpha/1"));
        assert!(stdout.contains("Opened https://new.example/https://git.example.com/team/beta/1"));
        assert!(
            stdout.contains("Summary: 2 created, 0 failed, 1 skipped in "),
            "{stdout}"
        );

        let creates = s.creates();
        assert_eq!(creates.len(), 2, "{creates:?}");
        assert_eq!(
            creates[0],
            "gh [pr] [create] [--repo] [github.com/acme/alpha] [--head] [feature] [--base] [main] \
             [--title] [Add login] [--body] [] [--assignee] [@me]"
        );
        assert_eq!(
            creates[1],
            "glab [mr] [create] [--repo] [https://git.example.com/team/beta] [--source-branch] \
             [feature] [--target-branch] [main] [--title] [Add login] [--description] [] [--yes] \
             [--assignee] [me-user] [--squash-before-merge=true] [--remove-source-branch=true]"
        );
    }

    #[test]
    fn mr_is_an_alias_and_the_title_defaults_to_the_commit_subject() {
        let s = Setup::new();
        s.f.commit_on("alpha", "feature", "login.txt");
        s.f.git_in("alpha", &["push", "-q", "origin", "feature"]);
        let out = s
            .jef(&["mr", "feature", "-y", "-m", "alpha"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", stdout_of(&out));
        assert!(
            s.creates()[0].contains("[--title] [login.txt on feature]"),
            "{:?}",
            s.creates()
        );
    }

    #[test]
    fn an_open_request_is_skipped_with_its_url() {
        let s = Setup::new();
        s.push("alpha", "feature");
        s.push("beta", "feature");
        let out = s
            .jef(&["pr", "feature", "-y", "--title", "t"])
            .env("FAKE_EXISTING", "beta")
            .output()
            .unwrap();
        let stdout = stdout_of(&out);
        assert!(
            stdout.contains(
                "Skipped: a merge request is already open: \
                 https://git.example.com/team/beta/-/merge_requests/9"
            ),
            "{stdout}"
        );
        assert!(stdout.contains("Summary: 1 created, 0 failed, 2 skipped"));
        assert_eq!(s.creates().len(), 1);
    }

    #[test]
    fn a_missing_tool_stops_before_anything() {
        let s = Setup::new();
        s.push("alpha", "feature");
        s.push("beta", "feature");
        let out = s
            .jef(&["pr", "feature", "-y", "--title", "t"])
            .env("JEF_GLAB", s.f.root.join("no-such-glab"))
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        let stderr = stderr_of(&out);
        assert!(
            stderr.contains("glab is not installed. Install it: "),
            "{stderr}"
        );
        assert!(stderr.contains("Nothing was pushed or opened."));
        assert!(s.creates().is_empty());
    }

    #[test]
    fn a_tool_not_logged_in_says_how_to_log_in() {
        let s = Setup::new();
        s.push("alpha", "feature");
        let out = s
            .jef(&["pr", "feature", "-y", "--title", "t"])
            .env("FAKE_AUTH_FAIL", "1")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(stderr_of(&out).contains(
            "gh is not logged in to github.com. Log in: gh auth login --hostname github.com"
        ));
        assert!(s.creates().is_empty());
    }

    #[test]
    fn a_local_branch_is_pushed_with_push() {
        let s = Setup::new();
        s.f.add_local_branch("alpha", "feature");
        let out = s
            .jef(&[
                "pr", "feature", "-y", "--push", "--title", "t", "-m", "alpha",
            ])
            .output()
            .unwrap();
        let stdout = stdout_of(&out);
        assert_eq!(out.status.code(), Some(0), "{stdout}");
        assert!(stdout.contains("Will push feature to origin, then open a pull request into main"));
        assert!(
            stdout.contains("Pushed feature to origin\nOpened "),
            "{stdout}"
        );
        let remote =
            s.f.git(&s.f.origin("alpha"), &["branch", "--list", "feature"]);
        assert!(remote.contains("feature"));
    }

    #[test]
    fn a_local_branch_is_not_pushed_with_yes_alone() {
        let s = Setup::new();
        s.f.add_local_branch("alpha", "feature");
        let out = s
            .jef(&["pr", "feature", "-y", "--title", "t", "-m", "alpha"])
            .output()
            .unwrap();
        let stdout = stdout_of(&out);
        assert!(stdout.contains("Nothing to open."), "{stdout}");
        assert!(stdout.contains("Summary: 0 created, 0 failed, 1 skipped"));
        let remote =
            s.f.git(&s.f.origin("alpha"), &["branch", "--list", "feature"]);
        assert!(remote.is_empty());
        assert!(s.creates().is_empty());
    }

    #[test]
    fn dry_run_prints_the_commands_and_changes_nothing() {
        let s = Setup::new();
        s.push("alpha", "feature");
        s.f.add_local_branch("beta", "feature");
        let out = s
            .jef(&[
                "pr",
                "feature",
                "-n",
                "--push",
                "--title",
                "Fix $HOME; rm -rf /",
                "--body",
                "",
                "--reviewer",
                "ana",
                "--assignee",
                "none",
                "--draft",
                "--label",
                "",
                "--squash=false",
                "--delete-branch",
                "--auto-merge=false",
            ])
            .output()
            .unwrap();
        let stdout = stdout_of(&out);
        assert_eq!(out.status.code(), Some(0), "{stdout}{}", stderr_of(&out));
        assert!(
            stdout.contains(
                "Would run: gh pr create --repo github.com/acme/alpha --head feature --base main \
             --title 'Fix $HOME; rm -rf /' --body '' --reviewer ana --draft"
            ),
            "{stdout}"
        );
        assert!(stdout.contains("Would run: git push -u origin feature"));
        assert!(stdout.contains("'--squash-before-merge=false' '--remove-source-branch=true'"));
        assert!(stdout.contains("Summary: 2 to create, 0 failed, 1 skipped"));
        assert!(s.creates().is_empty());
        let remote =
            s.f.git(&s.f.origin("beta"), &["branch", "--list", "feature"]);
        assert!(remote.is_empty());
    }

    #[test]
    fn a_failed_create_fails_that_repository() {
        let s = Setup::new();
        s.push("alpha", "feature");
        s.push("gamma", "feature");
        let out = s
            .jef(&["pr", "feature", "-y", "--title", "t"])
            .env("FAKE_FAIL", "alpha")
            .output()
            .unwrap();
        let stdout = stdout_of(&out);
        assert_eq!(out.status.code(), Some(3), "{stdout}");
        assert!(stdout.contains("Could not open the pull request:\n  boom: could not create"));
        assert!(stdout.contains("Summary: 1 created, 1 failed, 1 skipped"));
    }

    #[test]
    fn auto_merge_is_turned_on_and_a_refusal_is_a_warning() {
        let s = Setup::new();
        s.push("alpha", "feature");
        let args = [
            "pr",
            "feature",
            "-y",
            "--title",
            "t",
            "--auto-merge",
            "-m",
            "alpha",
        ];
        let out = s.jef(&args).output().unwrap();
        assert!(stdout_of(&out).contains("Auto-merge is on"));
        assert!(s.creates()[1].starts_with(
            "gh [pr] [merge] [https://new.example/github.com/acme/alpha/1] [--repo] \
             [github.com/acme/alpha] [--auto] [--squash] [--delete-branch]"
        ));

        let s = Setup::new();
        s.push("alpha", "feature");
        let out = s.jef(&args).env("FAKE_MERGE_FAIL", "1").output().unwrap();
        let stdout = stdout_of(&out);
        assert_eq!(out.status.code(), Some(0), "{stdout}");
        assert!(stdout.contains("Warning: auto-merge was not turned on: auto-merge is not allowed"));
        assert!(stdout.contains("Summary: 1 created, 0 failed, 0 skipped"));
    }

    #[test]
    fn bitbucket_is_skipped_with_the_compare_url() {
        let s = Setup::new();
        web_origin(&s.f, "alpha", "git@bitbucket.org:team/alpha.git");
        s.push("alpha", "feature");
        let out = s
            .jef(&["pr", "feature", "-y", "--title", "t", "-m", "alpha"])
            .output()
            .unwrap();
        assert!(stdout_of(&out).contains(
            "Skipped: jef can't open requests on Bitbucket; compare at \
             https://bitbucket.org/team/alpha/branches/compare/feature%0Dmain"
        ));
    }

    #[test]
    fn questions_need_a_terminal_without_yes() {
        let s = Setup::new();
        s.push("alpha", "feature");
        let out = s.jef(&["pr", "feature"]).output().unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(stdout_of(&out).contains("Not running in a terminal"));
        assert!(s.creates().is_empty());
    }

    #[test]
    fn parallel_output_matches_serial() {
        let s = Setup::new();
        s.push("alpha", "feature");
        s.push("beta", "feature");
        let run = |jobs: &str| {
            stdout_of(
                &s.jef(&["pr", "feature", "-n", "-y", "--title", "t", "-j", jobs])
                    .output()
                    .unwrap(),
            )
        };
        assert_eq!(run("1"), run("4"));
    }
}
