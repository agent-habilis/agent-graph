use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

/// A temp root, canonicalized so paths match what the binary prints on
/// macOS, where `/var` is a symlink to `/private/var`.
fn root() -> (TempDir, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().canonicalize().unwrap();
    (tmp, path)
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

const GRAPH_INDEX: &str = "---\ntype: Graph\ndescription: g\nscope: branch\n---\n";

fn node_dir(level: &Path, graph: &str, name: &str) -> PathBuf {
    level
        .join(".agent-graph/graphs")
        .join(graph)
        .join("nodes")
        .join(name)
}

/// Write `<graph>/index.md` and `<graph>/nodes/<name>/index.md` under
/// `level`, and return the node folder.
fn graph_node(level: &Path, graph: &str, name: &str, index: &str) -> PathBuf {
    write(
        &level
            .join(".agent-graph/graphs")
            .join(graph)
            .join("index.md"),
        GRAPH_INDEX,
    );
    let dir = node_dir(level, graph, name);
    write(&dir.join("index.md"), index);
    dir
}

/// Write the standalone node `<name>` in `.agent-graph/nodes/` under `level`,
/// and return its folder.
fn node(level: &Path, name: &str, index: &str) -> PathBuf {
    let dir = level.join(".agent-graph/nodes").join(name);
    write(&dir.join("index.md"), index);
    dir
}

fn index(description: &str, tags: Option<&str>, body: &str) -> String {
    let tags = tags
        .map(|list| format!("tags: {list}\n"))
        .unwrap_or_default();
    format!("---\ntype: Node\ndescription: {description}\n{tags}---\n{body}")
}

fn run(cwd: &Path, args: &[&str]) -> Output {
    fs::create_dir_all(cwd).unwrap();
    Command::new(env!("CARGO_BIN_EXE_agent-graph"))
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).unwrap()
}

fn line(name: &str, description: &str, tags: &str, dir: &Path) -> String {
    format!("{name}\t{description}\t{tags}\t{}\n", dir.display())
}

#[test]
fn node_list_shows_nodes_from_cwd_and_parents() {
    let (_tmp, root) = root();
    let outer = node(&root, "alpha", &index("outer node", None, "A\n"));
    let inner = node(&root.join("x"), "beta", &index("inner node", None, "B\n"));

    let out = run(&root.join("x/y"), &["node", "list"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        line("alpha", "outer node", "", &outer) + &line("beta", "inner node", "", &inner)
    );
}

#[test]
fn nearest_node_shadows_parent_node() {
    let (_tmp, root) = root();
    node(&root, "advisor", &index("outer", None, "outer body\n"));
    let inner = node(
        &root.join("x"),
        "advisor",
        &index("inner", None, "inner body\n"),
    );
    let cwd = root.join("x/y");

    let list = run(&cwd, &["node", "list"]);
    let get = run(&cwd, &["node", "up", "advisor"]);

    assert_eq!(stdout(&list), line("advisor", "inner", "", &inner));
    assert_eq!(stdout(&get), "inner body\n");
}

#[test]
fn node_list_warns_and_skips_invalid_node() {
    let (_tmp, root) = root();
    let ok = node(&root, "ok", &index("fine", None, ""));
    fs::create_dir_all(root.join(".agent-graph/nodes/no-index")).unwrap();
    node(
        &root,
        "wrong-type",
        "---\ntype: Note\ndescription: x\n---\n",
    );
    node(&root, "no-description", "---\ntype: Node\n---\n");
    node(
        &root,
        "block-tags",
        "---\ntype: Node\ndescription: x\ntags:\n  - a\n---\n",
    );

    let out = run(&root, &["node", "list"]);

    assert!(out.status.success());
    assert_eq!(stdout(&out), line("ok", "fine", "", &ok));
    let err = stderr(&out);
    for name in ["no-index", "wrong-type", "no-description", "block-tags"] {
        assert!(
            err.lines()
                .any(|warning| warning.starts_with("warning: ") && warning.contains(name)),
            "no warning for {name} in:\n{err}"
        );
    }
}

#[test]
fn node_list_prints_tags_column() {
    let (_tmp, root) = root();
    let dir = node(&root, "advisor", &index("d", Some("[review, go]"), ""));

    let out = run(&root, &["node", "list"]);

    assert_eq!(stdout(&out), line("advisor", "d", "review,go", &dir));
}

#[test]
fn node_list_filters_by_tag_regex() {
    let (_tmp, root) = root();
    let go = node(&root, "go-dev", &index("d", Some("[golang]"), ""));
    let mongo = node(&root, "mongo", &index("d", Some("[db, mongo]"), ""));
    node(&root, "rust", &index("d", Some("[rust]"), ""));
    node(&root, "untagged", &index("d", None, ""));

    let anchored = run(&root, &["node", "list", "--tag", "^go"]);
    let unanchored = run(&root, &["node", "list", "--tag", "go"]);

    assert_eq!(stdout(&anchored), line("go-dev", "d", "golang", &go));
    assert_eq!(
        stdout(&unanchored),
        line("go-dev", "d", "golang", &go) + &line("mongo", "d", "db,mongo", &mongo)
    );
}

#[test]
fn node_list_tag_filter_runs_after_shadowing() {
    let (_tmp, root) = root();
    node(&root, "advisor", &index("outer", Some("[x]"), ""));
    let inner = node(&root.join("a"), "advisor", &index("inner", Some("[y]"), ""));

    let parent_tag = run(&root.join("a"), &["node", "list", "--tag", "x"]);
    let inner_tag = run(&root.join("a"), &["node", "list", "--tag", "y"]);

    assert!(parent_tag.status.success());
    assert_eq!(stdout(&parent_tag), "");
    assert_eq!(stdout(&inner_tag), line("advisor", "inner", "y", &inner));
}

#[test]
fn node_list_invalid_tag_regex_exits_1() {
    let (_tmp, root) = root();

    let out = run(&root, &["node", "list", "--tag", "("]);

    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).starts_with("error: "), "{}", stderr(&out));
}

