# Findings

- APS config is stored at `~/.aps/config.json`.
- Provider listing marks the active provider with `*`.
- Session TUI: Tab/Shift+Tab selects a filter, Left/Right changes its value, Up/Down selects a session, Enter returns it, Esc cancels.
- Add forms use raw terminal keyboard events through crossterm. API keys are obscured in the form.
- Alias HOME form defaults to `~/.<alias-name>` when left blank.
- Session updated timestamps are rendered as relative ages while sorting remains based on file modification time.

- Resume picker displays relative update time, a short session title, and working-directory path; the first user message is used as a title fallback.
- Typing filters session title, path, and ID; Ctrl+U clears the query.

- APS reads and writes config only at `~/.aps/config.json`; no fallback or migration from former platform config directories.

- Provider removal is available as `aps codex provider remove <id>` and short form `aps codex remove <id>`; deleting the active provider clears the selection.

- Codex stores the canonical session display name in `state_*.sqlite` (`threads.name`); JSONL metadata alone can contain only the session ID and CWD.
- TUI frames are now diffed by row; only changed rows are cleared and redrawn, with a full refresh reserved for terminal resizes.

- Some rollout JSONLs represent empty or agent-only threads; their first event can be an internal tool reply rather than a user-facing name. These are omitted when no canonical or human-readable title exists.
- Duplicate rollout files with the same session ID are collapsed to one picker row.

- Resume filters provide Cwd/All, Active/Archived, and Updated/Created; paths are shortened to final components.
- Selection styling no longer pads rows by character count, avoiding terminal wrapping on wide glyphs.

- Distinct session IDs with matching names and CWD can be valid forks; do not collapse by name/path. Use Codex thread_source, source, attached parent IDs, agent_path, and thread_spawn_edges to identify subagents.

- `thread_source=guardian_review` identifies Guardian review sessions, while `thread_source=subagent` and `thread_spawn_edges.child_thread_id` identify spawned agent threads.

- Size-focused release profile reduces the current x86_64 macOS release executable from 3,405,728 to 1,735,280 bytes. Bundled SQLite is retained to avoid requiring system SQLite development libraries at build time.
