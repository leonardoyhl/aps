use anyhow::{Context, Result, anyhow, bail};
use clap::{CommandFactory, Parser, Subcommand};
use dialoguer::Select;
mod tui;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};
use toml_edit::{DocumentMut, Item, Table, value};
use unicode_width::UnicodeWidthStr;

#[cfg(all(feature = "slim", feature = "bundled-sqlite"))]
compile_error!("build slim mode with `--no-default-features --features slim`");

#[derive(Parser)]
#[command(name = "aps", version, about = "Agent Provider Switch for Codex")]
struct Cli {
    #[arg(long, global = true)]
    home: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<RootCommand>,
}
#[derive(Subcommand)]
enum RootCommand {
    Codex {
        #[command(subcommand)]
        command: CodexCommand,
    },
    /// Launch Codex or run an APS command using the home configured for ALIAS.
    Launch {
        #[arg(value_name = "ALIAS")]
        name: String,
        #[arg(trailing_var_arg = true)]
        args: Vec<String>,
    },
}
#[derive(Subcommand)]
enum CodexCommand {
    Provider {
        #[command(subcommand)]
        command: ProviderCommand,
    },
    Session {
        #[command(subcommand)]
        command: SessionCommand,
    },
    Alias {
        #[command(subcommand)]
        command: AliasCommand,
    },
    /// Short form of `provider list`.
    List {
        /// Show complete API keys.
        #[arg(long)]
        show_key: bool,
    },
    /// Short form of `provider add`.
    Add,
    /// Short form of `provider import`.
    Import,
    /// Short form of `provider remove`.
    Remove { provider_id: String },
    /// Short form of `provider use`.
    Use { provider_id: Option<String> },
    /// Short form of `session resume`.
    Resume { session_id: Option<String> },
}
#[derive(Subcommand)]
enum ProviderCommand {
    Add,
    /// Import providers configured in the default Codex config.toml.
    Import,
    List {
        /// Show complete API keys.
        #[arg(long)]
        show_key: bool,
    },
    Remove {
        provider_id: String,
    },
    Use {
        provider_id: Option<String>,
    },
}
#[derive(Subcommand)]
enum SessionCommand {
    Resume { session_id: Option<String> },
}
#[derive(Subcommand)]
enum AliasCommand {
    Add,
    List,
}

