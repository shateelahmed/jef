# Contributing to jef

Thanks for wanting to help! jef is small enough that one person can understand all of it, and contributions of every size are welcome: a typo fix, a bug report with good steps to reproduce, a new command.

## Before you start

- **Questions and ideas:** start a thread in [Discussions](https://github.com/shateelahmed/jef/discussions). It's the easiest place to check whether an idea fits before you write code.
- **Bugs:** open an [issue](https://github.com/shateelahmed/jef/issues/new/choose) with the bug form. The jef version, your OS and the exact command help a lot.
- **First contribution?** Look for issues labelled [`good first issue`](https://github.com/shateelahmed/jef/labels/good%20first%20issue). Comment on one to say you're taking it, so nobody duplicates the work.

## Setting up

You need a current stable Rust toolchain ([rustup](https://rustup.rs)) and git.

```sh
git clone https://github.com/shateelahmed/jef
cd jef
cargo build
cargo test
```

The tests create throwaway repositories in a temporary directory; they never touch your own. To try your build on a real project, run it read-only first: `cargo run -- status` or `cargo run -- find <branch>`.

## Making a change

1. **Behaviour changes go through [OpenSpec](https://github.com/Fission-AI/OpenSpec).** New features, new or changed flags, and bug fixes that change what users see start as a change under `openspec/changes/` (a proposal, tasks and spec deltas). The current behaviour is specified in `openspec/specs/`. Typos, docs and refactors that don't change behaviour don't need one. If you're unsure, ask in the issue.
2. **Write the code and its tests.** Integration tests live in `tests/`, one file per command, and share the fixture in `tests/common/mod.rs`.
3. **Run the checks** that CI runs:
   ```sh
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   openspec validate --specs --strict
   ```
4. **Keep it portable.** jef runs on macOS, Linux and Windows, and CI tests all three. Run git with an argument list, never through a shell, and keep Unix-only code behind `#[cfg(unix)]`.
5. **Update the docs.** If users would notice the change, update the README and add a line to `CHANGELOG.md`.

## Commits and pull requests

- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org), without a scope: `feat: ...`, `fix: ...`, `docs: ...`, `test: ...`, `chore: ...`. Mark breaking changes with `!` and a `BREAKING CHANGE:` footer.
- Keep a pull request to one change. Small pull requests get reviewed faster.
- The pull request template has a short checklist; tick what applies.

## Code of conduct

Be kind and assume good intent. Critique code, not people. The maintainer may remove comments or contributions that don't meet that bar.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
