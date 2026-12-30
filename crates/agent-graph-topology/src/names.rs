//! Random names for the nodes of the example tree.

use std::collections::HashSet;

// No word is longer than 5 letters, so that each name fits in a node.
const FIRST: [&str; 24] = [
    "amber", "bold", "brave", "calm", "clear", "cold", "coral", "dark", "fast", "gold", "green",
    "happy", "jade", "kind", "light", "lunar", "proud", "quick", "quiet", "red", "sharp", "solar",
    "warm", "wild",
];
const SECOND: [&str; 24] = [
    "bear", "birch", "brook", "cedar", "cloud", "crane", "eagle", "fern", "finch", "fox", "hawk",
    "heron", "lake", "lynx", "maple", "moon", "otter", "owl", "pine", "raven", "river", "stone",
    "tiger", "wolf",
];

/// Gives names of two words with a hyphen, each one once.
#[derive(Debug)]
pub(crate) struct Names {
    rng: fastrand::Rng,
    used: HashSet<String>,
}

impl Names {
    pub(crate) fn new(rng: fastrand::Rng) -> Self {
        Self {
            rng,
            used: HashSet::new(),
        }
    }

    /// Does not end when all 576 names are used.
    pub(crate) fn next(&mut self) -> String {
        loop {
            let first = FIRST[self.rng.usize(..FIRST.len())];
            let second = SECOND[self.rng.usize(..SECOND.len())];
            let name = format!("{first}-{second}");
            if self.used.insert(name.clone()) {
                return name;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::Names;
    use crate::tree::NODE_WIDTH;

    #[test]
    fn names_are_two_words_that_fit_in_a_node_and_do_not_repeat() {
        let mut names = Names::new(fastrand::Rng::with_seed(7));
        let all: Vec<String> = (0..200).map(|_| names.next()).collect();
        assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len());
        for name in all {
            assert_eq!(name.split('-').count(), 2, "{name}");
            assert!(name.len() <= usize::from(NODE_WIDTH) - 4, "{name}");
        }
    }
}