#[derive(Default, Serialize, Deserialize)]
struct Store {
    providers: Vec<Provider>,
    aliases: Vec<Alias>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Provider {
    agent: String,
    id: String,
    name: String,
    base_url: String,
    api_key: String,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Alias {
    agent: String,
    name: String,
    home: PathBuf,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("Error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
fn run() -> Result<u8> {
    let mut args: Vec<String> = env::args().collect();
    // Alias shell entry points call `aps codex2 ...`; normalize to the shared dispatcher.
    if args.len() > 1
        && !args[1].starts_with('-')
        && !["codex", "launch", "help"].contains(&args[1].as_str())
    {
        let name = args.remove(1);
        args.insert(1, "launch".into());
        args.insert(2, name);
    }
    let cli = Cli::parse_from(args);
    let Some(command) = cli.command else {
        let mut help = Cli::command();
        help.print_help()?;
        println!();
        return Ok(0);
    };
    let home = cli
        .home
        .or_else(|| env::var_os("CODEX_HOME").map(PathBuf::from));
    let mut store = load_store()?;
    match command {
        RootCommand::Launch { name, args } => launch_alias(&store, &name, &args),
        RootCommand::Codex { command } => dispatch(command, &mut store, home.as_deref()),
    }
}
fn dispatch(cmd: CodexCommand, store: &mut Store, home: Option<&Path>) -> Result<u8> {
    match cmd {
        CodexCommand::Provider { command } => provider(command, store, home),
        CodexCommand::Session { command } => match command {
            SessionCommand::Resume { session_id } => resume(session_id, store, home),
        },
        CodexCommand::Alias { command } => alias_cmd(command, store),
        CodexCommand::List { show_key } => {
            provider(ProviderCommand::List { show_key }, store, home)
        }
        CodexCommand::Add => provider(ProviderCommand::Add, store, home),
        CodexCommand::Import => provider(ProviderCommand::Import, store, home),
        CodexCommand::Remove { provider_id } => {
            provider(ProviderCommand::Remove { provider_id }, store, home)
        }
        CodexCommand::Use { provider_id } => {
            provider(ProviderCommand::Use { provider_id }, store, home)
        }
        CodexCommand::Resume { session_id } => resume(session_id, store, home),
    }
}
fn provider(cmd: ProviderCommand, store: &mut Store, home: Option<&Path>) -> Result<u8> {
    match cmd {
        ProviderCommand::Add => {
            let Some(values) = tui::form_with_validation(
                "Add Codex provider",
                &["Name", "ID (optional)", "Base URL", "API Key"],
                &[false, false, false, true],
                &[String::new(), String::new(), String::new(), String::new()],
                |values| build_codex_provider(values, store, home).map(|_| ()),
            )?
            else {
                return Ok(0);
            };
            let p = build_codex_provider(&values, store, home)?;
            store.providers.push(p.clone());
            if let Err(error) = save_store(store) {
                store.providers.pop();
                return Err(error);
            }
            if let Err(error) = write_codex_provider_config(&p, home, false) {
                store
                    .providers
                    .retain(|item| !(item.agent == "codex" && item.id == p.id));
                save_store(store)
                    .context("roll back APS provider after Codex config write failed")?;
                return Err(error);
            }
            println!("Provider added to APS and Codex config.");
            Ok(0)
        }
        ProviderCommand::Import => import_codex_providers(store),
        ProviderCommand::List { show_key } => {
            let providers: Vec<_> = store
                .providers
                .iter()
                .filter(|p| p.agent == "codex")
                .collect();
            if providers.is_empty() {
                println!("No Codex providers configured.");
                return Ok(0);
            }
            let active_id = selected_provider_id(home)?;
            let name_width = providers
                .iter()
                .map(|p| UnicodeWidthStr::width(p.name.as_str()))
                .max()
                .unwrap_or(4)
                .max(24);
            let url_width = providers
                .iter()
                .map(|p| UnicodeWidthStr::width(p.base_url.as_str()))
                .max()
                .unwrap_or(8)
                .max(36);
            println!(
                "{} {} {} {} API KEY",
                display_pad("ACTIVE", 8),
                display_pad("ID", 20),
                display_pad("NAME", name_width),
                display_pad("BASE URL", url_width)
            );
            for p in providers {
                let active = if active_id.as_deref() == Some(p.id.as_str()) {
                    "*"
                } else {
                    ""
                };
                println!(
                    "{} {} {} {} {}",
                    display_pad(active, 8),
                    display_pad(&p.id, 20),
                    display_pad(&p.name, name_width),
                    display_pad(&p.base_url, url_width),
                    if show_key {
                        p.api_key.clone()
                    } else {
                        mask_api_key(&p.api_key)
                    }
                );
            }
            Ok(0)
        }
        ProviderCommand::Remove { provider_id } => {
            let id = provider_id.to_lowercase();
            let Some(index) = store
                .providers
                .iter()
                .position(|p| p.agent == "codex" && p.id == id)
            else {
                bail!("unknown Codex provider: {provider_id}");
            };
            let removed = store.providers[index].clone();
            let mut homes: Vec<Option<PathBuf>> = vec![None];
            if let Some(home) = home {
                let explicit = Some(home.to_path_buf());
                if !homes.contains(&explicit) {
                    homes.push(explicit);
                }
            }
            for alias in store.aliases.iter().filter(|a| a.agent == "codex") {
                let home_path = Some(alias.home.clone());
                if !homes.contains(&home_path) {
                    homes.push(home_path);
                }
            }
            for codex_home in &homes {
                remove_codex_provider_config(&removed, codex_home.as_deref())?;
            }
            store.providers.remove(index);
            save_store(store)?;
            println!("Removed provider {} ({})", removed.name, removed.id);
            Ok(0)
        }
        ProviderCommand::Use { provider_id } => {
            let p = if let Some(id) = provider_id {
                store
                    .providers
                    .iter()
                    .find(|p| p.agent == "codex" && p.id == id.to_lowercase())
                    .cloned()
                    .ok_or_else(|| anyhow!("unknown Codex provider: {id}"))?
            } else {
                choose_provider(store)?
            };
            write_codex_provider_config(&p, home, true)?;
            println!(
                "Using Codex provider {} ({}) in {}",
                p.name,
                p.id,
                codex_home_path(home)?.display()
            );
            Ok(0)
        }
    }
}

fn import_codex_providers(store: &mut Store) -> Result<u8> {
    let path = codex_config_path(None)?;
    if !path.exists() {
        bail!("Codex default config does not exist: {}", path.display());
    }
    let doc = read_codex_config(None)?;
    let Some(providers) = doc.get("model_providers").and_then(Item::as_table) else {
        bail!(
            "Codex config has no `[model_providers]` table: {}",
            path.display()
        );
    };
    let mut imported = 0usize;
    let mut skipped = 0usize;
    for (id, item) in providers.iter() {
        let Some(section) = item.as_table() else {
            println!("Skipped {id}: provider configuration is not a TOML table");
            skipped += 1;
            continue;
        };
        if store
            .providers
            .iter()
            .any(|provider| provider.agent == "codex" && provider.id == id)
        {
            println!("Skipped {id}: provider already exists in APS");
            skipped += 1;
            continue;
        }
        if let Err(error) = validate_id(id) {
            println!("Skipped {id}: {error}");
            skipped += 1;
            continue;
        }
        let Some(base_url) = section.get("base_url").and_then(Item::as_str) else {
            println!("Skipped {id}: missing `base_url`");
            skipped += 1;
            continue;
        };
        let name = section
            .get("name")
            .and_then(Item::as_str)
            .unwrap_or(id)
            .to_string();
        let api_key = section
            .get("experimental_bearer_token")
            .and_then(Item::as_str)
            .map(str::to_string)
            .or_else(|| {
                section
                    .get("env_key")
                    .and_then(Item::as_str)
                    .and_then(|key_name| env::var(key_name).ok())
            });
        let Some(api_key) = api_key.filter(|key| !key.is_empty()) else {
            println!("Skipped {id}: no API key in `experimental_bearer_token` or its `env_key`");
            skipped += 1;
            continue;
        };
        store.providers.push(Provider {
            agent: "codex".to_string(),
            id: id.to_string(),
            name,
            base_url: base_url.to_string(),
            api_key,
            extra: BTreeMap::new(),
        });
        imported += 1;
    }
    if imported > 0 {
        if let Err(error) = save_store(store) {
            store.providers.truncate(store.providers.len() - imported);
            return Err(error);
        }
    }
    println!(
        "Imported {imported} Codex provider{} from {}{}",
        if imported == 1 { "" } else { "s" },
        path.display(),
        if skipped > 0 {
            format!(" ({skipped} skipped)")
        } else {
            String::new()
        }
    );
    Ok(0)
}

fn build_codex_provider(values: &[String], store: &Store, home: Option<&Path>) -> Result<Provider> {
    if values.len() < 4 {
        bail!("provider form is missing fields");
    }
    let name = values[0].trim().to_string();
    if name.is_empty() {
        bail!("provider name cannot be empty");
    }
    let id = if values[1].trim().is_empty() {
        normalized_id(&name)
    } else {
        values[1].trim().to_lowercase()
    };
    if id.is_empty() {
        bail!("enter an ID for names that cannot be converted automatically");
    }
    validate_id(&id)?;
    if ["openai", "ollama", "lmstudio"].contains(&id.as_str()) {
        bail!("`{id}` is reserved by Codex and cannot be overridden");
    }
    let base_url = values[2].trim().to_string();
    let api_key = values[3].clone();
    if base_url.is_empty() || api_key.is_empty() {
        bail!("Base URL and API Key are required");
    }
    if store
        .providers
        .iter()
        .any(|provider| provider.agent == "codex" && provider.id == id)
    {
        bail!("Codex provider ID already exists: {id}");
    }
    if codex_provider_config_exists(home, &id)? {
        bail!(
            "Codex config already has a provider named `{id}`; choose a different ID to avoid overwriting it"
        );
    }
    Ok(Provider {
        agent: "codex".to_string(),
        id,
        name,
        base_url,
        api_key,
        extra: BTreeMap::new(),
    })
}

fn choose_provider(store: &Store) -> Result<Provider> {
    let providers: Vec<_> = store
        .providers
        .iter()
        .filter(|p| p.agent == "codex")
        .collect();
    if providers.is_empty() {
        bail!("add a Codex provider first with `aps codex provider add`");
    }
    let labels: Vec<_> = providers
        .iter()
        .map(|p| format!("{} ({}) — {}", p.name, p.id, p.base_url))
        .collect();
    let i = Select::new()
        .with_prompt("Select provider")
        .items(&labels)
        .default(0)
        .interact()?;
    Ok(providers[i].clone())
}
fn resume(session_id: Option<String>, store: &mut Store, home: Option<&Path>) -> Result<u8> {
    let sessions = find_sessions(home)?;
    let (id, _cwd, provider_id) = if let Some(id) = session_id {
        sessions
            .iter()
            .find(|s| s.id == id)
            .map(|s| (id.clone(), s.cwd.clone(), s.provider.clone()))
            .unwrap_or((id, String::new(), None))
    } else {
        if sessions.is_empty() {
            bail!("no Codex sessions found");
        }
        let choices: Vec<_> = sessions
            .iter()
            .map(|s| tui::SessionChoice {
                id: s.id.clone(),
                title: s.title.clone(),
                cwd: s.cwd.clone(),
                updated: s.updated.clone(),
                created: s.created.clone(),
                archived: s.archived,
            })
            .collect();
        let cwd = env::current_dir()?.to_string_lossy().into_owned();
        let Some(i) = tui::session_picker(&choices, &cwd)? else {
            return Ok(0);
        };
        let s = &sessions[i];
        (s.id.clone(), s.cwd.clone(), s.provider.clone())
    };
    let active = active_provider(store, home)?;
    let active_id = active.map(|p| p.id.as_str());
    if provider_id
        .as_deref()
        .is_some_and(|id| Some(id) != active_id)
    {
        active.ok_or_else(|| anyhow!("select a provider with `aps codex provider use` before resuming a session from another provider"))?;
        run_codex(&["fork", &id], home)
    } else {
        run_codex(&["resume", &id], home)
    }
}
#[derive(Clone)]
struct Session {
    id: String,
    title: String,
    cwd: String,
    updated: String,
    created: String,
    archived: bool,
    provider: Option<String>,
}
fn find_sessions(home: Option<&Path>) -> Result<Vec<Session>> {
    let root = home
        .map(Path::to_path_buf)
        .or_else(|| env::var_os("CODEX_HOME").map(PathBuf::from))
        .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".codex"));
    let mut files = Vec::new();
    collect_jsonl(&root.join("sessions"), &mut files);
    collect_jsonl(&root.join("archived_sessions"), &mut files);
    let mut out = Vec::new();
    let mut seen_ids = HashSet::new();
    for f in files {
        if let Ok(contents) = fs::read_to_string(&f) {
            for line in contents.lines().take(20) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    if v.get("type").and_then(|x| x.as_str()) == Some("session_meta")
                        || v.get("type").and_then(|x| x.as_str()) == Some("session_start")
                    {
                        let m = v.get("payload").unwrap_or(&v);
                        if is_agent_metadata(m) {
                            break;
                        }
                        let id = m
                            .get("id")
                            .or_else(|| m.get("session_id"))
                            .and_then(|x| x.as_str())
                            .map(str::to_string)
                            .unwrap_or_else(|| {
                                f.file_stem()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned()
                            });
                        if !seen_ids.insert(id.clone()) {
                            break;
                        }
                        let cwd = m
                            .get("cwd")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        let created = m
                            .get("timestamp")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        let updated = fs::metadata(&f)
                            .and_then(|m| m.modified())
                            .map(|t| {
                                t.duration_since(std::time::UNIX_EPOCH)
                                    .unwrap_or_default()
                                    .as_secs()
                            })
                            .map(|seconds| format!("{seconds:020}"))
                            .unwrap_or_else(|_| created.clone());
                        let archived = f.to_string_lossy().contains("archived");
                        let provider = m
                            .get("model_provider")
                            .and_then(|x| x.as_str())
                            .map(str::to_string);
                        let title = session_title(
                            &contents,
                            m.get("title").and_then(|x| x.as_str()),
                            "Untitled session",
                        );
                        out.push(Session {
                            id,
                            title,
                            cwd,
                            updated,
                            created,
                            archived,
                            provider,
                        });
                        break;
                    }
                }
            }
        }
    }
    let catalog = load_session_catalog(&root);
    out.retain(|session| !catalog.hidden_agent_ids.contains(&session.id));
    for session in &mut out {
        if let Some(name) = catalog.names.get(&session.id) {
            session.title = clean_session_title(name, "Untitled session");
        }
    }
    // Codex can leave rollout files for empty/agent-only threads. They have no
    // user-facing title, and showing their internal event payload as a name is noisy.
    out.retain(|session| session.title != "Untitled session");
    out.sort_by(|a, b| b.updated.cmp(&a.updated));
    Ok(out)
}

