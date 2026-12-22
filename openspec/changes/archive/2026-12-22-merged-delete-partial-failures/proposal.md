## Why

`jef merged -D` deletes a repository's remote branches with one `git push --delete`. A server that refuses one of them (GitLab refusing a protected branch, a pre-receive hook) rejects the whole push, so none of the other branches are deleted. The counts also include branches that were kept or could not be deleted, which overstates what happened.

## What Changes

- When the batch push leaves branches on origin, each one is retried with its own leased `git push --delete`, so every branch the server allows is deleted. git's error output is shown under the branch it belongs to.
- In the `--delete` plan, the dry run and the deletion result, the `Total` line, the repository count and the `local`/`remote` counts include only the branches that will be deleted (plan, dry run) or were deleted (result). Kept, changed and undeletable branches are still listed with their notes. The plain listing is unchanged.

## Impact

- Specs: `branch-merged`.
- Files: `src/commands/merged.rs`, `src/ui/tree.rs`, `tests/merged.rs`.
