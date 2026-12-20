# Progress

- Implemented provider add/list/use, normalized provider IDs, interactive provider selection, config persistence and API-key listing.
- Implemented session discovery from Codex session JSONL files, CWD/status/sort filters, and `codex resume` / cross-provider `codex fork` dispatch.
- Implemented alias add/list and alias launch with isolated `CODEX_HOME`, plus optional shell profile alias creation.
- Added README usage and install instructions.
- `cargo fmt --check`: passed.
- `cargo check` (using temporary Cargo home and the configured network proxy): passed with no warnings.
- CLI help smoke checks: passed for top-level and provider commands.
