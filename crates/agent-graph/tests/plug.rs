use std::fs;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_agent-graph");

fn root() -> (TempDir, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().canonicalize().unwrap();
    (tmp, path)
}

fn run_with_path(home: &Path, path: &str, args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("PATH", path)
        .current_dir(home)
        .output()
        .unwrap()
}

fn run(home: &Path, args: &[&str]) -> Output {
    run_with_path(home, "/usr/bin", args)
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// Two skills of an older `plug`, its manifest, and a skill of the user.
fn old_skills(root: &Path) {
    for name in ["graph-up", "graph-down", "graph-mine"] {
        write(&root.join(name).join("SKILL.md"), "x");
    }
    write(
        &root.join(".agent-graph-plug"),
        "graph-up\ngraph-down\ngraph-gone\nother\n../graph-escape\n",
    );
    write(&root.join("other/SKILL.md"), "x");
}

#[test]
fn plug_registers_with_each_detected_agent_and_unplug_restores_the_configs() {
    let (_tmp, home) = root();
    for dir in [".claude", ".cursor", ".gemini/antigravity-cli"] {
        fs::create_dir_all(home.join(dir)).unwrap();
    }
    write(&home.join(".codex/config.toml"), "model = \"o5\"\n");
    write(
        &home.join(".config/opencode/opencode.json"),
        "{\"theme\": \"x\"}",
    );
    write(&home.join(".pi/agent/settings.json"), "{}");
    write(&home.join(".claude.json"), r#"{"b": 1, "a": {"c": 2}}"#);

    for _ in 0..2 {
        let out = run(&home, &["plug"]);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(stdout(&out).lines().count(), 6, "{}", stdout(&out));
    }

    let entry = json!({"command": BIN, "args": ["mcp"]});
    let claude = read_json(&home.join(".claude.json"));
    assert_eq!(claude["mcpServers"]["agent-graph"], entry);
    assert_eq!(
        read_json(&home.join(".cursor/mcp.json"))["mcpServers"]["agent-graph"],
        entry
    );
    let opencode = read_json(&home.join(".config/opencode/opencode.json"));
    assert_eq!(
        opencode["mcp"]["agent-graph"]["command"],
        json!([BIN, "mcp"])
    );
    let codex = fs::read_to_string(home.join(".codex/config.toml")).unwrap();
    assert!(codex.contains("[mcp_servers.agent-graph]"), "{codex}");
    let pi = fs::read_to_string(home.join(".pi/agent/extensions/agent-graph/index.ts")).unwrap();
    assert!(pi.contains(&format!("const BIN = '{BIN}';")), "{pi}");
    let grants = read_json(&home.join(".gemini/antigravity-cli/settings.json"));
    let grants = grants["permissions"]["allow"].as_array().unwrap();
    assert!(
        grants.contains(&json!("mcp(agent-graph_agent-graph/graph_join)")),
        "{grants:?}"
    );

    assert!(run(&home, &["unplug"]).status.success());
    assert_eq!(
        fs::read_to_string(home.join(".claude.json")).unwrap(),
        "{\n  \"b\": 1,\n  \"a\": {\n    \"c\": 2\n  }\n}\n",
        "the other keys and their order stay"
    );
    assert_eq!(
        fs::read_to_string(home.join(".codex/config.toml")).unwrap(),
        "model = \"o5\"\n"
    );
    assert!(!home.join(".pi/agent/extensions/agent-graph").exists());
}

#[test]
fn plug_removes_only_the_skills_that_the_manifest_lists() {
    let (_tmp, home) = root();
    let skills = home.join(".claude/skills");
    old_skills(&skills);
    let source = home.join("repo/graph-gone");
    write(&source.join("SKILL.md"), "source");
    symlink(&source, skills.join("graph-gone")).unwrap();

    let out = run(&home, &["plug"]);

    assert!(
        stdout(&out).contains("removed\tclaude-code\t3 old skills"),
        "{out:?}"
    );
    for name in ["graph-up", "graph-down", ".agent-graph-plug"] {
        assert!(!skills.join(name).exists(), "{name}");
    }
    assert!(skills.join("graph-gone").symlink_metadata().is_err());
    assert!(
        source.join("SKILL.md").exists(),
        "the target of a link stays"
    );
    for name in ["graph-mine", "other"] {
        assert!(skills.join(name).exists(), "{name}");
    }
}

#[test]
fn a_broken_config_fails_alone_and_keeps_its_skills() {
    let (_tmp, home) = root();
    write(&home.join(".claude.json"), "{ not json");
    old_skills(&home.join(".claude/skills"));
    fs::create_dir_all(home.join(".cursor")).unwrap();

    let out = run(&home, &["plug"]);

    assert!(!out.status.success());
    assert!(stdout(&out).contains("failed\tclaude-code\t"), "{out:?}");
    assert!(stdout(&out).contains("installed\tcursor\t"), "{out:?}");
    assert_eq!(
        fs::read_to_string(home.join(".claude.json")).unwrap(),
        "{ not json"
    );
    assert!(home.join(".claude/skills/graph-up").exists());
}

#[test]
fn the_first_command_of_an_installed_binary_moves_the_old_skills_to_the_server() {
    let (_tmp, home) = root();
    old_skills(&home.join(".claude/skills"));
    fs::create_dir_all(home.join(".cursor")).unwrap();

    // A build in a checkout is not on PATH, so it leaves the user's setup alone.
    assert!(run(&home, &["name"]).status.success());
    assert!(home.join(".claude/skills/graph-up").exists());

    let bin = home.join("bin");
    fs::create_dir_all(&bin).unwrap();
    symlink(BIN, bin.join("agent-graph")).unwrap();
    let out = run_with_path(&home, bin.to_str().unwrap(), &["name"]);

    assert_eq!(
        stdout(&out).trim().len(),
        7,
        "only the output of the command: {out:?}"
    );
    assert!(!home.join(".claude/skills/graph-up").exists());
    let command = &read_json(&home.join(".claude.json"))["mcpServers"]["agent-graph"]["command"];
    assert_eq!(command, bin.join("agent-graph").to_str().unwrap());
    assert!(
        !home.join(".cursor/mcp.json").exists(),
        "cursor had no old skill"
    );
}

/// Every file and folder below `dir`, with the content of each file.
fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_symlink() || path.is_file() {
            entries.push((path.clone(), fs::read(&path).unwrap_or_default()));
        } else {
            entries.push((path.clone(), Vec::new()));
            entries.extend(tree(&path));
        }
    }
    entries.sort();
    entries
}

