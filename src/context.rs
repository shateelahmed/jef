//! What a command gets to work with: the global options, the loaded configuration, and the
//! resolved workspace (target directory and repositories).

use std::cell::Cell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::cli::GlobalArgs;
use crate::config::{self, Config};
use crate::error::Result;
use crate::parallel::Parallel;
use crate::repos::{self, Repo};

/// The working time of a run. The clock is restarted after waiting for the user, so time
/// spent at a prompt is not counted in the summary line.
#[derive(Debug, Clone)]
struct Clock {
    started_at: Cell<Instant>,
}

impl Clock {
    fn new() -> Self {
        Self {
            started_at: Cell::new(Instant::now()),
        }
    }

    fn elapsed(&self) -> Duration {
        self.started_at.get().elapsed()
    }

    /// Run `f`, then restart the clock so the time it took is left out of the summary.
    fn after<T>(&self, f: impl FnOnce() -> T) -> T {
        let value = f();
        self.started_at.set(Instant::now());
        value
    }
}

/// The global options and configuration of one run.
#[derive(Debug, Clone)]
pub struct Context {
    pub global: GlobalArgs,
    pub config: Config,
    pub config_path: PathBuf,
    /// `-j` when given, else the command's default.
    pub jobs: usize,
    /// The run's working time, for the summary line.
    clock: Clock,
}

/// The target directory and its repositories.
#[derive(Debug, Clone)]
pub struct Workspace {
    /// The target directory.
    pub target: PathBuf,
    /// The repositories the command works on (narrowed by `-m`), in order.
    pub repos: Vec<Repo>,
    /// Every repository of the target directory except `skip_dirs` (ignores `-m`).
    pub known: Vec<Repo>,
}

impl Context {
    /// Load the configuration file (exit 1 when it is invalid).
    pub fn load(global: &GlobalArgs, default_jobs: usize) -> Result<Context> {
        // Start the clock before reading the config, so the summary covers the whole run.
        let clock = Clock::new();
        let config_path = config::config_path();
        let config = Config::load(&config_path)?;
        Ok(Context {
            global: global.clone(),
            config,
            config_path,
            jobs: global.jobs.unwrap_or(default_jobs).max(1),
            clock,
        })
    }

    /// The target directory (exit 1 when unset or not a directory).
    pub fn target_dir(&self) -> Result<PathBuf> {
        self.config
            .target_dir(self.global.directory.as_deref(), &self.config_path)
    }

    /// Resolve the target directory, discover its repositories and apply `-m` (exit 2 on an
    /// unknown name). Call this before printing anything.
    pub fn workspace(&self) -> Result<Workspace> {
        let target = self.target_dir()?;
        let known = repos::discover(&target, &self.config.skip_dirs)?;
        let repos = repos::filter(known.clone(), &self.global.repo)?;
        Ok(Workspace {
            target,
            repos,
            known,
        })
    }

    /// "all", or the `-m` values as given, for the "Repositories:" banner line.
    pub fn selection_label(&self) -> String {
        repos::selection_label(&self.global.repo)
    }

    /// A runner with this run's number of jobs.
    pub fn parallel(&self) -> Parallel {
        Parallel::new(self.jobs)
    }

    /// How long the run has been working, for the summary line.
    pub fn elapsed(&self) -> Duration {
        self.clock.elapsed()
    }

    /// Run `f` (such as a prompt waiting for the user) and restart the run's clock afterwards,
    /// so the waiting is not counted in the summary line.
    pub fn exclude_wait<T>(&self, f: impl FnOnce() -> T) -> T {
        self.clock.after(f)
    }

    /// Ask the confirmation prompt; the time waiting for the answer is not counted.
    pub fn confirm(&self, question: &str, verb: &str, past: &str, assume_yes: bool) -> Result<()> {
        self.exclude_wait(|| crate::ui::confirm::confirm(question, verb, past, assume_yes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::confirm::confirm_with;

    #[test]
    fn time_waiting_at_a_prompt_is_not_counted() {
        let clock = Clock::new();
        // Pretend the run has already been waiting 30 seconds for an answer.
        clock
            .started_at
            .set(Instant::now() - Duration::from_secs(30));
        let mut out = Vec::new();
        clock
            .after(|| confirm_with("Q?", "v", "p", false, true, &mut "y\n".as_bytes(), &mut out))
            .unwrap();
        assert!(clock.elapsed() < Duration::from_secs(1));
    }
}
