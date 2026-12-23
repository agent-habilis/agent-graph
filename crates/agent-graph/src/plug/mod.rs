//! `plug` and `unplug`: register the `agent-graph mcp` server with each agent
//! harness, or take it out. Ported from agent-knowledge.
//!
//! Each harness keeps its own config: an entry in a JSON or TOML file, a plugin
//! folder (agy, which also needs a grant per tool so that it does not ask before
//! each call), or an extension (pi, which reads no MCP config). `plug` writes
//! only our entry and keeps every other key.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, value};

/// The name of our entry in every config.
const SERVER: &str = "agent-graph";
const BIN_PLACEHOLDER: &str = "{{AGENT_GRAPH_BIN}}";
const PI_EXTENSION: &str = include_str!("pi/index.ts");
const AGY_PLUGIN_JSON: &str = include_str!("agy/plugin.json");
const AGY_MCP_CONFIG: &str = include_str!("agy/mcp_config.json");
/// agy names a plugin's server `<plugin folder>_<server>`.
const AGY_SERVER: &str = "agent-graph_agent-graph";
/// The file in a skills folder that lists the skills which an older `plug`
/// copied there.
const SKILLS_MANIFEST: &str = ".agent-graph-plug";
/// The prefixes that those skills had. A changed manifest must not remove
/// another folder.
const SKILL_PREFIXES: [&str; 6] = ["graph-", "node-", "trait-", "template-", "role-", "team-"];

/// An agent harness that `plug` can register the server with. The names match the `plug` of agent-gossip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum Agent {
    #[value(name = "claude-code", alias = "claude")]
    ClaudeCode,
    Codex,
    Agy,
    #[value(name = "claude-desktop")]
    ClaudeDesktop,
    Pi,
    Cursor,
    #[value(name = "opencode")]
    OpenCode,
}

impl Agent {
    pub(crate) const ALL: [Agent; 7] = [
        Agent::ClaudeCode,
        Agent::Codex,
        Agent::Agy,
        Agent::ClaudeDesktop,
        Agent::Pi,
        Agent::Cursor,
        Agent::OpenCode,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Agent::ClaudeCode => "claude-code",
            Agent::Codex => "codex",
            Agent::Agy => "agy",
            Agent::ClaudeDesktop => "claude-desktop",
            Agent::Pi => "pi",
            Agent::Cursor => "cursor",
            Agent::OpenCode => "opencode",
        }
    }
}

/// Where each harness keeps what `plug` writes, resolved from the environment once.
pub(crate) struct Homes {
    home: PathBuf,
    claude: Option<PathBuf>,
    codex: Option<PathBuf>,
    pi: Option<PathBuf>,
}

