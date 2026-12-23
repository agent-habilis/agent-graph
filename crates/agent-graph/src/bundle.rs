//! A graph folder as text, to carry a graph through the gossip state.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use agent_graph_core::graph;
use anyhow::{Context, Result, anyhow, bail};

/// The content of each file by its path in the graph folder.
pub(crate) type Files = BTreeMap<String, String>;

/// Peers hold the shared state in memory, so a graph with large files must not
/// go there.
const MAX_BYTES: usize = 512 * 1024;

/// Read the graph folder at `dir`.
pub(crate) fn pack(dir: &Path) -> Result<Files> {
    let mut files = Files::new();
    collect(dir, dir, &mut files)?;
    let bytes: usize = files.values().map(String::len).sum();
    if bytes > MAX_BYTES {
        bail!("the graph has {bytes} bytes, more than the {MAX_BYTES} that fit in the gossip");
    }
    Ok(files)
}

fn collect(root: &Path, dir: &Path, files: &mut Files) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(root, &path, files)?;
            continue;
        }
        let name = path
            .strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
            .ok_or_else(|| anyhow!("{} is not a UTF-8 path", path.display()))?;
        let text = fs::read_to_string(&path)
            .with_context(|| format!("cannot send {}: not a text file", path.display()))?;
        files.insert(name.to_string(), text);
    }
    Ok(())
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
    // A folder with another content under this name is a damaged copy.
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    fs::rename(staged.keep(), &target)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(dir: &Path) {
        fs::create_dir_all(dir.join("nodes/worker")).unwrap();
        fs::write(dir.join("index.md"), "graph").unwrap();
        fs::write(dir.join("nodes/worker/index.md"), "é worker\n").unwrap();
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
}
