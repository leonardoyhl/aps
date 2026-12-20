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

- Replaced the name/path collapsing approach with Codex relationship-based filtering; regular forks remain visible.

- Verified duplicate proxy-page rows share a `thread_spawn_edges.parent_thread_id`; Guardian review rows use `thread_source=guardian_review`.

- Added a size-oriented release profile (`opt-level=z`, fat LTO, one codegen unit, symbol stripping).
- Measured release binary before profile: 3,405,728 bytes; after profile: 1,735,280 bytes (49% smaller). Bundled SQLite remains for portable builds.
