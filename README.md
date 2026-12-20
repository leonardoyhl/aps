# aps — Agent Provider Switch

A Rust CLI that switches Codex providers, resumes Codex sessions, and launches Codex with separate `CODEX_HOME` directories.

## Build and install

```sh
cargo install --path .
```

The `codex` CLI must be available on `PATH` when launching or resuming Codex.

## Providers

```sh
aps codex provider add
aps codex provider list
aps codex provider remove <id>
aps codex provider use            # interactive selection
aps codex provider use <id>
```

Short forms are `aps codex add`, `aps codex list`, `aps codex remove <id>`, and `aps codex use [id]`. Removing the active provider also clears the active selection. Provider details are stored in `~/.aps/config.json`. Provider listing includes API keys and marks the active provider with `*`; on Unix the config file is restricted to the current user. `aps` launches Codex with the selected provider's `OPENAI_BASE_URL` and `OPENAI_API_KEY` environment variables.

The provider add form is keyboard driven: Tab/Up/Down move between fields, Enter advances, and Ctrl+S saves. Leaving ID empty derives it from an ASCII name where possible. API key text is masked while editing.

## Sessions

```sh
aps codex session resume [session-id]
```

With no ID, a keyboard TUI supports Up/Down session selection, typing to search session name/path, Tab to focus the Directory/Status/Sort filters, Left/Right to change a filter value, Enter to resume, and Esc/Ctrl+C to cancel. The list shows updated time, session name (from Codex state metadata, with first user message fallback), and working-directory path. Empty sessions and internal tool messages are omitted. The filters are Cwd/All, Active/Archived, and Updated/Created. Codex-marked subagent and Guardian review threads are hidden; normal forks with independent thread IDs remain visible. Paths are shortened to their final one or two components. For a session recorded with a different provider from the selected one, APS runs `codex fork <session-id>` under the selected provider. Otherwise it runs `codex resume <session-id>`.

## Aliases / separate Codex homes

```sh
aps codex alias add
aps codex alias list
aps codex2                       # after adding alias `codex2`
aps codex2 provider use <id>
aps codex2 session resume
```

Alias creation uses the same keyboard form for its name and home directory (blank HOME defaults to `~/.<alias-name>`), creates that directory after confirmation, and offers to append an `aps alias <name>` shell alias to `~/.zshrc` or `~/.bashrc`. Separate homes keep Codex's own settings and sessions apart.
