//! A graph folder as text, to carry a graph through the gossip state.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Component, Path, PathBuf};

use agent_graph_core::{graph, node};
use anyhow::{Context, Result, anyhow, bail};
use tempfile::TempDir;

/// The content of each file by its path in the graph folder.
pub(crate) type Files = BTreeMap<String, String>;

/// Peers hold the shared state in memory, so a graph with large files must not
/// go there.
const MAX_BYTES: usize = 512 * 1024;

/// Read the graph folder at `dir`.
pub(crate) fn pack(dir: &Path) -> Result<Files> {
    let mut files = Files::new();
    for path in graph::files(dir)? {
        let name = path
            .strip_prefix(dir)
            .ok()
            .and_then(Path::to_str)
            .ok_or_else(|| anyhow!("{} is not a UTF-8 path", path.display()))?;
        let text = fs::read_to_string(&path)
            .with_context(|| format!("cannot send {}: not a text file", path.display()))?;
        files.insert(name.to_string(), text);
    }
    // The limit of the gossip is on the JSON, where an escape takes more bytes
    // than its character.
    let bytes = serde_json::to_vec(&files)?.len();
    if bytes > MAX_BYTES {
        bail!("the graph has {bytes} bytes, more than the {MAX_BYTES} that fit in the gossip");
    }
    Ok(files)
}

/// The folder where a graph of a peer is kept: `~/.agent-graph/graphs/<hash>`.
fn received_dir(home: &Path, hash: &str) -> Result<PathBuf> {
    // The hash is a peer's text, and it becomes a folder name.
    if hash.len() != 64 || !hash.chars().all(|digit| digit.is_ascii_hexdigit()) {
        bail!("`{hash}` is not a graph hash");
    }
    Ok(home.join(".agent-graph/graphs").join(hash))
}

/// Write the graph of a peer into the home folder and return its folder. The
/// files are used only if they have the hash that the running graph has.
pub(crate) fn unpack(home: &Path, hash: &str, files: &Files) -> Result<PathBuf> {
    let target = received_dir(home, hash)?;
    // The hash does not cover a `.DS_Store`, so a peer could send any text in
    // one.
    if let Some(name) = files.keys().find(|name| {
        Path::new(name)
            .file_name()
            .is_some_and(|file| file == ".DS_Store")
    }) {
        bail!("the graph has a file that is not part of a graph: {name:?}");
    }
    // Another session of this home may have received it already.
    if has_hash(&target, hash) {
        check(&target, files)?;
        return Ok(target);
    }
    let parent = target.parent().context("the graph folder has a parent")?;
    fs::create_dir_all(parent)?;
    let staged = tempfile::Builder::new()
        .prefix(".receiving-")
        .tempdir_in(parent)?;
    for (name, text) in files {
        let relative = Path::new(name);
        // A path of a peer must stay in the folder: no `..`, and not absolute.
        if !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        {
            bail!("the graph has a file outside of its folder: {name}");
        }
        let path = staged.path().join(relative);
        fs::create_dir_all(path.parent().unwrap_or(staged.path()))?;
        fs::write(&path, text)?;
    }
    if graph::hash(staged.path())? != hash {
        bail!("the received files do not have the hash of the graph");
    }
    check(staged.path(), files)?;
    install(staged, &target, hash)?;
    Ok(target)
}

/// Refuse a graph of a peer with text that could act on a terminal, or with a
/// node name that could not be a folder name of its own.
fn check(dir: &Path, files: &Files) -> Result<()> {
    let graph = graph::load(dir)
        .map_err(|reason| anyhow!("the graph is not valid: {}", reason.escape_debug()))?;
    if let Some((_, reason)) = graph::control_errors(&graph).first() {
        bail!("the graph is not valid: {reason}");
    }
    if let Some((_, reason)) = graph::name_errors(&graph, files.keys().map(Path::new)).first() {
        bail!("the graph is not valid: {reason}");
    }
    for vertex in graph
        .vertices
        .iter()
        .filter(|vertex| vertex.subgraph.is_some())
    {
        node::load(&graph::node_dir(dir, vertex)).map_err(|reason| {
            anyhow!(
                "node {:?} is not valid: {}",
                vertex.label,
                reason.escape_debug()
            )
        })?;
    }
    Ok(())
}

fn has_hash(dir: &Path, hash: &str) -> bool {
    graph::hash(dir).is_ok_and(|found| found == hash)
}

