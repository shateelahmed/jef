//! What a command gets to work with: the global options, the loaded configuration, and the
//! resolved workspace (target directory and repositories).

use std::path::PathBuf;

use crate::cli::GlobalArgs;
use crate::config::{self, Config};
use crate::error::Result;
use crate::parallel::Parallel;
use crate::repos::{self, Repo};

/// The global options and configuration of one run.
#[derive(Debug, Clone)]
pub struct Context {
    pub global: GlobalArgs,
    pub config: Config,
    pub config_path: PathBuf,
    /// `-j` when given, else the command's default.
    pub jobs: usize,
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
        let config_path = config::config_path();
        let config = Config::load(&config_path)?;
        Ok(Context {
            global: global.clone(),
            config,
            config_path,
            jobs: global.jobs.unwrap_or(default_jobs).max(1),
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
}
