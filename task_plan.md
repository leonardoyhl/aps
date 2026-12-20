# Implementation plan

Optimize the Rust `aps` CLI according to the requested changes.

1. [x] Move config persistence to `~/.aps/` and migrate existing platform-config data.
2. [x] Mark the active provider in provider listings.
3. [x] Replace session selection with keyboard TUI and cycling filters.
4. [x] Replace provider/alias add prompts with keyboard TUI forms.
5. [x] Update documentation and run formatting/compile checks.
6. [x] Align the resume picker with Codex: horizontal filter options, searchable sessions, and time/name/path columns.

## Errors encountered

| Error | Attempt | Resolution |
|---|---|---|
| Cargo attempted a stale proxy port | 1 | Use the current `HTTPS_PROXY` value as `CARGO_HTTP_PROXY`. |
| First compile caught tuple-loop and stale resume tuple syntax | 1 | Corrected the form defaults enumeration and removed the leftover tuple call. |