#[derive(Default)]
struct SessionCatalog {
    names: HashMap<String, String>,
    hidden_agent_ids: HashSet<String>,
}

fn load_session_catalog(codex_home: &Path) -> SessionCatalog {
    let Ok(entries) = fs::read_dir(codex_home) else {
        return SessionCatalog::default();
    };
    let mut db_paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("state_") && name.ends_with(".sqlite"))
        })
        .collect();
    db_paths.sort();
    let mut catalog = SessionCatalog::default();
    for path in db_paths {
        let Ok(connection) = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        else {
            continue;
        };
        let Ok(mut columns_query) = connection.prepare("PRAGMA table_info(threads)") else {
            continue;
        };
        let Ok(columns) = columns_query.query_map([], |row| row.get::<_, String>(1)) else {
            continue;
        };
        let columns: HashSet<String> = columns.flatten().collect();
        if !columns.contains("id") {
            continue;
        }
        let expr = |column: &'static str| -> &'static str {
            if columns.contains(column) {
                column
            } else {
                "NULL"
            }
        };
        let name_expr = match (columns.contains("name"), columns.contains("title")) {
            (true, true) => "COALESCE(NULLIF(name, ''), NULLIF(title, ''), '')",
            (true, false) => "COALESCE(name, '')",
            (false, true) => "COALESCE(title, '')",
            (false, false) => "''",
        };
        let sql = format!(
            "SELECT id, {name_expr}, {}, {}, {}, {} FROM threads",
            expr("thread_source"),
            expr("source"),
            expr("agent_path"),
            expr("attached_thread_parent_id")
        );
        if let Ok(mut statement) = connection.prepare(&sql) {
            if let Ok(rows) = statement.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                ))
            }) {
                for row in rows.flatten() {
                    let (id, name, thread_source, source, agent_path, parent_id) = row;
                    if !name.trim().is_empty() {
                        catalog.names.insert(id.clone(), name);
                    }
                    let source_is_agent = source.as_deref().is_some_and(|source| {
                        source == "subagent"
                            || source == "guardian_review"
                            || serde_json::from_str::<serde_json::Value>(source)
                                .ok()
                                .is_some_and(|value| value.get("subagent").is_some())
                    });
                    let thread_is_agent = thread_source
                        .as_deref()
                        .is_some_and(|source| matches!(source, "subagent" | "guardian_review"));
                    let has_agent_path =
                        agent_path.as_deref().is_some_and(|value| !value.is_empty());
                    let has_parent = parent_id.as_deref().is_some_and(|value| !value.is_empty());
                    if source_is_agent || thread_is_agent || has_agent_path || has_parent {
                        catalog.hidden_agent_ids.insert(id);
                    }
                }
            }
        }
        if let Ok(mut statement) =
            connection.prepare("SELECT child_thread_id FROM thread_spawn_edges")
        {
            if let Ok(rows) = statement.query_map([], |row| row.get::<_, String>(0)) {
                catalog.hidden_agent_ids.extend(rows.flatten());
            }
        }
    }
    catalog
}

