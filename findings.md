# Findings

- Repository starts without Rust source files; Rust/Cargo are installed.
- `draft.md` defines Codex provider add/list/use; session resume across providers; alias homes and alias launch.
- Codex CLI `resume <SESSION_ID>` and `fork <SESSION_ID>` are invoked to restore sessions.
- Provider and session behavior is implemented ahead of alias support; alias launch routes back through the same command parser while setting `CODEX_HOME`.
- APS stores provider credentials under the user config directory. On Unix the JSON file is restricted to mode `0600`; provider listing prints API keys as requested.
- Session discovery currently relies on the `sessions/` and `archived_sessions/` JSONL folder layout and `session_meta` / `session_start` records used by Codex.