impl Homes {
    /// `env` reads an environment variable, so tests resolve paths without touching the process environment.
    pub(crate) fn from_env(env: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let set = |key: &str| {
            env(key)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let Some(home) = set("HOME") else {
            bail!("HOME is not set")
        };
        Ok(Self {
            home,
            claude: set("CLAUDE_CONFIG_DIR"),
            codex: set("CODEX_HOME"),
            pi: set("PI_CODING_AGENT_DIR"),
        })
    }

    /// The agent's own folder. It exists when the agent is on this machine.
    fn agent_dir(&self, agent: Agent) -> PathBuf {
        match agent {
            Agent::ClaudeCode => self
                .claude
                .clone()
                .unwrap_or_else(|| self.home.join(".claude")),
            Agent::Codex => self
                .codex
                .clone()
                .unwrap_or_else(|| self.home.join(".codex")),
            Agent::Agy => self.home.join(".gemini/antigravity-cli"),
            Agent::ClaudeDesktop => self.home.join(CLAUDE_DESKTOP_DIR),
            Agent::Pi => self
                .pi
                .clone()
                .unwrap_or_else(|| self.home.join(".pi/agent")),
            Agent::Cursor => self.home.join(".cursor"),
            Agent::OpenCode => self.home.join(".config/opencode"),
        }
    }

    pub(crate) fn detected(&self, agent: Agent) -> bool {
        self.agent_dir(agent).is_dir()
    }

    /// What `plug` writes for `agent`.
    pub(crate) fn integration(&self, agent: Agent) -> Integration {
        let dir = self.agent_dir(agent);
        match agent {
            // Claude Code keeps user-scope MCP servers in `.claude.json`: in `$HOME`, or in `CLAUDE_CONFIG_DIR`
            // when that is set.
            Agent::ClaudeCode => {
                let file = match &self.claude {
                    Some(config) => config.join(".claude.json"),
                    None => self.home.join(".claude.json"),
                };
                Integration::Json(file)
            }
            Agent::Codex => Integration::Toml(dir.join("config.toml")),
            Agent::ClaudeDesktop => Integration::Json(dir.join("claude_desktop_config.json")),
            Agent::Agy => Integration::AgyPlugin {
                plugin: self.home.join(".gemini/config/plugins").join(SERVER),
                settings: dir.join("settings.json"),
            },
            Agent::Pi => Integration::PiExtension(dir.join("extensions").join(SERVER)),
            Agent::Cursor => Integration::Json(dir.join("mcp.json")),
            Agent::OpenCode => {
                let commented = dir.join("opencode.jsonc");
                let file = if commented.is_file() {
                    commented
                } else {
                    dir.join("opencode.json")
                };
                Integration::OpenCode(file)
            }
        }
    }

    /// The skills folder of `agent` in this profile.
    fn skills(&self, agent: Agent) -> PathBuf {
        self.agent_dir(agent).join("skills")
    }

    /// The profile below `$HOME`: the one of an agent that runs without the
    /// variables that move it. An older `plug` wrote its skills there,
    /// whatever the environment said.
    fn below_home(&self) -> Homes {
        Homes {
            home: self.home.clone(),
            claude: None,
            codex: None,
            pi: None,
        }
    }

    /// The profiles of `agent` that have old skills, of `self` and of the one
    /// below `$HOME`. Each profile has its own skills and its own config.
    fn retired_profiles<'homes>(
        &'homes self,
        below_home: &'homes Homes,
        agent: Agent,
    ) -> Vec<&'homes Homes> {
        let mut profiles = vec![self];
        if below_home.integration(agent) != self.integration(agent) {
            profiles.push(below_home);
        }
        profiles.retain(|profile| profile.has_retired_skills(agent));
        profiles
    }

    /// Remove the retired skills from `agent`. Returns how many there were.
    fn remove_retired_skills(&self, agent: Agent) -> Result<usize> {
        remove_listed_skills(&self.skills(agent))
    }

    fn has_retired_skills(&self, agent: Agent) -> bool {
        self.skills(agent).join(SKILLS_MANIFEST).is_file()
    }
}

/// Remove the skills that the manifest in `root` lists, then the manifest.
/// Returns how many skills there were.
fn remove_listed_skills(root: &Path) -> Result<usize> {
    let manifest = root.join(SKILLS_MANIFEST);
    let listed = fs::read_to_string(&manifest).unwrap_or_default();
    let skills = listed.lines().filter(|name| {
        SKILL_PREFIXES.iter().any(|prefix| name.starts_with(prefix)) && !name.contains(['/', '\\'])
    });
    let mut removed = 0;
    for dir in skills.map(|name| root.join(name)) {
        // A link goes as a link: its target can be a source in a repo.
        let outcome = match dir.symlink_metadata() {
            Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(&dir),
            Ok(_) => fs::remove_file(&dir),
            Err(_) => continue,
        };
        outcome.with_context(|| format!("cannot remove {}", dir.display()))?;
        removed += 1;
    }
    // Last, so that a failure above leaves the list for the next run.
    match fs::remove_file(&manifest) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(error).with_context(|| format!("cannot remove {}", manifest.display()))
        }
        _ => Ok(removed),
    }
}