fn is_agent_metadata(meta: &serde_json::Value) -> bool {
    let thread_source = meta
        .get("thread_source")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let source = meta
        .get("source")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let agent_path = meta
        .get("agent_path")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    matches!(thread_source, "subagent" | "guardian_review")
        || !agent_path.is_empty()
        || source == "subagent"
        || source == "guardian_review"
        || serde_json::from_str::<serde_json::Value>(source)
            .ok()
            .is_some_and(|value| value.get("subagent").is_some())
}

fn session_title(contents: &str, metadata_title: Option<&str>, fallback: &str) -> String {
    let title = metadata_title
        .filter(|title| is_displayable_title(title))
        .map(str::to_string)
        .or_else(|| {
            contents.lines().skip(1).find_map(|line| {
                let value: serde_json::Value = serde_json::from_str(line).ok()?;
                let payload = value.get("payload")?;
                let event_type = payload.get("type")?.as_str()?;
                if event_type == "user_message" {
                    return payload
                        .get("message")
                        .and_then(|v| v.as_str())
                        .filter(|text| is_displayable_title(text))
                        .map(str::to_string);
                }
                if event_type == "message"
                    && payload.get("role").and_then(|v| v.as_str()) == Some("user")
                {
                    return payload
                        .get("content")
                        .and_then(|content| content.as_array())
                        .and_then(|items| {
                            items.iter().find_map(|item| {
                                item.get("text")
                                    .and_then(|v| v.as_str())
                                    .filter(|text| is_displayable_title(text))
                                    .map(str::to_string)
                            })
                        });
                }
                None
            })
        })
        .unwrap_or_else(|| fallback.to_string());
    clean_session_title(&title, fallback)
}

