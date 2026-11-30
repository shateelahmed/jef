## What this changes

<!-- One or two sentences. Link the issue it closes, e.g. "Closes #12". -->

## Checklist

- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass
- [ ] Behaviour changes have an OpenSpec change under `openspec/changes/` and `openspec validate --specs --strict` passes
- [ ] Tests cover the change
- [ ] README and `CHANGELOG.md` are updated if users would notice the change
- [ ] Commit messages follow Conventional Commits (`feat: ...`, `fix: ...`, no scope)
