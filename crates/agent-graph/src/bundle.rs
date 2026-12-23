//! A graph folder as text, to carry a graph through the gossip state.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Component, Path, PathBuf};

use agent_graph_core::graph;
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
    // Another session of this home may have received it already.
    if has_hash(&target, hash) {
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
    install(staged, &target, hash)?;
    Ok(target)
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

        let target = unpack(tmp.path(), &hash, &pack(&source).unwrap()).unwrap();

        assert_eq!(graph::hash(&target).unwrap(), hash);
    }
}