#[test]
fn the_start_of_the_mcp_server_moves_no_skills_and_prints_only_the_protocol() {
    let (_tmp, home) = root();
    old_skills(&home.join(".claude/skills"));
    write(&home.join(".claude.json"), "{}");
    let bin = home.join("bin");
    fs::create_dir_all(&bin).unwrap();
    symlink(BIN, bin.join("agent-graph")).unwrap();
    let before = tree(&home);

    let mut server = Command::new(BIN)
        .arg("mcp")
        .env_clear()
        .env("HOME", &home)
        .env("PATH", &bin)
        .current_dir(&home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let initialize = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "test", "version": "0"}
    }});
    // The server ends when its input closes.
    writeln!(server.stdin.take().unwrap(), "{initialize}").unwrap();
    let out = server.wait_with_output().unwrap();

    let lines = stdout(&out);
    assert!(!lines.is_empty(), "{out:?}");
    for line in lines.lines() {
        let message: Value = serde_json::from_str(line).unwrap();
        assert_eq!(message["jsonrpc"], "2.0", "{line}");
    }
    assert_eq!(tree(&home), before);
}

/// The variable, the folder that it names, and the skills and the config of
/// the profile below `$HOME`.
const MOVED: [(&str, &str, &str, &str); 3] = [
    (
        "CLAUDE_CONFIG_DIR",
        "claude",
        ".claude/skills",
        ".claude.json",
    ),
    ("CODEX_HOME", "codex", ".codex/skills", ".codex/config.toml"),
    (
        "PI_CODING_AGENT_DIR",
        "pi",
        ".pi/agent/skills",
        ".pi/agent/extensions/agent-graph/index.ts",
    ),
];

/// The config of each moved profile, below the folder of its variable.
const MOVED_CONFIGS: [&str; 3] = [
    "claude/.claude.json",
    "codex/config.toml",
    "pi/extensions/agent-graph/index.ts",
];

/// Run `args` with each agent moved to a folder below `home/moved`.
fn run_moved(home: &Path, path: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(BIN);
    command
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("PATH", path)
        .current_dir(home);
    for (variable, dir, ..) in MOVED {
        command.env(variable, home.join("moved").join(dir));
    }
    command.output().unwrap()
}