#[test]
fn node_up_prints_body_without_frontmatter() {
    let (_tmp, root) = root();
    node(
        &root,
        "advisor",
        &index("d", None, "# Advisor\n\nBe blunt.\n"),
    );

    let out = run(&root, &["node", "up", "advisor"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "# Advisor\n\nBe blunt.\n");
}

#[test]
fn node_up_expands_nested_includes() {
    let (_tmp, root) = root();
    let dir = node(&root, "advisor", &index("d", None, "A\n  @parts/b.md\nC\n"));
    write(&dir.join("parts/b.md"), "---\ntype: Note\n---\nB1\n@c.md\n");
    write(&dir.join("parts/c.md"), "C1\n");
    write(&dir.join("unused.md"), "never printed\n");

    let out = run(&root, &["node", "up", "advisor"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "A\nB1\nC1\nC\n");
}

#[test]
fn node_up_rejects_include_cycle() {
    let (_tmp, root) = root();
    let dir = node(&root, "advisor", &index("d", None, "@a.md\n"));
    write(&dir.join("a.md"), "@b.md\n");
    write(&dir.join("b.md"), "@a.md\n");

    let out = run(&root, &["node", "up", "advisor"]);

    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).starts_with("error: "), "{}", stderr(&out));
    assert!(stderr(&out).contains("cycle"), "{}", stderr(&out));
}

#[test]
fn node_up_rejects_include_outside_graph() {
    let (_tmp, root) = root();
    write(&root.join("outside.md"), "secret\n");
    node(
        &root,
        "relative",
        &index("d", None, "@../../../../outside.md\n"),
    );
    let absolute = format!("@{}\n", root.join("outside.md").display());
    node(&root, "absolute", &index("d", None, &absolute));

    for name in ["relative", "absolute"] {
        let out = run(&root, &["node", "up", name]);

        assert_eq!(out.status.code(), Some(1), "{name}");
        assert!(stderr(&out).starts_with("error: "), "{}", stderr(&out));
        assert!(!stdout(&out).contains("secret"), "{name}");
    }
}

#[test]
fn node_up_ignores_include_in_code_fence() {
    let (_tmp, root) = root();
    let body = "```md\n@missing.md\n```\n";
    node(&root, "advisor", &index("d", None, body));

    let out = run(&root, &["node", "up", "advisor"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), body);
}

#[test]
fn node_up_unknown_node_exits_1() {
    let (_tmp, root) = root();

    let out = run(&root, &["node", "up", "nope"]);

    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).starts_with("error: "), "{}", stderr(&out));
}

#[test]
fn node_up_prints_node_with_valid_boundaries() {
    let (_tmp, root) = root();
    let body = "# Worker\n\n## Boundaries\n\n- No `git merge`.\n- No file changes\n  outside the branch.\n\n## Tone\n\nBe brief.\n";
    node(&root, "worker", &index("d", None, body));

    let out = run(&root, &["node", "up", "worker"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), body);
}

