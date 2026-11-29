//! `jef config path|show|edit|init` (the work is in [`crate::config`]).

use crate::cli::{ConfigArgs, GlobalArgs};
use crate::error::Result;

/// Run `jef config`. It does not need a valid configuration file (except `show`).
pub fn run(global: &GlobalArgs, args: &ConfigArgs) -> Result<()> {
    crate::config::run(global, args)
}