/// Claude Desktop keeps its config in the app-support folder of the OS.
#[cfg(target_os = "macos")]
const CLAUDE_DESKTOP_DIR: &str = "Library/Application Support/Claude";
#[cfg(not(target_os = "macos"))]
const CLAUDE_DESKTOP_DIR: &str = ".config/Claude";

/// The agents to plug into: the explicit ones without duplicates, else every detected agent.
pub(crate) fn selected(explicit: &[Agent], detected: impl Fn(Agent) -> bool) -> Vec<Agent> {
    if explicit.is_empty() {
        return Agent::ALL
            .into_iter()
            .filter(|&agent| detected(agent))
            .collect();
    }
    let mut agents = Vec::new();
    for &agent in explicit {
        if !agents.contains(&agent) {
            agents.push(agent);
        }
    }
    agents
}

/// What `plug` writes into one agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Integration {
    /// `{"mcpServers": {"agent-graph": {"command", "args"}}}` in a JSON file.
    Json(PathBuf),
    /// `{"mcp": {"agent-graph": {"type": "local", "command": [...]}}}` in a JSON file.
    OpenCode(PathBuf),
    /// `[mcp_servers.agent-graph]` in a TOML file.
    Toml(PathBuf),
    /// A plugin folder with the server's config, plus a grant per tool in agy's settings.
    AgyPlugin { plugin: PathBuf, settings: PathBuf },
    /// An extension folder that registers the server.
    PiExtension(PathBuf),
}

impl Integration {
    /// The file or folder to show the user.
    pub(crate) fn path(&self) -> &Path {
        match self {
            Integration::Json(path)
            | Integration::OpenCode(path)
            | Integration::Toml(path)
            | Integration::PiExtension(path) => path,
            Integration::AgyPlugin { plugin, .. } => plugin,
        }
    }

    /// Write our entry, launching `bin`. Every other key and entry stays.
    pub(crate) fn install(&self, bin: &Bin, tools: &[String]) -> Result<()> {
        match self {
            Integration::Json(path) => {
                edit(path, |text| upsert_json(text, "mcpServers", launch(bin)))
            }
            Integration::OpenCode(path) => {
                edit(path, |text| upsert_json(text, "mcp", launch_open_code(bin)))
            }
            Integration::Toml(path) => edit(path, |text| upsert_toml(text, bin)),
            Integration::AgyPlugin { plugin, settings } => {
                write_atomic(&plugin.join("plugin.json"), AGY_PLUGIN_JSON)?;
                write_atomic(
                    &plugin.join("mcp_config.json"),
                    &AGY_MCP_CONFIG.replace(BIN_PLACEHOLDER, bin.as_str()),
                )?;
                edit(settings, |text| set_agy_grants(text, tools))
            }
            Integration::PiExtension(dir) => write_atomic(
                &dir.join("index.ts"),
                &PI_EXTENSION.replace(BIN_PLACEHOLDER, bin.as_str()),
            ),
        }
    }

    /// Whether our entry is there, read from the disk.
    fn has_entry(&self) -> Result<bool> {
        let read = |path: &Path| read_optional(path).map(Option::unwrap_or_default);
        let in_json = |path: &Path, key: &str| -> Result<bool> {
            Ok(parse_json(&read(path)?)?
                .get(key)
                .is_some_and(|servers| servers.get(SERVER).is_some()))
        };
        match self {
            Integration::Json(path) => in_json(path, "mcpServers"),
            Integration::OpenCode(path) => in_json(path, "mcp"),
            Integration::Toml(path) => Ok(parse_toml(&read(path)?)?
                .get("mcp_servers")
                .and_then(Item::as_table_like)
                .is_some_and(|servers| servers.contains_key(SERVER))),
            Integration::AgyPlugin { plugin, .. } => Ok(plugin.join("mcp_config.json").is_file()),
            Integration::PiExtension(dir) => Ok(dir.join("index.ts").is_file()),
        }
    }