#[test]
fn node_up_rejects_node_with_bad_boundaries() {
    let (_tmp, root) = root();
    node(
        &root,
        "empty",
        &index("d", None, "## Boundaries\n\n## Next\n"),
    );
    node(
        &root,
        "prose",
        &index("d", None, "## Boundaries\n\n- No merge.\nAlso be nice.\n"),
    );

    for name in ["empty", "prose"] {
        let out = run(&root, &["node", "up", name]);

        assert_eq!(out.status.code(), Some(1), "{name}");
        assert!(stderr(&out).contains("Boundaries"), "{}", stderr(&out));
    }
}

#[test]
fn node_list_warns_on_node_with_bad_boundaries() {
    let (_tmp, root) = root();
    let ok = node(
        &root,
        "ok",
        &index("fine", None, "## Boundaries\n- No merge.\n"),
    );
    node(&root, "empty", &index("d", None, "## Boundaries\n"));

    let out = run(&root, &["node", "list"]);

    assert!(out.status.success());
    assert_eq!(stdout(&out), line("ok", "fine", "", &ok));
    assert!(
        stderr(&out).contains("empty") && stderr(&out).contains("Boundaries"),
        "{}",
        stderr(&out)
    );
}

/// Every file under `defaults/`, as (path relative to `defaults/`, bytes).
fn defaults() -> Vec<(PathBuf, Vec<u8>)> {
    let out = tree(&Path::new(env!("CARGO_MANIFEST_DIR")).join("defaults"));
    assert!(!out.is_empty(), "no files in defaults/");
    out
}