/// Move the staged folder to `target`, unless `target` has the graph already:
/// another session can be reading it, so it is never removed.
fn install(staged: TempDir, target: &Path, hash: &str) -> Result<()> {
    // Without the lock, a second session could remove the good copy that a
    // first one just put in the place of a damaged one.
    let lock = File::create(target.with_file_name(".lock"))?;
    lock.lock()?;
    if has_hash(target, hash) {
        return Ok(());
    }
    // A folder with another content under this name is a damaged copy.
    if target.exists() {
        fs::remove_dir_all(target)?;
    }
    match fs::rename(staged.path(), target) {
        Ok(()) => {
            // The folder is in its place: there is nothing to remove.
            let _ = staged.keep();
            Ok(())
        }
        Err(_) if has_hash(target, hash) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "---\ntype: Graph\ndescription: d\nscope: project\n---\n\
        ```mermaid\nflowchart LR\n  subgraph s\n    worker((\"worker\")):::lead\n  end\n```\n";
    const NODE: &str = "---\ntype: Node\ndescription: é worker\n---\n";

    fn graph(dir: &Path) {
        fs::create_dir_all(dir.join("nodes/worker")).unwrap();
        fs::write(dir.join("index.md"), INDEX).unwrap();
        fs::write(dir.join("nodes/worker/index.md"), NODE).unwrap();
    }

    /// A graph with `from` changed to `to` in one file, as a peer would send it.
    fn sent(tmp: &Path, file: &str, from: &str, to: &str) -> (PathBuf, String, Files) {
        let source = tmp.join("sent");
        let _ = fs::remove_dir_all(&source);
        graph(&source);
        let text = fs::read_to_string(source.join(file)).unwrap();
        assert!(text.contains(from), "{from}");
        fs::write(source.join(file), text.replacen(from, to, 1)).unwrap();
        let hash = graph::hash(&source).unwrap();
        let files = pack(&source).unwrap();
        (source, hash, files)
    }

    const PWN: &str = "\u{1b}]0;pwn\u{7}";

    #[test]
    fn text_with_a_control_character_is_refused_here_and_from_a_peer() {
        let tmp = tempfile::tempdir().unwrap();
        for (file, from, to) in [
            ("index.md", "scope:", format!("icon: {PWN}\nscope:")),
            ("index.md", "scope:", format!("title: a{PWN}\nscope:")),
            ("index.md", "\"worker\"", format!("\"worker{PWN}\"")),
            (
                "nodes/worker/index.md",
                "description:",
                format!("icon: {PWN}\ndescription:"),
            ),
        ] {
            let (source, hash, files) = sent(tmp.path(), file, from, &to);

            let loaded = graph::load(&source).unwrap();
            let errors = graph::lint(&source, &loaded);
            assert!(
                errors
                    .iter()
                    .any(|(_, reason)| reason.contains("control character")),
                "{to:?}: {errors:?}"
            );
            assert!(errors.iter().all(|(_, reason)| !reason.contains('\u{1b}')));
            let error = unpack(tmp.path(), &hash, &files).unwrap_err().to_string();
            assert!(error.contains("control character"), "{to:?}: {error}");
            assert!(!error.contains('\u{1b}'));
        }
    }

    #[test]
    fn a_node_name_of_a_peer_with_other_characters_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        for (from, to) in [
            ("worker((", "wörker(("),
            ("\"worker\"", "\"two words\""),
            ("\"worker\"", "\"../nodes/worker\""),
            ("\"worker\"", "\"/tmp\""),
        ] {
            let (_, hash, files) = sent(tmp.path(), "index.md", from, to);
            let error = unpack(tmp.path(), &hash, &files).unwrap_err().to_string();
            assert!(error.contains("name"), "{to}: {error}");
        }

        // A node folder that the graph does not use.
        let (source, ..) = sent(tmp.path(), "index.md", "d\n", "d\n");
        fs::create_dir_all(source.join("nodes/a b")).unwrap();
        fs::write(source.join("nodes/a b/index.md"), NODE).unwrap();
        let hash = graph::hash(&source).unwrap();
        let error = unpack(tmp.path(), &hash, &pack(&source).unwrap()).unwrap_err();
        assert!(error.to_string().contains("name"), "{error}");
    }

    #[test]
    fn a_party_outside_the_graph_can_have_a_label_with_spaces() {
        let tmp = tempfile::tempdir().unwrap();
        let (_, hash, files) = sent(
            tmp.path(),
            "index.md",
            "  end\n",
            "  end\n  outside[[\"user or other graph\"]]\n",
        );

        unpack(tmp.path(), &hash, &files).unwrap();
    }

    #[test]
    fn a_graph_arrives_with_the_same_hash() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("squad");
        graph(&source);
        let hash = graph::hash(&source).unwrap();

        let target = unpack(tmp.path(), &hash, &pack(&source).unwrap()).unwrap();

        assert_eq!(target, tmp.path().join(".agent-graph/graphs").join(&hash));
        assert_eq!(graph::hash(&target).unwrap(), hash);
    }

    #[test]
    fn a_changed_file_or_a_path_outside_is_refused_and_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("squad");
        graph(&source);
        let hash = graph::hash(&source).unwrap();
        let mut changed = pack(&source).unwrap();
        changed.insert("index.md".to_string(), "other".to_string());
        assert!(unpack(tmp.path(), &hash, &changed).is_err());

        for name in ["../escape.md", "/tmp/escape-agent-graph.md"] {
            let mut outside = pack(&source).unwrap();
            outside.insert(name.to_string(), "x".to_string());
            let error = unpack(tmp.path(), &hash, &outside).unwrap_err();
            assert!(error.to_string().contains("outside"), "{error}");
        }
        assert!(unpack(tmp.path(), "../../x", &pack(&source).unwrap()).is_err());

        let kept = fs::read_dir(tmp.path().join(".agent-graph/graphs")).unwrap();
        assert_eq!(kept.count(), 0);
    }

    #[test]
    fn threads_that_receive_one_graph_at_once_all_get_it_complete() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("squad");
        graph(&source);
        let hash = graph::hash(&source).unwrap();
        let files = pack(&source).unwrap();

        // The race is on the first write, so each round has its own home.
        for round in 0..50 {
            let home = tmp.path().join(format!("home-{round}"));
            let start = std::sync::Barrier::new(6);
            std::thread::scope(|scope| {
                for _ in 0..6 {
                    scope.spawn(|| {
                        start.wait();
                        for _ in 0..5 {
                            let target = unpack(&home, &hash, &files).unwrap();
                            assert_eq!(graph::hash(&target).unwrap(), hash);
                        }
                    });
                }
            });
            let left = fs::read_dir(home.join(".agent-graph/graphs"))
                .unwrap()
                .flatten()
                .filter(|entry| entry.path().is_dir());
            assert_eq!(left.count(), 1);
        }
    }

    #[test]
    fn a_damaged_copy_is_replaced() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("squad");
        graph(&source);
        let hash = graph::hash(&source).unwrap();
        let target = unpack(tmp.path(), &hash, &pack(&source).unwrap()).unwrap();
        fs::write(target.join("index.md"), "damaged").unwrap();

        let replaced = unpack(tmp.path(), &hash, &pack(&source).unwrap()).unwrap();

        assert_eq!(graph::hash(&replaced).unwrap(), hash);
    }

    /// Peers with other versions compare this hash, so it must not change for
    /// a folder that has no `.DS_Store`.
    #[test]
    fn the_hash_of_a_folder_is_stable_and_skips_ds_store() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join("b")).unwrap();
        fs::write(tmp.path().join("a"), "x").unwrap();
        fs::write(tmp.path().join("b/c"), "y").unwrap();
        let expected = "1bdb46b401c29e60b9b966567909769e2b8426130651ce0a1492a5b5147ac127";
        assert_eq!(graph::hash(tmp.path()).unwrap(), expected);

        for name in [".DS_Store", "b/.DS_Store"] {
            fs::write(tmp.path().join(name), [0, 0xff]).unwrap();
        }

        assert_eq!(graph::hash(tmp.path()).unwrap(), expected);
        assert_eq!(
            pack(tmp.path()).unwrap().keys().collect::<Vec<_>>(),
            ["a", "b/c"]
        );
    }

    #[test]
    fn a_file_that_is_not_text_is_an_error_of_the_graph() {
        let tmp = tempfile::tempdir().unwrap();
        graph(tmp.path());
        fs::write(tmp.path().join("nodes/worker/logo.png"), [0x89, 0xff]).unwrap();

        let loaded = graph::load(tmp.path()).unwrap();
        let errors = graph::lint(tmp.path(), &loaded);

        assert_eq!(
            errors,
            [(1, "`nodes/worker/logo.png` is not a text file".to_string())]
        );
    }

    #[test]
    fn the_size_limit_counts_the_json_that_the_gossip_gets() {
        let tmp = tempfile::tempdir().unwrap();
        // 300 KiB of text, and each quote is 2 bytes in JSON.
        fs::write(tmp.path().join("index.md"), "\"".repeat(300 * 1024)).unwrap();

        let error = pack(tmp.path()).unwrap_err().to_string();

        assert!(error.contains("more than"), "{error}");
    }

    #[test]
    fn a_received_graph_is_not_a_graph_of_a_project() {
        let tmp = tempfile::tempdir().unwrap();
        let graphs = tmp.path().join(".agent-graph/graphs");
        let source = graphs.join("squad");
        graph(&source);
        let hash = graph::hash(&source).unwrap();
        unpack(tmp.path(), &hash, &pack(&source).unwrap()).unwrap();
        graph(&graphs.join(".receiving-abc"));
        graph(&graphs.join("A".repeat(64)));
        // 64 characters that are not all hex are a name like any other.
        graph(&graphs.join("g".repeat(64)));

        let found = node::discover_graphs(tmp.path());

        assert_eq!(
            found.keys().collect::<Vec<_>>(),
            [&"g".repeat(64), &"squad".to_string()]
        );
    }

    #[test]
    fn a_ds_store_from_a_peer_is_refused_and_one_on_disk_is_not() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("squad");
        graph(&source);
        let hash = graph::hash(&source).unwrap();
        let files = pack(&source).unwrap();

        // The hash does not cover it, so each peer could get another text.
        for name in [".DS_Store", "nodes/worker/.DS_Store"] {
            let mut sent = files.clone();
            sent.insert(name.to_string(), "text".to_string());
            let error = unpack(tmp.path(), &hash, &sent).unwrap_err();
            assert!(error.to_string().contains(".DS_Store"), "{error}");
        }

        // macOS writes one into a folder that a user looks at.
        let target = unpack(tmp.path(), &hash, &files).unwrap();
        fs::write(target.join(".DS_Store"), [0, 0xff]).unwrap();
        unpack(tmp.path(), &hash, &files).unwrap();
    }
}