    /// Take our entry out. Returns whether there was one.
    pub(crate) fn remove(&self) -> Result<bool> {
        match self {
            Integration::Json(path) => edit_existing(path, |text| remove_json(text, "mcpServers")),
            Integration::OpenCode(path) => edit_existing(path, |text| remove_json(text, "mcp")),
            Integration::Toml(path) => edit_existing(path, remove_toml),
            Integration::AgyPlugin { plugin, settings } => {
                let had_plugin = remove_dir(plugin)?;
                let had_grants = edit_existing(settings, |text| remove_agy_grants(text).map(Some))?;
                Ok(had_plugin || had_grants)
            }
            Integration::PiExtension(dir) => remove_dir(dir),
        }
    }
}

/// An absolute path to this binary that survives an upgrade, and that goes into a JSON, TOML, or
/// single-quoted TypeScript string unescaped.
///
/// Homebrew runs a binary from its versioned Cellar folder, which the next upgrade deletes. The path that
/// `PATH` reaches it by (the `/opt/homebrew/bin` symlink, or `~/.cargo/bin`) keeps working, so that one wins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bin(String);

impl Bin {
    pub(crate) fn resolve() -> Result<Self> {
        let exe = std::env::current_exe().context("cannot find the running binary")?;
        let path_var = std::env::var_os("PATH").unwrap_or_default();
        Self::new(&installed_path(&exe, &path_var).unwrap_or(exe))
    }

