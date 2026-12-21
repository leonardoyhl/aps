# Implementation plan

Optimize the Rust `aps` CLI according to the requested changes.

1. [x] Use `~/.aps/` as the sole APS config directory.
2. [x] Mark the active provider in provider listings.
3. [x] Replace session selection with keyboard TUI and cycling filters.
4. [x] Replace provider/alias add prompts with keyboard TUI forms.
5. [x] Update documentation and run formatting/compile checks.
6. [x] Align the resume picker with Codex: horizontal filter options, searchable sessions, and time/name/path columns.

## Errors encountered

| Error | Attempt | Resolution |
|---|---|---|
| Cargo attempted a stale proxy port | 1 | Use the current `HTTPS_PROXY` value as `CARGO_HTTP_PROXY`. |
| First compile caught tuple-loop and stale resume tuple syntax | 1 | Corrected the form defaults enumeration and removed the leftover tuple call. |

7. [x] Add long and short provider removal commands and clear active state when needed.

8. [x] Read canonical Codex session names from its state SQLite database.

9. [x] Reduce resume-picker flicker by repainting changed rows only.

10. [x] Deduplicate sessions by ID and omit empty/internal-tool-only titles.

11. [x] Keep Cwd/All, remove Status/All, shorten paths, and prevent row highlight wrapping.

12. [x] Remove name/path-based collapsing; hide only Codex-linked subagents and Guardian review threads.

13. [x] Optimize release binary size and measure before/after output.

14. [x] Store provider and alias agent identifiers as extensible `agent` strings and preserve unknown JSON fields.
15. [x] Apply Codex provider configuration to each effective `CODEX_HOME/config.toml`, preserving unrelated TOML settings.
16. [x] Update provider and alias commands/documentation to filter Codex entries and report home-specific activation.
17. [x] Remove redundant provider activation state; Codex home config is the sole activation source.
18. [x] Show CLI help and exit when no subcommand is supplied; require explicit agent identifiers in APS JSON.
19. [x] Rename the root alias launcher to `aps launch <name>` and update generated shell aliases and help text.
20. [x] Clarify `launch` help with the `<ALIAS>` argument name and alias-home behavior.
21. [x] Avoid clearing the primary terminal after leaving the resume picker alternate screen.
22. [x] Keep provider add form open on validation errors and save only after all checks pass.
23. [x] Mask API keys in provider listings by default and add `--show-key` to reveal them explicitly.
24. [x] Validate alias forms before closing, retaining input and showing errors by the save actions.
25. [x] Support Ctrl+C cancellation and render form validation errors in red.
26. [x] Keep bundled SQLite as the default and offer a smaller system-SQLite `slim` build mode.
27. [x] Keep panic unwinding enabled so TUI terminal cleanup runs during panics.
28. [x] Add a tag-triggered GitHub Release workflow for Linux, macOS, and Windows with checksummed archives.
29. [x] Use readable OS/architecture/ABI names for release archives and omit the `v` prefix from filenames.
30. [x] Add MIT license, include it in release archives, and document the checksum-verifying shell installer.
31. [x] Update the public repository identity to `leonardoyhl/aps` and simplify installation to a direct GitHub shell command.
32. [x] Add explicit provider import from the default Codex config, including bearer tokens and environment-key references.
33. [x] Add `aps codex import` as the short form of provider import.
34. [x] Bump the package to v0.1.1 and publish the release tag.

35. [x] Persist the release installer’s install directory in the detected shell startup file and document PATH activation.
