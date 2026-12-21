# aps — Agent Provider Switch

A Rust CLI that switches Codex providers, resumes Codex sessions, and launches Codex with separate `CODEX_HOME` directories.

## Build and install

### Install from a release

On macOS or glibc Linux (x86_64 or ARM64), install the latest release directly from GitHub:

```sh
curl -fsSL https://raw.githubusercontent.com/leonardoyhl/aps/main/scripts/install.sh | sh
```

The script downloads the matching release archive, verifies its SHA-256 checksum, installs `aps` to `~/.local/bin`, and adds that directory to your shell startup file so future terminals have `aps` on `PATH`. Set `APS_VERSION` to install a specific release or `APS_INSTALL_DIR` to choose another directory:

```sh
APS_VERSION=v0.1.1 APS_INSTALL_DIR="$HOME/bin" \
  sh -c "$(curl -fsSL https://raw.githubusercontent.com/leonardoyhl/aps/main/scripts/install.sh)"
```

The installer chooses the startup file for your shell (`~/.zprofile` or `~/.zshrc` for zsh, `~/.bash_profile` or `~/.bashrc` for bash, and `~/.profile` as a fallback). Open a new terminal after installation. Because a script started with `curl | sh` cannot change its parent shell, run `. ~/.zprofile` (or the file reported by the installer) if you want to use `aps` in the current terminal immediately.

Windows users can download the `windows-x86_64-msvc.zip` archive from the [Releases page](https://github.com/leonardoyhl/aps/releases), extract `aps.exe`, and add its directory to `PATH`.

### Build from source

```sh
cargo install --path .
```

The default build embeds SQLite and is self-contained. To reduce executable size by linking against the system SQLite library, build with `cargo build --release --no-default-features --features slim` or install with `cargo install --path . --no-default-features --features slim`. Slim builds require SQLite to be installed on the build and target systems.

Pushing a version tag such as `v0.1.0` that matches the package version in `Cargo.toml` starts the GitHub Release workflow. It publishes Linux x86_64/ARM64, macOS Intel/Apple Silicon, and Windows x86_64 archives with SHA-256 checksums.

Release archive names use `aps-[version]-[os]-[arch]-[abi]`, for example `aps-0.1.0-linux-x86_64-gnu.tar.gz` and `aps-0.1.0-windows-x86_64-msvc.zip`.

The `codex` CLI must be available on `PATH` when launching or resuming Codex.

## Providers

```sh
aps codex provider add
aps codex provider import
aps codex provider list
aps codex provider remove <id>
aps codex provider use            # interactive selection
aps codex provider use <id>
```

Short forms are `aps codex add`, `aps codex list`, `aps codex remove <id>`, and `aps codex use [id]`. APS records providers and aliases in `~/.aps/config.json`; Codex's own provider configuration and active-provider selection are written to the applicable `CODEX_HOME/config.toml`. `provider add` adds the provider's name and base URL there, and `provider use` also sets `model_provider` and writes the API key to `model_providers.<id>.experimental_bearer_token`. Existing Codex TOML settings and comments are preserved. Provider listing masks API keys by default and marks the provider selected in that Codex home with `*`. Use `aps codex list --show-key` or `aps codex provider list --show-key` to display full keys. On Unix the APS config file is restricted to the current user.

`aps codex provider import` copies providers from the default `~/.codex/config.toml` into APS. It reads direct `experimental_bearer_token` values or resolves `env_key` through the current environment, skips existing APS IDs, and never changes the Codex config.

The shorter equivalent is `aps codex import`.

Listed API keys show the first 6 and last 4 characters when longer than 10 characters; shorter keys are fully masked. The provider add form is keyboard driven: Tab/Up/Down move between fields, Enter advances, and Ctrl+S saves. Validation errors stay in the form so you can correct fields without losing your input; nothing is written until validation passes. Leaving ID empty derives it from an ASCII name where possible. API key text is masked while editing.

## Sessions

```sh
aps codex session resume [session-id]
```

With no ID, a keyboard TUI supports Up/Down session selection, typing to search session name/path, Tab to focus the Directory/Status/Sort filters, Left/Right to change a filter value, Enter to resume, and Esc/Ctrl+C to cancel. The list shows updated time, session name (from Codex state metadata, with first user message fallback), and working-directory path. Empty sessions and internal tool messages are omitted. The filters are Cwd/All, Active/Archived, and Updated/Created. Codex-marked subagent and Guardian review threads are hidden; normal forks with independent thread IDs remain visible. Paths are shortened to their final one or two components. For a session recorded with a different provider from the selected one, APS runs `codex fork <session-id>` under the selected provider. Otherwise it runs `codex resume <session-id>`.

## Aliases / separate Codex homes

```sh
aps codex alias add
aps codex alias list
aps launch codex2              # use the configured Codex home for codex2
aps codex2                       # after adding alias `codex2`
aps codex2 provider use <id>
aps codex2 session resume
```

Alias creation uses the same keyboard form for its name and home directory (blank HOME defaults to `~/.<alias-name>`), creates that directory after confirmation, and offers to append an `aps launch <name>` shell alias to `~/.zshrc` or `~/.bashrc`. Provider add/use/list operations invoked through an alias use that alias's `CODEX_HOME`, so each home tracks its own active provider and TOML configuration. Separate homes keep Codex's own settings and sessions apart.

## License

Distributed under the [MIT License](LICENSE).
