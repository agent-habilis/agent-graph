//! A tree, and where its nodes and lines go. Positions are terminal cells.

/// The columns and rows of a node. A cell is about twice as high as it is wide,
/// so this looks like a square.
pub(crate) const NODE_WIDTH: u16 = 15;
pub(crate) const NODE_HEIGHT: u16 = 7;
/// The free cells between two siblings, and between a parent and its children.
const GAP_X: i32 = 3;
const GAP_Y: i32 = 5;

#[derive(Debug)]
pub(crate) struct Tree {
    pub(crate) name: String,
    pub(crate) children: Vec<Tree>,
}

impl Tree {
    /// A binary tree where each branch has `levels` nodes, at least one.
    pub(crate) fn binary(levels: u32, name: &mut impl FnMut() -> String) -> Self {
        Self {
            name: name(),
            children: if levels > 1 {
                vec![
                    Self::binary(levels - 1, name),
                    Self::binary(levels - 1, name),
                ]
            } else {
                Vec::new()
            },
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Layout {
    pub(crate) width: i32,
    pub(crate) height: i32,
    /// The top-left cell of each node, with its name. The root is the first.
    pub(crate) nodes: Vec<(i32, i32, String)>,
    /// One line for each parent and child: down, across, down.
    pub(crate) wires: Vec<Vec<(i32, i32)>>,
}

impl Layout {
    /// Leaves go side by side, and each parent over the middle of its children.
    pub(crate) fn new(root: &Tree) -> Self {
        let mut layout = Self::default();
        layout.place(root, 0);
        layout
    }

    /// Returns the column of the middle of the node.
    fn place(&mut self, tree: &Tree, top: i32) -> i32 {
        let (node_width, node_height) = (i32::from(NODE_WIDTH), i32::from(NODE_HEIGHT));
        let index = self.nodes.len();
        self.nodes.push((0, top, tree.name.clone()));
        self.height = self.height.max(top + node_height);

        let below = top + node_height + GAP_Y;
        let centers: Vec<i32> = tree
            .children
            .iter()
            .map(|child| self.place(child, below))
            .collect();
        let center = if let (Some(first), Some(last)) = (centers.first(), centers.last()) {
            i32::midpoint(*first, *last)
        } else {
            let left = if self.width == 0 {
                0
            } else {
                self.width + GAP_X
            };
            self.width = left + node_width;
            left + node_width / 2
        };
        self.nodes[index].0 = center - node_width / 2;

        let start = top + node_height;
        let middle = start + GAP_Y / 2;
        self.wires.extend(centers.iter().map(|&child| {
            vec![
                (center, start),
                (center, middle),
                (child, middle),
                (child, below - 1),
            ]
        }));
        center
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, NODE_HEIGHT, NODE_WIDTH, Tree};

    fn binary(levels: u32) -> Layout {
        let mut count = 0;
        Layout::new(&Tree::binary(levels, &mut || {
            count += 1;
            count.to_string()
        }))
    }

    #[test]
    fn a_tree_of_one_node_has_no_wires() {
        let layout = binary(1);
        assert_eq!(layout.nodes, [(0, 0, "1".to_owned())]);
        assert_eq!(layout.wires.len(), 0);
        assert_eq!(
            (layout.width, layout.height),
            (i32::from(NODE_WIDTH), i32::from(NODE_HEIGHT))
        );
    }

    #[test]
    fn a_parent_is_over_the_middle_of_its_children() {
        let layout = binary(2);
        let places: Vec<_> = layout.nodes.iter().map(|node| (node.0, node.1)).collect();
        assert_eq!(places, [(9, 0), (0, 12), (18, 12)]);
        assert_eq!(
            layout.wires,
            [
                [(16, 7), (16, 9), (7, 9), (7, 11)],
                [(16, 7), (16, 9), (25, 9), (25, 11)]
            ]
        );
    }

    #[test]
    fn nodes_do_not_overlap_and_stay_inside() {
        let layout = binary(6);
        assert_eq!(layout.nodes.len(), 63);
        assert_eq!(layout.wires.len(), 62);
        let (width, height) = (i32::from(NODE_WIDTH), i32::from(NODE_HEIGHT));
        for (index, (x, y, _)) in layout.nodes.iter().enumerate() {
            assert!(*x >= 0 && x + width <= layout.width);
            assert!(*y >= 0 && y + height <= layout.height);
            for (other_x, other_y, _) in &layout.nodes[index + 1..] {
                assert!((x - other_x).abs() >= width || (y - other_y).abs() >= height);
            }
        }
    }
}