/// Every file under `dir`, as (path relative to `dir`, bytes), sorted.
fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let relative = path.strip_prefix(root).unwrap().to_path_buf();
                out.push((relative, fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

#[test]
fn graph_init_writes_defaults_into_cwd() {
    let (_tmp, root) = root();

    let out = run(&root, &["graph", "init"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(tree(&root.join(".agent-graph")), defaults());
    let names: Vec<String> = stdout(&run(&root, &["node", "list"]))
        .lines()
        .map(|line| line.split('\t').next().unwrap().to_string())
        .collect();
    assert_eq!(names, ["advisor", "worker"]);
}

#[test]
fn graph_init_squad1_has_opus_leader_sonnet_workers_and_fable_advisor() {
    let (_tmp, root) = root();
    run(&root, &["graph", "init"]);

    let out = run(&root, &["graph", "nodes", "squad1"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "leader\tsquad1/leader\tlead\t1\topus\n\
         worker\tsquad1/worker\t-\t2\tsonnet\n\
         advisor\tsquad1/advisor\t-\t1\tfable\n"
    );
}

#[test]
fn graph_init_squad2_has_sonnet_leader_haiku_workers_and_opus_advisor() {
    let (_tmp, root) = root();
    run(&root, &["graph", "init"]);

    let out = run(&root, &["graph", "nodes", "squad2"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "leader\tsquad2/leader\tlead\t1\tsonnet\n\
         worker\tsquad2/worker\t-\t2\thaiku\n\
         advisor\tsquad2/advisor\t-\t1\topus\n"
    );
}

/// Copy the example graph `examples/graphs/<name>/` into
/// `<level>/.agent-graph/graphs/<name>/`.
fn example_graph(level: &Path, name: &str) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/graphs")
        .join(name);
    let files = tree(&src);
    assert!(!files.is_empty(), "no files in examples/graphs/{name}/");
    let dest = level.join(".agent-graph/graphs").join(name);
    for (relative, bytes) in files {
        let path = dest.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

#[test]
fn example_tribe_has_one_director_and_three_led_squads() {
    let (_tmp, root) = root();
    example_graph(&root, "tribe");

    let lint = run(&root, &["graph", "lint", "tribe"]);
    let out = run(&root, &["graph", "nodes", "tribe"]);

    assert!(lint.status.success(), "{}", stdout(&lint));
    assert_eq!(stdout(&lint), "");
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "director\ttribe/director\tlead\t1\topus\n\
         engineer\ttribe/engineer\tlead\t1\topus\n\
         core-dev\ttribe/core-dev\t-\t1\tsonnet\n\
         designer\ttribe/designer\tlead\t1\topus\n\
         ui-dev\ttribe/ui-dev\t-\t1\tsonnet\n\
         ui-checker\ttribe/ui-checker\t-\t1\thaiku\n\
         scientist\ttribe/scientist\tlead\t1\topus\n\
         runner\ttribe/runner\t-\t2\thaiku\n"
    );
}

#[test]
fn example_tribe_nodes_load() {
    let (_tmp, root) = root();
    example_graph(&root, "tribe");

    for line in stdout(&run(&root, &["graph", "nodes", "tribe"])).lines() {
        let node = line.split('\t').nth(1).unwrap();

        let out = run(&root, &["graph", "node-up", node]);

        assert!(out.status.success(), "{node}: {}", stderr(&out));
        assert!(stdout(&out).contains("## Tribe rules"), "{node}");
    }
}

#[test]
fn example_tribe_leads_find_their_traits_after_init() {
    let (_tmp, root) = root();
    run(&root, &["graph", "init"]);
    example_graph(&root, "tribe");

    for lead in ["engineer", "designer", "scientist"] {
        for name in ["review", "qa"] {
            let node = format!("tribe/{lead}");

            let out = run(&root, &["trait", "show", name, "--node", &node]);

            assert!(out.status.success(), "{node} {name}: {}", stderr(&out));
        }
    }
}

#[test]
fn graph_init_prints_each_written_path() {
    let (_tmp, root) = root();

    let out = run(&root, &["graph", "init"]);

    let mut expected: Vec<String> = defaults()
        .into_iter()
        .map(|(path, _)| root.join(".agent-graph").join(path).display().to_string())
        .collect();
    expected.sort();
    let mut printed: Vec<String> = stdout(&out).lines().map(str::to_string).collect();
    printed.sort();
    assert_eq!(printed, expected);
}

#[test]
fn graph_init_writes_into_dir_argument() {
    let (_tmp, root) = root();
    let target = root.join("project");
    fs::create_dir_all(&target).unwrap();

    let out = run(&root, &["graph", "init", target.to_str().unwrap()]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        target
            .join(".agent-graph/graphs/squad1/nodes/worker/index.md")
            .is_file()
    );
    assert!(!root.join(".agent-graph").exists());
}

#[test]
fn graph_init_does_nothing_when_folder_exists() {
    let (_tmp, root) = root();
    write(&root.join(".agent-graph/mine/index.md"), "keep me\n");
    let before = tree(&root.join(".agent-graph"));

    let out = run(&root, &["graph", "init"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("already exists"), "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
    assert_eq!(tree(&root.join(".agent-graph")), before);
}

#[test]
fn graph_init_does_nothing_when_file_exists() {
    let (_tmp, root) = root();
    write(&root.join(".agent-graph"), "a file\n");

    let out = run(&root, &["graph", "init"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stderr(&out).contains("already exists"), "{}", stderr(&out));
    assert_eq!(
        fs::read_to_string(root.join(".agent-graph")).unwrap(),
        "a file\n"
    );
}

fn graph_index(icon: &str, body: &str) -> String {
    format!("---\ntype: Graph\ndescription: d\nicon: {icon}\nscope: branch\n---\n{body}")
}

fn node_index_with_icon(icon: &str, body: &str) -> String {
    format!("---\ntype: Node\ndescription: d\nicon: {icon}\n---\n{body}")
}

/// Run `node up <name>`, or `graph node-up <graph>/<node>`, with `--pid <pid>`
/// and return the state file it wrote. Each
/// test uses its own pid, because the state folder is shared.
fn up_state(cwd: &Path, name: &str, pid: u32) -> String {
    let path = PathBuf::from(format!("/tmp/agent-graph/{pid}.json"));
    let _ = fs::remove_file(&path);

    let up = if name.contains('/') {
        ["graph", "node-up"]
    } else {
        ["node", "up"]
    };
    let out = run(cwd, &[up[0], up[1], name, "--pid", &pid.to_string()]);

    assert!(out.status.success(), "{}", stderr(&out));
    let state = fs::read_to_string(&path).unwrap();
    fs::remove_file(&path).unwrap();
    state
}

#[test]
fn node_list_skips_nodes_of_graphs() {
    let (_tmp, root) = root();
    graph_node(&root, "graph", "worker", &index("w", None, ""));

    let out = run(&root, &["node", "list"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
}

#[test]
fn node_list_ignores_old_standalone_nodes() {
    let (_tmp, root) = root();
    write(
        &root.join(".agent-nodes/nodes/solo/index.md"),
        &index("alone", None, ""),
    );

    let out = run(&root, &["node", "list"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
}

#[test]
fn node_list_names_standalone_nodes_bare() {
    let (_tmp, root) = root();
    let solo = node(&root, "solo", &index("alone", None, ""));
    graph_node(&root, "graph", "worker", &index("w", None, ""));

    let out = run(&root, &["node", "list"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), line("solo", "alone", "", &solo));
}

#[test]
fn node_up_prints_only_the_body_of_a_node() {
    let (_tmp, root) = root();
    graph_node(
        &root,
        "graph",
        "solo",
        &index("in a graph", None, "graph body\n"),
    );
    node(&root, "solo", &index("alone", None, "solo body\n"));

    let out = run(&root, &["node", "up", "solo"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "solo body\n");
}

#[test]
fn node_up_takes_the_nearest_node() {
    let (_tmp, root) = root();
    node(&root, "solo", &index("far", None, "far\n"));
    let near = root.join("project");
    node(&near, "solo", &index("near", None, "near\n"));

    let out = run(&near, &["node", "up", "solo"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "near\n");
}

#[test]
fn node_up_records_a_standalone_node_without_a_graph() {
    let (_tmp, root) = root();
    node(&root, "solo", &node_index_with_icon("S", ""));

    let state = up_state(&root, "solo", 4_000_006);

    let mut value: serde_json::Value = serde_json::from_str(&state).unwrap();
    let name = value.as_object_mut().unwrap().remove("name").unwrap();
    assert!(is_short_hash(name.as_str().unwrap()), "{state}");
    assert_eq!(
        value,
        serde_json::json!({"node": "solo", "node_icon": "S", "pid": 4_000_006})
    );
}

#[test]
fn node_up_ignores_a_graph_outside_graphs_folder() {
    let (_tmp, root) = root();
    write(&root.join(".agent-graph/old/index.md"), GRAPH_INDEX);
    write(
        &root.join(".agent-graph/old/nodes/worker/index.md"),
        &index("w", None, ""),
    );

    let out = run(&root, &["graph", "node-up", "old/worker"]);

    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("not found"), "{}", stderr(&out));
}

#[test]
fn node_up_prints_graph_then_node() {
    let (_tmp, root) = root();
    graph_node(&root, "graph", "worker", &index("w", None, "# Worker\n"));
    write(
        &root.join(".agent-graph/graphs/graph/index.md"),
        &graph_index("P", "# Graph\n"),
    );

    let out = run(&root, &["graph", "node-up", "graph/worker"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "# Graph\n# Worker\n");
}

#[test]
fn graph_node_up_needs_graph_slash_node() {
    let (_tmp, root) = root();
    graph_node(&root, "graph", "worker", &index("w", None, ""));

    let out = run(&root, &["graph", "node-up", "worker"]);

    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("<graph>/<node>"), "{}", stderr(&out));
}

#[test]
fn node_up_does_not_load_a_node_of_a_graph() {
    let (_tmp, root) = root();
    graph_node(
        &root,
        "graph",
        "worker",
        &index("w", None, "graph worker\n"),
    );

    let out = run(&root, &["node", "up", "graph/worker"]);

    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("not found"), "{}", stderr(&out));
    assert!(!stdout(&out).contains("graph worker"));
}

#[test]
fn graph_node_down_removes_state_file() {
    let (_tmp, root) = root();
    graph_node(&root, "graph", "worker", &index("w", None, ""));
    let path = PathBuf::from("/tmp/agent-graph/4000007.json");
    assert!(
        run(
            &root,
            &["graph", "node-up", "graph/worker", "--pid", "4000007"]
        )
        .status
        .success()
    );
    assert!(path.is_file());

    let out = run(&root, &["graph", "node-down", "--pid", "4000007"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!path.exists());
}

#[test]
fn graph_node_up_rejects_a_path_as_node_name() {
    let (_tmp, root) = root();
    graph_node(&root, "graph", "worker", &index("w", None, ""));
    graph_node(&root, "other", "worker", &index("w", None, "other\n"));

    for name in ["graph/../../other/nodes/worker", "graph/..", "graph/"] {
        let out = run(&root, &["graph", "node-up", name]);

        assert_eq!(out.status.code(), Some(1), "{name}");
        assert!(!stdout(&out).contains("other"), "{name}");
    }
}

#[test]
fn node_up_includes_files_of_its_graph_only() {
    let (_tmp, root) = root();
    let dir = graph_node(
        &root,
        "graph",
        "worker",
        &index("w", None, "@../../shared/rules.md\n"),
    );
    write(&dir.join("../../shared/rules.md"), "shared rules\n");
    graph_node(
        &root,
        "leak",
        "worker",
        &index("w", None, "@../../../graph/shared/rules.md\n"),
    );

    let shared = run(&root, &["graph", "node-up", "graph/worker"]);
    let leak = run(&root, &["graph", "node-up", "leak/worker"]);

    assert_eq!(stdout(&shared), "shared rules\n", "{}", stderr(&shared));
    assert_eq!(leak.status.code(), Some(1));
    assert!(!stdout(&leak).contains("shared rules"));
}

#[test]
fn node_up_with_pid_writes_graph_and_node_state() {
    let (_tmp, root) = root();
    graph_node(
        &root,
        "graph",
        "worker",
        &node_index_with_icon("\u{f1322}", ""),
    );
    write(
        &root.join(".agent-graph/graphs/graph/index.md"),
        &graph_index("\u{f0849}", ""),
    );

    let state = up_state(&root, "graph/worker", 4_000_001);

    assert_eq!(
        state,
        "{\"graph\":\"graph\",\"graph_icon\":\"\u{f0849}\",\"node\":\"worker\",\"node_icon\":\"\u{f1322}\",\"pid\":4000001}\n"
    );
}

#[test]
fn node_up_with_pid_omits_missing_icons() {
    let (_tmp, root) = root();
    graph_node(&root, "g", "solo", &index("d", None, ""));

    let state = up_state(&root, "g/solo", 4_000_002);

    assert_eq!(
        state,
        "{\"graph\":\"g\",\"node\":\"solo\",\"pid\":4000002}\n"
    );
}

#[test]
fn node_list_warns_on_bad_count() {
    let (_tmp, root) = root();
    let ok = node(
        &root,
        "ok",
        "---\ntype: Node\ndescription: d\ncount: 2\n---\n",
    );
    for (name, count) in [("zero", "0"), ("word", "two"), ("minus", "-1")] {
        node(
            &root,
            name,
            &format!("---\ntype: Node\ndescription: d\ncount: {count}\n---\n"),
        );
    }

    let out = run(&root, &["node", "list"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), line("ok", "d", "", &ok));
    for name in ["zero", "word", "minus"] {
        assert!(
            stderr(&out)
                .lines()
                .any(|warning| warning.contains(name) && warning.contains("count")),
            "no count warning for {name} in:\n{}",
            stderr(&out)
        );
    }
}

#[test]
fn node_down_removes_state_file() {
    let (_tmp, root) = root();
    node(&root, "solo", &index("d", None, ""));
    let path = PathBuf::from("/tmp/agent-graph/4000003.json");
    assert!(
        run(&root, &["node", "up", "solo", "--pid", "4000003"])
            .status
            .success()
    );
    assert!(path.is_file());

    let out = run(&root, &["node", "down", "--pid", "4000003"]);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!path.exists());
}

#[test]
fn node_down_without_state_file_succeeds() {
    let (_tmp, root) = root();
    let _ = fs::remove_file("/tmp/agent-graph/4000004.json");

    let out = run(&root, &["node", "down", "--pid", "4000004"]);

    assert!(out.status.success(), "{}", stderr(&out));
}

#[test]
fn node_up_state_uses_graph_title() {
    let (_tmp, root) = root();
    graph_node(&root, "graph", "worker", &index("w", None, ""));
    write(
        &root.join(".agent-graph/graphs/graph/index.md"),
        "---\ntype: Graph\ndescription: d\ntitle: Default graph\nscope: branch\n---\n",
    );

    let state = up_state(&root, "graph/worker", 4_000_005);

    assert_eq!(
        state,
        "{\"graph\":\"Default graph\",\"node\":\"worker\",\"pid\":4000005}\n"
    );
}

fn is_short_hash(text: &str) -> bool {
    text.len() == 7
        && text
            .chars()
            .all(|ch| ch.is_ascii_hexdigit() && !ch.is_uppercase())
}

#[test]
fn name_prints_a_short_hash_that_differs_between_calls() {
    let (_tmp, root) = root();

    let first = stdout(&run(&root, &["name"]));
    let second = stdout(&run(&root, &["name"]));

    assert!(is_short_hash(first.trim_end()), "{first:?}");
    assert!(first.ends_with('\n'));
    assert_ne!(first, second);
}

#[test]
fn node_up_with_name_writes_the_name_to_the_state() {
    let (_tmp, root) = root();
    node(&root, "solo", &index("d", None, ""));
    let path = PathBuf::from("/tmp/agent-graph/4000008.json");
    let _ = fs::remove_file(&path);

    let out = run(
        &root,
        &["node", "up", "solo", "--name", "mine", "--pid", "4000008"],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\"name\":\"mine\",\"node\":\"solo\",\"pid\":4000008}\n"
    );
}

#[test]
fn node_up_without_name_writes_a_short_hash_name() {
    let (_tmp, root) = root();
    node(&root, "solo", &index("d", None, ""));

    let state = up_state(&root, "solo", 4_000_009);

    let value: serde_json::Value = serde_json::from_str(&state).unwrap();
    assert!(is_short_hash(value["name"].as_str().unwrap()), "{state}");
}

#[test]
fn graph_node_up_with_name_writes_the_name_to_the_state() {
    let (_tmp, root) = root();
    graph_node(&root, "g", "solo", &index("d", None, ""));
    let path = PathBuf::from("/tmp/agent-graph/4000010.json");
    let _ = fs::remove_file(&path);

    let out = run(
        &root,
        &[
            "graph", "node-up", "g/solo", "--name", "a3f9c1d", "--pid", "4000010",
        ],
    );

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\"graph\":\"g\",\"name\":\"a3f9c1d\",\"node\":\"solo\",\"pid\":4000010}\n"
    );
}

#[test]
fn default_graphs_send_user_questions_to_the_leader() {
    for graph in ["squad1", "squad2", "pair"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("defaults/graphs")
            .join(graph)
            .join("index.md");
        let text = fs::read_to_string(&path).unwrap();

        assert!(
            text.contains("## Questions for the user"),
            "{graph} has no section on questions for the user"
        );
        let flat = text.replace('\n', " ");
        for needle in [
            "\"leader\":true",
            "`instance` and `hash` as you",
            "no live leader",
            "Do not ask the user whether to accept",
            "approval of the asker completes the task",
            "Read the meta each",
        ] {
            assert!(flat.contains(needle), "{graph} lacks `{needle}`");
        }
    }
}

/// `graph node-up graph/worker --name <instance> --pid <pid>`.
fn up_instance(root: &Path, instance: &str, pid: u32) {
    let out = run(
        root,
        &[
            "graph",
            "node-up",
            "graph/worker",
            "--name",
            instance,
            "--pid",
            &pid.to_string(),
        ],
    );
    assert!(out.status.success(), "{}", stderr(&out));
}

fn node_rename(root: &Path, title: &str, pid: u32) -> Output {
    let pid = pid.to_string();
    run(
        root,
        &[
            "graph",
            "node-rename",
            "--pid",
            &pid,
            &format!("--name={title}"),
        ],
    )
}

#[test]
fn graph_node_rename_changes_the_shown_name_and_a_later_node_up_keeps_it() {
    let (_tmp, root) = root();
    graph_node(&root, "graph", "worker", &index("w", None, ""));
    let path = PathBuf::from("/tmp/agent-graph/4000011.json");
    let _ = fs::remove_file(&path);
    up_instance(&root, "a1b2c3d", 4_000_011);

    let out = node_rename(&root, "billing", 4_000_011);

    assert!(out.status.success(), "{}", stderr(&out));
    assert!(out.stdout.is_empty(), "it prints nothing");
    let renamed = "{\"graph\":\"graph\",\"instance\":\"a1b2c3d\",\"name\":\"billing\",\"node\":\"worker\",\"pid\":4000011}\n";
    assert_eq!(fs::read_to_string(&path).unwrap(), renamed);

    assert!(node_rename(&root, "billing", 4_000_011).status.success());
    up_instance(&root, "a1b2c3d", 4_000_011);
    assert_eq!(fs::read_to_string(&path).unwrap(), renamed);

    up_instance(&root, "other", 4_000_011);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\"graph\":\"graph\",\"name\":\"other\",\"node\":\"worker\",\"pid\":4000011}\n",
        "another instance does not take the title"
    );
    fs::remove_file(&path).unwrap();
}

#[test]
fn graph_node_rename_without_a_state_file_fails_and_writes_nothing() {
    let (_tmp, root) = root();
    let path = PathBuf::from("/tmp/agent-graph/4000012.json");
    let _ = fs::remove_file(&path);

    let out = node_rename(&root, "billing", 4_000_012);

    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("no state file"), "{}", stderr(&out));
    assert!(!path.exists());
}

#[test]
fn graph_node_rename_leaves_a_standalone_node_alone() {
    let (_tmp, root) = root();
    node(&root, "solo", &index("d", None, ""));
    let path = PathBuf::from("/tmp/agent-graph/4000013.json");
    assert!(
        run(&root, &["node", "up", "solo", "--pid", "4000013"])
            .status
            .success()
    );
    let before = fs::read_to_string(&path).unwrap();

    let out = node_rename(&root, "billing", 4_000_013);

    assert_eq!(out.status.code(), Some(1));
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    fs::remove_file(&path).unwrap();
}

#[test]
fn graph_node_rename_rejects_a_name_with_other_characters() {
    let (_tmp, root) = root();
    graph_node(&root, "graph", "worker", &index("w", None, ""));
    let path = PathBuf::from("/tmp/agent-graph/4000014.json");
    up_instance(&root, "a1b2c3d", 4_000_014);
    let before = fs::read_to_string(&path).unwrap();

    for title in ["", "-x", ".x", "a b", "a'b", "a\"b", "a$(b)", "é"] {
        let out = node_rename(&root, title, 4_000_014);

        assert_eq!(out.status.code(), Some(1), "{title:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), before, "{title:?}");
    }
    fs::remove_file(&path).unwrap();
}

#[test]
fn graph_node_rename_fails_for_a_state_file_that_does_not_parse() {
    let (_tmp, root) = root();
    let path = PathBuf::from("/tmp/agent-graph/4000015.json");
    fs::create_dir_all("/tmp/agent-graph").unwrap();
    for text in ["{", "[]", ""] {
        fs::write(&path, text).unwrap();

        let out = node_rename(&root, "billing", 4_000_015);

        assert_eq!(out.status.code(), Some(1), "{text:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
    fs::remove_file(&path).unwrap();
}

/// Each file of the default graphs and nodes, with its text.
fn default_texts() -> Vec<(PathBuf, String)> {
    let mut dirs = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("defaults")];
    let mut texts = Vec::new();
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                texts.push((path.clone(), fs::read_to_string(path).unwrap()));
            }
        }
    }
    texts
}

/// The skills are gone: a text that names one sends the agent to nothing.
#[test]
fn no_default_text_names_a_slash_command_or_a_skill() {
    let texts = default_texts();
    assert_ne!(texts.len(), 0);
    for (path, text) in texts {
        for old in [
            "/graph-",
            "/node-",
            "/gossip",
            "graph-up",
            "graph-down",
            "graph-init",
            "graph-leave",
            "graph-list",
            "graph-node-",
            "graph-topology",
            "gossip-",
            "gossip skill",
            "SKILL",
            "**Receive loop**",
        ] {
            assert!(!text.contains(old), "{}: {old}", path.display());
        }
    }
}

#[test]
fn a_default_graph_finds_the_leader_by_key_and_addresses_it_by_nickname() {
    let mut checked = 0;
    for (path, text) in default_texts() {
        // A graph, not a node, tells how to find the leader.
        if !text.contains("The leader of your graph is") {
            continue;
        }
        let text = text.replace('\n', " ");
        for rule in [
            r#"`"leader":true`"#,
            "whose key is not in `absent`",
            "`.nickname` of the leader entry",
        ] {
            assert!(text.contains(rule), "{}: {rule}", path.display());
        }
        checked += 1;
    }
    assert_eq!(checked, 3, "squad1, squad2, and pair");
}

/// A peer refuses these names, so the graph must not pass here.
#[test]
fn graph_lint_refuses_a_node_name_that_a_peer_refuses() {
    let (_tmp, root) = root();
    let graph = root.join(".agent-graph/graphs/g");
    write(
        &graph.join("index.md"),
        "---\ntype: Graph\ndescription: g\nscope: branch\n---\n\
         ```mermaid\nflowchart LR\n  subgraph s\n    wörker((\"my worker\")):::lead\n  end\n  \
         outside[[\"user or other graph\"]]\n```\n",
    );
    for folder in ["my worker", "not used"] {
        write(
            &graph.join("nodes").join(folder).join("index.md"),
            "---\ntype: Node\ndescription: n\n---\n",
        );
    }

    let out = run(&root, &["graph", "lint"]);

    let report = stdout(&out);
    assert!(!out.status.success(), "{report}");
    for name in ["wörker", "my worker", "not used"] {
        assert!(
            report.contains(&format!("\"{name}\" is not a node name")),
            "{name}: {report}"
        );
    }
    assert!(!report.contains("user or other graph"), "{report}");
}

/// The hash of a graph does not cover a `.DS_Store`, so no text comes from one.
#[test]
fn node_up_refuses_to_include_a_ds_store() {
    let (_tmp, root) = root();
    let dir = node(&root, "a", &index("a", None, "@.DS_Store\n"));
    write(&dir.join(".DS_Store"), "text\n");

    let out = run(&root, &["node", "up", "a"]);

    assert!(!out.status.success(), "{}", stdout(&out));
    assert!(stderr(&out).contains(".DS_Store"), "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
}
