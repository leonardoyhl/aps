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
aps codex provider use            # interactive selection
aps codex provider use <id>
```

Short forms are `aps codex add`, `aps codex list`, and `aps codex use [id]`. Provider details are kept in the user config directory under `aps/config.json`; Provider listing includes API keys as requested; the config file is restricted to the current user on Unix. `aps` launches Codex with the selected provider's `OPENAI_BASE_URL` and `OPENAI_API_KEY` environment variables.

## Sessions

```sh
aps codex session resume [session-id]
```

With no ID, the interactive picker offers current-directory/all-directory, active/archived/all, and updated/created filters. For a session recorded with a different provider from the selected one, APS runs `codex fork <session-id>` under the selected provider. Otherwise it runs `codex resume <session-id>`.

## Aliases / separate Codex homes

```sh
aps codex alias add
aps codex alias list
aps codex2                       # after adding alias `codex2`
aps codex2 provider use <id>
aps codex2 session resume
```

Alias creation prompts for a name and home directory, creates that directory after confirmation, and offers to append an `aps alias <name>` shell alias to `~/.zshrc` or `~/.bashrc`. Separate homes keep Codex's own settings and sessions apart.
