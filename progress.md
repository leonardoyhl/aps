# Progress

- APS config path is `~/.aps/config.json`; removed old-directory fallback and migration.
- Provider list now marks the active provider with `*`.
- Added crossterm keyboard TUI for session selection and filter cycling.
- Replaced provider and alias add prompts with editable keyboard forms; API key is masked during entry.
- Updated README with new storage path, migration, and key bindings.
- `cargo check` and `cargo fmt --check` passed.
- Final checks for the optimization pass: `cargo check`, `cargo fmt --check`, and `git diff --check` passed without warnings.

- Updated resume picker to show Codex-style horizontal filter options, type-to-search, and time/session-name/path columns with selected-row highlighting.
- Session names now prefer the canonical `threads.name` value from Codex `state_*.sqlite`, with JSONL metadata/user-message fallback.
- `cargo check`, `cargo fmt --check`, and `git diff --check` passed.

- Added `provider remove <id>` and `aps codex remove <id>`; removing the active provider clears selection.

- Verified the reported UUID session has Codex `threads.name = Review draft`; fixed title loading accordingly.

- Replaced per-key full-screen clearing with incremental row rendering for the resume picker and forms.
- `cargo check`, `cargo fmt --check`, and `git diff --check` passed.

- Deduplicated rollout entries by session ID and filtered internal tool payloads/empty sessions from the picker.

- Resume filters keep Cwd/All and Active/Archived only; paths show their final one or two components.
- Selection highlighting now avoids character-count padding that could wrap wide glyphs into the next row.

- Collapsed resume entries sharing a normalized session name and working directory after the selected sort order, retaining the newest match.
