# Implementation plan

Build the Rust `aps` CLI described in `draft.md`, in the requested order.

1. [x] Provider management: add, list, use, persistence, interactive selection.
2. [x] Session management: discover Codex sessions, filter/select, resume or fork across providers.
3. [x] Alias/persona management: add/list aliases and launch an isolated Codex home with APS commands.
4. [x] Finish: document setup and run formatting/compile checks.

## Errors encountered

| Error | Attempt | Resolution |
|---|---|---|
| Initial `git status` reported no repository | 1 | Follow-up inspection showed `.git` exists but has no commits; continue normally. |
| Cargo initially tried unavailable proxy at `127.0.0.1:7890` and default cache was unwritable | 1 | Used `CARGO_HOME=/tmp/aps-cargo` and configured Cargo to use the session proxy at `127.0.0.1:59730`. |
| First compile caught dialoguer item/reference types and `PathBuf` prompt formatting | 1 | Borrowed the static item arrays and collect the home input as a string before converting to `PathBuf`. |
| `cargo run` without temporary Cargo settings attempted unavailable proxy | 1 | Reran with temporary Cargo home and proxy configured; CLI help checks passed. |