    pub(crate) fn new(path: &Path) -> Result<Self> {
        if !path.is_absolute() {
            bail!("the binary path {} is not absolute", path.display());
        }
        let Some(text) = path.to_str() else {
            bail!("the binary path {} is not UTF-8", path.display())
        };
        if let Some(bad) = text
            .chars()
            .find(|letter| matches!(letter, '"' | '\'' | '\\') || letter.is_control())
        {
            bail!(
                "the binary path {text} holds {bad:?}, which a config string cannot hold unescaped"
            );
        }
        Ok(Self(text.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// The first `agent-graph` on `path_var` that resolves to `exe`. `None` for a
/// build that is not installed.
fn installed_path(exe: &Path, path_var: &OsStr) -> Option<PathBuf> {
    let target = exe.canonicalize().ok()?;
    let name = exe.file_name()?;
    std::env::split_paths(path_var)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| {
            candidate
                .canonicalize()
                .is_ok_and(|resolved| resolved == target)
        })
}

fn launch(bin: &Bin) -> Map<String, Value> {
    let mut entry = Map::new();
    entry.insert("command".to_owned(), json!(bin.as_str()));
    entry.insert("args".to_owned(), json!(["mcp"]));
    entry
}

fn launch_open_code(bin: &Bin) -> Map<String, Value> {
    let mut entry = Map::new();
    entry.insert("type".to_owned(), json!("local"));
    entry.insert("command".to_owned(), json!([bin.as_str(), "mcp"]));
    entry.insert("enabled".to_owned(), json!(true));
    entry
}

fn parse_json(text: &str) -> Result<Map<String, Value>> {
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    serde_json::from_str(text).context("the config is not a JSON object")
}

fn json_text(config: &Map<String, Value>) -> Result<String> {
    let mut text = serde_json::to_string_pretty(config)?;
    text.push('\n');
    Ok(text)
}

fn upsert_json(text: &str, key: &str, launch: Map<String, Value>) -> Result<String> {
    let mut config = parse_json(text)?;
    let servers = config.entry(key).or_insert_with(|| json!({}));
    let Value::Object(servers) = servers else {
        bail!("`{key}` is not an object")
    };
    let entry = servers.entry(SERVER).or_insert_with(|| json!({}));
    let Value::Object(entry) = entry else {
        bail!("the {SERVER} entry is not an object")
    };
    // Only the launch keys are ours, so a user's `env` in the entry stays.
    entry.extend(launch);
    json_text(&config)
}

/// `None` when there was no entry to remove.
fn remove_json(text: &str, key: &str) -> Result<Option<String>> {
    let mut config = parse_json(text)?;
    let Some(Value::Object(servers)) = config.get_mut(key) else {
        return Ok(None);
    };
    if servers.remove(SERVER).is_none() {
        return Ok(None);
    }
    if servers.is_empty() {
        config.remove(key);
    }
    json_text(&config).map(Some)
}

fn parse_toml(text: &str) -> Result<DocumentMut> {
    text.parse().context("the config is not valid TOML")
}

fn upsert_toml(text: &str, bin: &Bin) -> Result<String> {
    let mut doc = parse_toml(text)?;
    if !doc.contains_key("mcp_servers") {
        // Implicit, so the file gains `[mcp_servers.agent-graph]` alone, with no empty `[mcp_servers]`.
        let mut servers = Table::new();
        servers.set_implicit(true);
        doc.insert("mcp_servers", Item::Table(servers));
    }
    // `mcp_servers = { ... }` is valid too, and a new entry in it is inline like its siblings.
    let inline = doc.get("mcp_servers").is_some_and(Item::is_inline_table);
    let servers = doc
        .get_mut("mcp_servers")
        .and_then(Item::as_table_like_mut)
        .context("`mcp_servers` is not a table")?;
    if servers.get(SERVER).is_none() {
        let fresh = if inline {
            value(InlineTable::new())
        } else {
            Item::Table(Table::new())
        };
        servers.insert(SERVER, fresh);
    }
    let entry = servers
        .get_mut(SERVER)
        .and_then(Item::as_table_like_mut)
        .with_context(|| format!("the {SERVER} entry is not a table"))?;
    entry.insert("command", value(bin.as_str()));
    entry.insert("args", value(Array::from_iter(["mcp"])));
    Ok(doc.to_string())
}

fn remove_toml(text: &str) -> Result<Option<String>> {
    let mut doc = parse_toml(text)?;
    let Some(servers) = doc.get_mut("mcp_servers").and_then(Item::as_table_like_mut) else {
        return Ok(None);
    };
    if servers.remove(SERVER).is_none() {
        return Ok(None);
    }
    if servers.is_empty() {
        doc.remove("mcp_servers");
    }
    Ok(Some(doc.to_string()))
}

/// agy asks before every MCP tool call, and a grant in its `settings.json` is the one thing that stops it. It
/// takes no wildcard, so each tool gets its own `mcp(<server>/<tool>)` entry in `permissions.allow`.
fn set_agy_grants(text: &str, tools: &[String]) -> Result<String> {
    let mut config = parse_json(text)?;
    let permissions = config.entry("permissions").or_insert_with(|| json!({}));
    let Value::Object(permissions) = permissions else {
        bail!("`permissions` is not an object")
    };
    let allow = permissions.entry("allow").or_insert_with(|| json!([]));
    let Value::Array(allow) = allow else {
        bail!("`permissions.allow` is not a list")
    };
    // Ours that name a tool the server no longer has go, so the list never grows stale.
    allow.retain(|grant| !grant.as_str().is_some_and(is_agy_grant));
    allow.extend(
        tools
            .iter()
            .map(|tool| json!(format!("mcp({AGY_SERVER}/{tool})"))),
    );
    json_text(&config)
}

fn remove_agy_grants(text: &str) -> Result<String> {
    let mut config = parse_json(text)?;
    if let Some(Value::Object(permissions)) = config.get_mut("permissions") {
        if let Some(Value::Array(allow)) = permissions.get_mut("allow") {
            allow.retain(|grant| !grant.as_str().is_some_and(is_agy_grant));
            if allow.is_empty() {
                permissions.remove("allow");
            }
        }
        if permissions.is_empty() {
            config.remove("permissions");
        }
    }
    json_text(&config)
}

fn is_agy_grant(grant: &str) -> bool {
    grant.starts_with(&format!("mcp({AGY_SERVER}/"))
}

/// Rewrite `path` with `change`, a missing file read as empty.
fn edit(path: &Path, change: impl FnOnce(&str) -> Result<String>) -> Result<()> {
    let text = read_optional(path)?.unwrap_or_default();
    let updated = change(&text).with_context(|| format!("cannot edit {}", path.display()))?;
    write_atomic(path, &updated)
}

/// Rewrite `path` with `change` if it exists and `change` finds something to change. Returns whether it did.
fn edit_existing(path: &Path, change: impl FnOnce(&str) -> Result<Option<String>>) -> Result<bool> {
    let Some(text) = read_optional(path)? else {
        return Ok(false);
    };
    match change(&text).with_context(|| format!("cannot edit {}", path.display()))? {
        Some(updated) if updated != text => write_atomic(path, &updated).map(|()| true),
        Some(_) | None => Ok(false),
    }
}

fn read_optional(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

fn remove_dir(dir: &Path) -> Result<bool> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("cannot remove {}", dir.display())),
    }
}

/// Write through a temp file and a rename, so a crash never leaves half a config. A symlinked config (a
/// dotfiles repo) is written at its target, so the link stays.
fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let target = if path.is_symlink() {
        // A dangling link names a dotfile that is not there: writing would replace the link with a plain file.
        path.canonicalize()
            .with_context(|| format!("{} is a symlink to a missing file", path.display()))?
    } else {
        path.to_path_buf()
    };
    let parent = target.parent().context("a config path has a folder")?;
    fs::create_dir_all(parent).with_context(|| format!("cannot make {}", parent.display()))?;
    let mut staged = tempfile::Builder::new()
        .prefix(".agent-graph-")
        .tempfile_in(parent)
        .with_context(|| format!("cannot write in {}", parent.display()))?;
    staged.write_all(text.as_bytes())?;
    if let Ok(metadata) = fs::metadata(&target) {
        fs::set_permissions(staged.path(), metadata.permissions())?;
    }
    staged
        .persist(&target)
        .with_context(|| format!("cannot write {}", target.display()))?;
    Ok(())
}

