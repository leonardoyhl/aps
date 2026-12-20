# Progress

- Changed APS config path to `~/.aps/config.json`; first load migrates existing platform-config data without deleting the old file.
- Provider list now marks the active provider with `*`.
- Added crossterm keyboard TUI for session selection and filter cycling.
- Replaced provider and alias add prompts with editable keyboard forms; API key is masked during entry.
- Updated README with new storage path, migration, and key bindings.
- `cargo check` and `cargo fmt --check` passed.
- Final checks for the optimization pass: `cargo check`, `cargo fmt --check`, and `git diff --check` passed without warnings.