/// The old skills of both profiles, and a key of the user in `.claude.json`.
fn old_skills_of_both_profiles(home: &Path) {
    for (_, dir, skills, _) in MOVED {
        old_skills(&home.join("moved").join(dir).join("skills"));
        old_skills(&home.join(skills));
    }
    write(&home.join(".claude.json"), r#"{"keep": 1}"#);
}

fn assert_both_profiles_moved_to_the_server(home: &Path) {
    for ((_, dir, skills, config), moved) in MOVED.into_iter().zip(MOVED_CONFIGS) {
        for root in [
            home.join("moved").join(dir).join("skills"),
            home.join(skills),
        ] {
            for name in ["graph-up", "graph-down", ".agent-graph-plug"] {
                assert!(!root.join(name).exists(), "{}", root.join(name).display());
            }
            assert!(root.join("other").exists());
        }
        for file in [home.join("moved").join(moved), home.join(config)] {
            let text = fs::read_to_string(&file).unwrap_or_default();
            assert!(text.contains("agent-graph"), "{}: {text}", file.display());
        }
    }
    assert_eq!(read_json(&home.join(".claude.json"))["keep"], 1);
}

#[test]
fn plug_finds_the_old_skills_in_home_when_the_environment_moves_an_agent() {
    let (_tmp, home) = root();
    old_skills_of_both_profiles(&home);

    let out = run_moved(&home, Path::new("/usr/bin"), &["plug"]);

    assert!(out.status.success(), "{out:?}");
    assert_both_profiles_moved_to_the_server(&home);
}

#[test]
fn the_first_command_writes_the_entry_of_each_profile_that_has_old_skills() {
    let (_tmp, home) = root();
    old_skills_of_both_profiles(&home);
    let bin = home.join("bin");
    fs::create_dir_all(&bin).unwrap();
    symlink(BIN, bin.join("agent-graph")).unwrap();

    let out = run_moved(&home, &bin, &["name"]);

    assert!(out.status.success(), "{out:?}");
    assert_both_profiles_moved_to_the_server(&home);
}

/// The variable can name the folder that is the default one: the skills are
/// then those of 2 configs.
#[test]
fn skills_that_2_configs_share_go_once_both_have_the_entry() {
    let (_tmp, home) = root();
    old_skills(&home.join(".claude/skills"));
    let out = Command::new(BIN)
        .args(["plug", "--agent", "claude-code"])
        .env_clear()
        .env("HOME", &home)
        .env("PATH", "/usr/bin")
        .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
        .current_dir(&home)
        .output()
        .unwrap();

    assert!(out.status.success(), "{out:?}");
    for config in [".claude.json", ".claude/.claude.json"] {
        let entry = &read_json(&home.join(config))["mcpServers"]["agent-graph"];
        assert_eq!(entry["args"], json!(["mcp"]), "{config}");
    }
    assert!(!home.join(".claude/skills/graph-up").exists());
}

#[test]
fn unplug_touches_only_the_profile_of_the_environment() {
    let (_tmp, home) = root();
    for (_, _, skills, _) in MOVED {
        old_skills(&home.join(skills));
    }
    write(
        &home.join(".claude.json"),
        r#"{"mcpServers": {"agent-graph": {}}}"#,
    );

    let out = run_moved(&home, Path::new("/usr/bin"), &["unplug"]);

    assert!(out.status.success(), "{out:?}");
    assert!(home.join(".claude/skills/graph-up").exists());
    assert_eq!(
        read_json(&home.join(".claude.json"))["mcpServers"]["agent-graph"],
        json!({})
    );
}

#[test]
fn unplug_goes_on_after_a_broken_config_and_ends_with_a_failure() {
    let (_tmp, home) = root();
    write(&home.join(".claude.json"), "{ not json");
    old_skills(&home.join(".claude/skills"));
    write(
        &home.join(".cursor/mcp.json"),
        r#"{"mcpServers": {"agent-graph": {}}}"#,
    );

    let out = run(&home, &["unplug"]);

    assert!(!out.status.success());
    assert!(stdout(&out).contains("failed\tclaude-code\t"), "{out:?}");
    assert!(stdout(&out).contains("removed\tcursor\t"), "{out:?}");
    assert_eq!(stdout(&out).lines().count(), 7, "one line per agent");
    assert_eq!(read_json(&home.join(".cursor/mcp.json")), json!({}));
    assert!(home.join(".claude/skills/graph-up").exists());
}

#[test]
fn plug_skips_a_named_agent_that_is_not_on_the_machine() {
    let (_tmp, home) = root();
    let out = run(&home, &["plug", "--agent", "codex", "--agent", "codex"]);
    assert!(out.status.success());
    assert_eq!(stdout(&out), "skipped\tcodex\tnot detected\n");
}