/// Register the server with each of `agents`, or with each detected agent. One
/// broken config does not stop the others.
pub(crate) fn plug(agents: &[Agent], stdout: &mut impl Write) -> Result<()> {
    let homes = Homes::from_env(|key| std::env::var(key).ok())?;
    let bin = Bin::resolve()?;
    let mut failed = 0;
    for agent in selected(agents, |agent| homes.detected(agent)) {
        let label = agent.label();
        if !homes.detected(agent) {
            writeln!(stdout, "skipped\t{label}\tnot detected")?;
            continue;
        }
        // The profile of the environment gets the server. The one below
        // `$HOME` gets it too when it has old skills, which go only then.
        let below_home = homes.below_home();
        let mut profiles = homes.retired_profiles(&below_home, agent);
        profiles.retain(|profile| profile.integration(agent) != homes.integration(agent));
        profiles.insert(0, &homes);
        match install(&profiles, agent, &bin) {
            Ok(retired) => {
                let integration = homes.integration(agent);
                writeln!(
                    stdout,
                    "installed\t{label}\t{}",
                    integration.path().display()
                )?;
                if retired > 0 {
                    writeln!(stdout, "removed\t{label}\t{retired} old skills")?;
                }
            }
            Err(error) => {
                failed += 1;
                writeln!(stdout, "failed\t{label}\t{error:#}")?;
            }
        }
    }
    if failed > 0 {
        bail!("{failed} agents failed");
    }
    Ok(())
}

/// Write the entry into each profile, then remove the old skills of each. The
/// skills go only once the server is in, so that no agent is left with
/// neither, and 2 profiles can share a skills folder.
fn install(profiles: &[&Homes], agent: Agent, bin: &Bin) -> Result<usize> {
    for profile in profiles {
        profile
            .integration(agent)
            .install(bin, &crate::mcp::tool_names())?;
    }
    let mut removed = 0;
    for profile in profiles {
        removed += retire(profile, agent)?;
    }
    Ok(removed)
}

