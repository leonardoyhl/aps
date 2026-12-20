use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use dialoguer::{Input, Password, Select};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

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
    /// Launch a configured Codex alias home, optionally with APS commands.
    Alias {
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
    List,
    /// Short form of `provider add`.
    Add,
    /// Short form of `provider use`.
    Use { provider_id: Option<String> },
    /// Short form of `session resume`.
    Resume { session_id: Option<String> },
}
#[derive(Subcommand)]
enum ProviderCommand {
    Add,
    List,
    Use { provider_id: Option<String> },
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
    current_provider: Option<String>,
    aliases: Vec<Alias>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Provider {
    id: String,
    name: String,
    base_url: String,
    api_key: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Alias {
    name: String,
    home: PathBuf,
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
        && !["codex", "alias", "help"].contains(&args[1].as_str())
    {
        let name = args.remove(1);
        args.insert(1, "alias".into());
        args.insert(2, name);
    }
    let cli = Cli::parse_from(args);
    let home = cli
        .home
        .or_else(|| env::var_os("CODEX_HOME").map(PathBuf::from));
    let mut store = load_store()?;
    match cli.command {
        Some(RootCommand::Alias { name, args }) => launch_alias(&store, &name, &args),
        Some(RootCommand::Codex { command }) => dispatch(command, &mut store, home.as_deref()),
        None => {
            let active = active_provider(&store);
            run_codex(&[], home.as_deref(), active)
        }
    }
}
fn dispatch(cmd: CodexCommand, store: &mut Store, home: Option<&Path>) -> Result<u8> {
    match cmd {
        CodexCommand::Provider { command } => provider(command, store),
        CodexCommand::Session { command } => match command {
            SessionCommand::Resume { session_id } => resume(session_id, store, home),
        },
        CodexCommand::Alias { command } => alias_cmd(command, store),
        CodexCommand::List => provider(ProviderCommand::List, store),
        CodexCommand::Add => provider(ProviderCommand::Add, store),
        CodexCommand::Use { provider_id } => provider(ProviderCommand::Use { provider_id }, store),
        CodexCommand::Resume { session_id } => resume(session_id, store, home),
    }
}
fn provider(cmd: ProviderCommand, store: &mut Store) -> Result<u8> {
    match cmd {
        ProviderCommand::Add => {
            let name: String = Input::new().with_prompt("Provider name").interact_text()?;
            let default = normalized_id(&name);
            let id: String = Input::new()
                .with_prompt("Provider ID")
                .default(default)
                .interact_text()?;
            validate_id(&id)?;
            let base_url: String = Input::new().with_prompt("Base URL").interact_text()?;
            let api_key = Password::new().with_prompt("API Key").interact()?;
            if store.providers.iter().any(|p| p.id == id.to_lowercase()) {
                bail!("provider ID already exists: {id}");
            }
            store.providers.push(Provider {
                id: id.to_lowercase(),
                name,
                base_url,
                api_key,
            });
            save_store(store)?;
            println!("Provider added.");
            Ok(0)
        }
        ProviderCommand::List => {
            if store.providers.is_empty() {
                println!("No providers configured.");
                return Ok(0);
            }
            println!("{:<20} {:<24} {:<36} API KEY", "ID", "NAME", "BASE URL");
            for p in &store.providers {
                println!(
                    "{:<20} {:<24} {:<36} {}",
                    p.id, p.name, p.base_url, p.api_key
                );
            }
            Ok(0)
        }
        ProviderCommand::Use { provider_id } => {
            let p = if let Some(id) = provider_id {
                store
                    .providers
                    .iter()
                    .find(|p| p.id == id.to_lowercase())
                    .cloned()
                    .ok_or_else(|| anyhow!("unknown provider: {id}"))?
            } else {
                choose_provider(store)?
            };
            store.current_provider = Some(p.id.clone());
            save_store(store)?;
            println!("Using provider {} ({})", p.name, p.id);
            Ok(0)
        }
    }
}
fn choose_provider(store: &Store) -> Result<Provider> {
    if store.providers.is_empty() {
        bail!("add a provider first with `aps codex provider add`");
    }
    let labels: Vec<_> = store
        .providers
        .iter()
        .map(|p| format!("{} ({}) — {}", p.name, p.id, p.base_url))
        .collect();
    let i = Select::new()
        .with_prompt("Select provider")
        .items(&labels)
        .default(0)
        .interact()?;
    Ok(store.providers[i].clone())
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
        let cwd_filter = Select::new()
            .with_prompt("Directory")
            .items(&["Current directory", "All directories"])
            .default(0)
            .interact()?;
        let status_filter = Select::new()
            .with_prompt("Status")
            .items(&["Active", "Archived", "All"])
            .default(0)
            .interact()?;
        let sort = Select::new()
            .with_prompt("Sort by")
            .items(&["Updated", "Created"])
            .default(0)
            .interact()?;
        let cwd = env::current_dir()?.to_string_lossy().into_owned();
        let mut filtered: Vec<_> = sessions
            .iter()
            .filter(|s| {
                (cwd_filter == 1 || s.cwd == cwd)
                    && (status_filter == 2 || s.archived == (status_filter == 1))
            })
            .cloned()
            .collect();
        filtered.sort_by(|a, b| {
            if sort == 0 {
                b.updated.cmp(&a.updated)
            } else {
                b.created.cmp(&a.created)
            }
        });
        if filtered.is_empty() {
            bail!("no sessions match those filters");
        }
        let labels: Vec<_> = filtered
            .iter()
            .map(|s| format!("{}  {}  {}", s.id, s.updated, s.cwd))
            .collect();
        let i = Select::new()
            .with_prompt("Select session")
            .items(&labels)
            .interact()?;
        let s = &filtered[i];
        (s.id.clone(), s.cwd.clone(), s.provider.clone())
    };
    let active = active_provider(store);
    let active_id = active.map(|p| p.id.as_str());
    if provider_id
        .as_deref()
        .is_some_and(|id| Some(id) != active_id)
    {
        let p = active.ok_or_else(|| anyhow!("select a provider with `aps codex provider use` before resuming a session from another provider"))?;
        run_codex(&["fork", &id], home, Some(p))
    } else {
        run_codex(&["resume", &id], home, active)
    }
}
#[derive(Clone)]
struct Session {
    id: String,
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
    for f in files {
        if let Ok(contents) = fs::read_to_string(&f) {
            for line in contents.lines().take(20) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    if v.get("type").and_then(|x| x.as_str()) == Some("session_meta")
                        || v.get("type").and_then(|x| x.as_str()) == Some("session_start")
                    {
                        let m = v.get("payload").unwrap_or(&v);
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
                        out.push(Session {
                            id,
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
    out.sort_by(|a, b| b.updated.cmp(&a.updated));
    Ok(out)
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
            for a in &store.aliases {
                println!("{:<16} {}", a.name, a.home.display());
            }
            Ok(0)
        }
        AliasCommand::Add => {
            let name: String = Input::new().with_prompt("Alias name").interact_text()?;
            validate_alias(&name)?;
            let default = dirs::home_dir()
                .unwrap_or_default()
                .join(format!(".{name}"));
            let home_input: String = Input::new()
                .with_prompt("Codex HOME directory")
                .default(default.display().to_string())
                .interact_text()?;
            let home = PathBuf::from(home_input);
            if store.aliases.iter().any(|a| a.name == name) {
                bail!("alias already exists");
            }
            println!(
                "Add shell alias `alias {name}='aps alias {name}'` to your shell startup file?"
            );
            if dialoguer::Confirm::new().default(true).interact()? {
                fs::create_dir_all(&home)?;
                store.aliases.push(Alias {
                    name: name.clone(),
                    home,
                });
                save_store(store)?;
                append_shell_alias(&name)?;
                println!("Added {name}. Restart your shell or run `aps alias {name}`.");
            }
            Ok(0)
        }
    }
}
fn launch_alias(store: &Store, name: &str, args: &[String]) -> Result<u8> {
    let a = store
        .aliases
        .iter()
        .find(|a| a.name == name)
        .ok_or_else(|| anyhow!("unknown alias: {name}"))?;
    fs::create_dir_all(&a.home)?;
    if args.is_empty() {
        return run_codex(&[], Some(&a.home), active_provider(store));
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
    let line = format!("\nalias {name}='aps alias {name}'\n");
    use std::io::Write;
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(rc)?
        .write_all(line.as_bytes())?;
    Ok(())
}
fn run_codex(args: &[&str], home: Option<&Path>, provider: Option<&Provider>) -> Result<u8> {
    let mut c = Command::new("codex");
    c.args(args);
    if let Some(h) = home {
        c.env("CODEX_HOME", h);
    }
    if let Some(p) = provider {
        c.env("OPENAI_BASE_URL", &p.base_url)
            .env("OPENAI_API_KEY", &p.api_key);
    }
    let status = c
        .status()
        .context("could not run `codex`; ensure Codex CLI is installed and on PATH")?;
    Ok(status.code().unwrap_or(1) as u8)
}
fn config_path() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .ok_or_else(|| anyhow!("cannot find user config directory"))?
        .join("aps")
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
fn active_provider(store: &Store) -> Option<&Provider> {
    store
        .current_provider
        .as_deref()
        .and_then(|id| store.providers.iter().find(|p| p.id == id))
}