fn is_displayable_title(title: &str) -> bool {
    let title = title.trim();
    if title.is_empty() || title.starts_with('<') {
        return false;
    }
    if title.contains("<send_user_message_question_reply>")
        || title.contains("<environment_context>")
        || title.contains("</environment_context>")
    {
        return false;
    }
    if serde_json::from_str::<serde_json::Value>(title).is_ok() {
        return false;
    }
    let hex = title
        .chars()
        .filter(|ch| *ch != '-')
        .all(|ch| ch.is_ascii_hexdigit());
    !(title.len() == 36 && hex)
}

fn clean_session_title(title: &str, fallback: &str) -> String {
    if !is_displayable_title(title) {
        return fallback.to_string();
    }
    let cleaned = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = cleaned.chars();
    let short: String = chars.by_ref().take(72).collect();
    if chars.next().is_some() {
        format!("{short}…")
    } else if short.is_empty() {
        fallback.to_string()
    } else {
        short
    }
}

fn collect_jsonl(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                collect_jsonl(&p, out)
            } else if p.extension().is_some_and(|x| x == "jsonl") {
                out.push(p)
            }
        }
    }
}
fn alias_cmd(cmd: AliasCommand, store: &mut Store) -> Result<u8> {
    match cmd {
        AliasCommand::List => {
            for a in store.aliases.iter().filter(|a| a.agent == "codex") {
                println!("{:<16} {}", a.name, a.home.display());
            }
            Ok(0)
        }
        AliasCommand::Add => {
            let Some(values) = tui::form_with_validation(
                "Add Codex alias / separate home",
                &["Alias name", "HOME (blank = ~/.<name>)"],
                &[false, false],
                &[String::new(), String::new()],
                |values| build_codex_alias(values, store).map(|_| ()),
            )?
            else {
                return Ok(0);
            };
            let alias = build_codex_alias(&values, store)?;
            let name = alias.name.clone();
            println!(
                "Add shell alias `alias {name}='aps launch {name}'` to your shell startup file?"
            );
            if dialoguer::Confirm::new().default(true).interact()? {
                fs::create_dir_all(&alias.home)?;
                store.aliases.push(alias);
                save_store(store)?;
                append_shell_alias(&name)?;
                println!("Added {name}. Restart your shell or run `aps launch {name}`.");
            }
            Ok(0)
        }
    }
}