/// Another program can write the config at the same time, so it is read
/// again. Without our entry the old skills stay, and the next command tries
/// again.
fn retire(homes: &Homes, agent: Agent) -> Result<usize> {
    let integration = homes.integration(agent);
    if !integration.has_entry()? {
        bail!(
            "{} has no {SERVER} entry after the write: another program wrote it, run plug again",
            integration.path().display()
        );
    }
    homes.remove_retired_skills(agent)
}

/// Take the server, and the skills of older versions, out of each of `agents`,
/// or out of each agent. One broken config does not stop the others.
pub(crate) fn unplug(agents: &[Agent], stdout: &mut impl Write) -> Result<()> {
    let homes = Homes::from_env(|key| std::env::var(key).ok())?;
    let mut failed = 0;
    for agent in selected(agents, |_| true) {
        let label = agent.label();
        match uninstall(&homes, agent) {
            Ok(removed) => {
                let state = if removed { "removed" } else { "skipped" };
                let integration = homes.integration(agent);
                writeln!(stdout, "{state}\t{label}\t{}", integration.path().display())?;
            }
            Err(error) => {
                failed += 1;
                writeln!(stdout, "failed\t{label}\t{error:#}")?;
            }
        }
    }
    if failed > 0 {
        bail!("{failed} agents failed");
    }
    Ok(())
}

/// Returns whether there was something to remove. The skills stay when the
/// config cannot be edited.
fn uninstall(homes: &Homes, agent: Agent) -> Result<bool> {
    let removed = homes.integration(agent).remove()?;
    let retired = homes.remove_retired_skills(agent)?;
    Ok(removed || retired > 0)
}

/// Move an install of the old skills to the server. Homebrew cannot write to
/// `$HOME`, so the first command of an upgraded binary does it: the old skills
/// call one. `mcp` does not run it: a harness that starts the server has the
/// entry already. It touches only an agent that has the manifest of those skills, and
/// it says nothing, because the command that runs owns the output. After a
/// failure, the next command tries again.
pub(crate) fn migrate() {
    let Ok(homes) = Homes::from_env(|key| std::env::var(key).ok()) else {
        return;
    };
    let below_home = homes.below_home();
    let retired: Vec<(Agent, Vec<&Homes>)> = Agent::ALL
        .into_iter()
        .map(|agent| (agent, homes.retired_profiles(&below_home, agent)))
        .filter(|(_, profiles)| !profiles.is_empty())
        .collect();
    if retired.is_empty() {
        return;
    }
    // A build in a checkout must not write itself into the config of the user.
    let (Ok(exe), Some(path_var)) = (std::env::current_exe(), std::env::var_os("PATH")) else {
        return;
    };
    let Some(Ok(bin)) = installed_path(&exe, &path_var).map(|path| Bin::new(&path)) else {
        return;
    };
    for (agent, profiles) in retired {
        let _ = install(&profiles, agent, &bin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Claude Code writes `.claude.json` too, and it can write its own copy
    /// over ours right after `plug`.
    #[test]
    fn the_old_skills_stay_while_the_config_has_no_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().to_str().unwrap().to_owned();
        let homes = Homes::from_env(|key| (key == "HOME").then(|| home.clone())).unwrap();
        let skills = tmp.path().join(".claude/skills");
        fs::create_dir_all(skills.join("graph-up")).unwrap();
        fs::write(skills.join(SKILLS_MANIFEST), "graph-up\n").unwrap();
        let config = tmp.path().join(".claude.json");

        for lost in ["{}", r#"{"mcpServers": {"other": {}}}"#] {
            fs::write(&config, lost).unwrap();
            let error = retire(&homes, Agent::ClaudeCode).unwrap_err();
            assert!(
                error.to_string().contains("no agent-graph entry"),
                "{error}"
            );
            assert!(skills.join("graph-up").exists());
            assert!(skills.join(SKILLS_MANIFEST).exists());
        }

        fs::write(&config, r#"{"mcpServers": {"agent-graph": {}}}"#).unwrap();
        assert_eq!(retire(&homes, Agent::ClaudeCode).unwrap(), 1);
        assert!(!skills.join("graph-up").exists());
    }
}
