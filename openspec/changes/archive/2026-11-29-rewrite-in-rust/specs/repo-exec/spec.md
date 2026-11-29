## MODIFIED Requirements

### Requirement: Shell string or argument list
With exactly one argument, `jef exec` SHALL run it with `sh -c "<argument>"` on Unix and `cmd /C "<argument>"` on Windows, so pipes, `&&`, `;`, redirects, quotes and variables work. With two or more arguments it SHALL run them as the command and its arguments exactly as given, with no shell. Each command SHALL run with the repository as its working directory, `JEF_REPO` set to the repository's directory name, and stdin from the null device.

#### Scenario: Shell string
- **WHEN** `jef exec 'git log --oneline | wc -l'` is run
- **THEN** each repository prints its commit count

#### Scenario: Arguments kept as given
- **WHEN** `jef exec git log -1 --format='%h %s'` is run
- **THEN** git receives `--format=%h %s` as one argument and prints the short hash and subject

#### Scenario: Repository name in the environment
- **WHEN** `jef exec 'echo "$JEF_REPO"'` is run
- **THEN** each repository prints its own directory name

### Requirement: Command options are not jef options
For `jef exec` the command is the trailing argument list: option parsing stops at the first word that is not a jef option or the value of one, and from there on every word, including `-h`, `--help`, `-n`, `-1` and `--dry-run`, is part of the command. The jef options of exec (`-m`, `-d`, `-j`, `-b`, `-n`, `--no-color`) SHALL be given before the command words. A leading `--` is dropped. Other commands SHALL parse options as before.

#### Scenario: Command flags passed through
- **WHEN** `jef exec -m alpha git log -1 --dry-run` is run
- **THEN** only `alpha` runs `git log -1 --dry-run` and jef's dry run is not turned on

#### Scenario: Help flag inside the command
- **WHEN** `jef exec grep -h foo README.md` is run
- **THEN** jef's usage is not printed and `grep -h foo README.md` runs in each repository

#### Scenario: Double dash
- **WHEN** `jef exec -- -weird-command` is run
- **THEN** `-weird-command` is the command, not an unknown jef option

### Requirement: Exec parallel jobs
The global `-j`/`--jobs N` option, given before the command, SHALL run up to N repositories at once. It defaults to 1, which streams output as it comes. With N above 1 each repository's output SHALL be kept and printed in the usual repository order once it has finished, with the same headers, failure lines, summary and exit status as a sequential run.

#### Scenario: Parallel run
- **WHEN** `jef exec -j 4 'echo "$JEF_REPO"'` is run over 3 repositories
- **THEN** the output is identical to that of `jef exec -j 1 'echo "$JEF_REPO"'`, with the repositories in order and each printing its own name
