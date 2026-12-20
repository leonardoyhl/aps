# Findings

- APS config is stored at `~/.aps/config.json`.
- Existing data in the former platform config directory is copied to the new path on first load; the old file is kept.
- Provider listing marks the active provider with `*`.
- Session TUI: Tab/Shift+Tab selects a filter, Left/Right changes its value, Up/Down selects a session, Enter returns it, Esc cancels.
- Add forms use raw terminal keyboard events through crossterm. API keys are obscured in the form.
- Alias HOME form defaults to `~/.<alias-name>` when left blank.
- Session updated timestamps are rendered as relative ages while sorting remains based on file modification time.

- Resume picker displays relative update time, a short session title, and working-directory path; the first user message is used as a title fallback.
- Typing filters session title, path, and ID; Ctrl+U clears the query.