fn build_codex_alias(values: &[String], store: &Store) -> Result<Alias> {
    if values.len() < 2 {
        bail!("alias form is missing fields");
    }
    let name = values[0].trim().to_string();
    validate_alias(&name)?;
    if ["codex", "launch", "help"].contains(&name.as_str()) {
        bail!("`{name}` is reserved by APS");
    }
    if store
        .aliases
        .iter()
        .any(|a| a.agent == "codex" && a.name == name)
    {
        bail!("alias already exists: {name}");
    }
    let home = if values[1].trim().is_empty() {
        dirs::home_dir()
            .ok_or_else(|| anyhow!("cannot find home directory"))?
            .join(format!(".{name}"))
    } else {
        PathBuf::from(values[1].trim())
    };
    if home.exists() && !home.is_dir() {
        bail!("HOME must be a directory: {}", home.display());
    }
    Ok(Alias {
        agent: "codex".to_string(),
        name,
        home,
        extra: BTreeMap::new(),
    })
}

fn launch_alias(store: &Store, name: &str, args: &[String]) -> Result<u8> {
    let a = store
        .aliases
        .iter()
        .find(|a| a.agent == "codex" && a.name == name)
        .ok_or_else(|| anyhow!("unknown alias: {name}"))?;
    fs::create_dir_all(&a.home)?;
    if args.is_empty() {
        return run_codex(&[], Some(&a.home));
    }
    let exe = env::current_exe().context("locate aps executable")?;
    let mut argv = args.to_vec();
    if argv.first().is_some_and(|arg| arg != "codex") {
        argv.insert(0, "codex".into());
    }
    let status = Command::new(exe)
        .args(&argv)
        .env("CODEX_HOME", &a.home)
        .status()
        .context("launch aps command")?;
    Ok(status.code().unwrap_or(1) as u8)
}
fn append_shell_alias(name: &str) -> Result<()> {
    let shell = env::var("SHELL").unwrap_or_default();
    let rc = if shell.contains("zsh") {
        dirs::home_dir().unwrap_or_default().join(".zshrc")
    } else {
        dirs::home_dir().unwrap_or_default().join(".bashrc")
    };
    let line = format!("\nalias {name}='aps launch {name}'\n");
    use std::io::Write;
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(rc)?
        .write_all(line.as_bytes())?;
    Ok(())
}
fn run_codex(args: &[&str], home: Option<&Path>) -> Result<u8> {
    let mut c = Command::new("codex");
    c.args(args);
    if let Some(h) = home {
        c.env("CODEX_HOME", h);
    }
    let status = c
        .status()
        .context("could not run `codex`; ensure Codex CLI is installed and on PATH")?;
    Ok(status.code().unwrap_or(1) as u8)
}
fn config_path() -> Result<PathBuf> {
    Ok(dirs::home_dir()
        .ok_or_else(|| anyhow!("cannot find home directory"))?
        .join(".aps")
        .join("config.json"))
}
fn load_store() -> Result<Store> {
    let p = config_path()?;
    if p.exists() {
        Ok(serde_json::from_slice(&fs::read(p)?)?)
    } else {
        Ok(Store::default())
    }
}
fn save_store(s: &Store) -> Result<()> {
    let p = config_path()?;
    fs::create_dir_all(p.parent().unwrap())?;
    fs::write(&p, serde_json::to_vec_pretty(s)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(p, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn codex_home_path(home: Option<&Path>) -> Result<PathBuf> {
    if let Some(home) = home {
        return Ok(home.to_path_buf());
    }
    Ok(dirs::home_dir()
        .ok_or_else(|| anyhow!("cannot find home directory"))?
        .join(".codex"))
}

fn codex_config_path(home: Option<&Path>) -> Result<PathBuf> {
    Ok(codex_home_path(home)?.join("config.toml"))
}

fn read_codex_config(home: Option<&Path>) -> Result<DocumentMut> {
    let path = codex_config_path(home)?;
    if !path.exists() {
        return Ok(DocumentMut::new());
    }
    fs::read_to_string(&path)
        .with_context(|| format!("read Codex config {}", path.display()))?
        .parse::<DocumentMut>()
        .with_context(|| format!("parse Codex config {}", path.display()))
}

fn codex_provider_config_exists(home: Option<&Path>, id: &str) -> Result<bool> {
    let doc = read_codex_config(home)?;
    Ok(doc
        .get("model_providers")
        .and_then(Item::as_table)
        .is_some_and(|providers| providers.contains_key(id)))
}

fn write_codex_provider_config(
    provider: &Provider,
    home: Option<&Path>,
    activate: bool,
) -> Result<()> {
    let path = codex_config_path(home)?;
    let mut doc = read_codex_config(home)?;
    if doc.get("model_providers").is_none() {
        doc["model_providers"] = Item::Table(Table::new());
    }
    let providers = doc["model_providers"]
        .as_table_mut()
        .ok_or_else(|| anyhow!("Codex config `model_providers` must be a TOML table"))?;
    if let Some(existing) = providers.get(&provider.id) {
        let matches_provider = existing.as_table().is_some_and(|section| {
            section.get("name").and_then(Item::as_str) == Some(provider.name.as_str())
                && section.get("base_url").and_then(Item::as_str)
                    == Some(provider.base_url.as_str())
        });
        if !matches_provider {
            bail!(
                "Codex config already has a different provider named `{}`; refusing to overwrite it",
                provider.id
            );
        }
    }
    if providers.get(&provider.id).is_none() {
        providers.insert(&provider.id, Item::Table(Table::new()));
    }
    let section = providers
        .get_mut(&provider.id)
        .and_then(Item::as_table_mut)
        .ok_or_else(|| {
            anyhow!(
                "Codex provider `{}` config must be a TOML table",
                provider.id
            )
        })?;
    section["name"] = value(&provider.name);
    section["base_url"] = value(&provider.base_url);
    if activate {
        section["experimental_bearer_token"] = value(&provider.api_key);
        doc["model_provider"] = value(&provider.id);
    }
    fs::create_dir_all(path.parent().expect("config path has parent"))?;
    fs::write(&path, doc.to_string())
        .with_context(|| format!("write Codex config {}", path.display()))?;
    Ok(())
}

fn remove_codex_provider_config(provider: &Provider, home: Option<&Path>) -> Result<()> {
    let path = codex_config_path(home)?;
    if !path.exists() {
        return Ok(());
    }
    let mut doc = read_codex_config(home)?;
    let mut removed_matching_provider = false;
    if let Some(providers) = doc.get_mut("model_providers").and_then(Item::as_table_mut) {
        if let Some(section) = providers.get(&provider.id) {
            let matches_provider = section.as_table().is_some_and(|section| {
                section.get("name").and_then(Item::as_str) == Some(provider.name.as_str())
                    && section.get("base_url").and_then(Item::as_str)
                        == Some(provider.base_url.as_str())
            });
            if matches_provider {
                providers.remove(&provider.id);
                removed_matching_provider = true;
            }
        }
    }
    let active_matches = doc
        .get("model_provider")
        .and_then(Item::as_str)
        .is_some_and(|active| active == provider.id);
    if active_matches
        && (removed_matching_provider || !codex_provider_config_exists(home, &provider.id)?)
    {
        doc.as_table_mut().remove("model_provider");
    }
    if !removed_matching_provider && !active_matches {
        return Ok(());
    }
    fs::write(&path, doc.to_string())
        .with_context(|| format!("write Codex config {}", path.display()))?;
    Ok(())
}

fn selected_provider_id(home: Option<&Path>) -> Result<Option<String>> {
    let doc = read_codex_config(home)?;
    Ok(doc
        .get("model_provider")
        .and_then(Item::as_str)
        .map(str::to_string))
}

fn active_provider<'a>(store: &'a Store, home: Option<&Path>) -> Result<Option<&'a Provider>> {
    let id = selected_provider_id(home)?;
    Ok(id.as_deref().and_then(|id| {
        store
            .providers
            .iter()
            .find(|provider| provider.agent == "codex" && provider.id == id)
    }))
}
fn validate_id(s: &str) -> Result<()> {
    if s.is_empty()
        || !s
            .chars()
            .all(|c| c.is_ascii_alphabetic() || c == '-' || c == '_')
    {
        bail!("ID supports only letters, hyphens and underscores")
    }
    Ok(())
}
fn validate_alias(s: &str) -> Result<()> {
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        bail!("alias supports only letters, numbers and hyphens")
    }
    Ok(())
}
fn normalized_id(s: &str) -> String {
    let s = s.trim();
    if s.chars()
        .all(|c| c.is_ascii_alphabetic() || c == '-' || c == '_')
    {
        s.to_lowercase()
    } else if s.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join("-")
            .to_lowercase()
    } else {
        String::new()
    }
}
fn display_pad(value: &str, width: usize) -> String {
    let padding = width.saturating_sub(UnicodeWidthStr::width(value));
    format!("{value}{}", " ".repeat(padding))
}

fn mask_api_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    if chars.len() <= 10 {
        return "********".to_string();
    }
    let prefix: String = chars.iter().take(6).collect();
    let suffix: String = chars.iter().skip(chars.len() - 4).collect();
    format!("{prefix}…{suffix}")
}
