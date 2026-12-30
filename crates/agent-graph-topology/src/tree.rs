//! A tree, and where its nodes and lines go. Positions are terminal cells.

/// The columns and rows of a node. A cell is about twice as high as it is wide,
/// so this looks like a square.
pub(crate) const NODE_WIDTH: u16 = 15;
pub(crate) const NODE_HEIGHT: u16 = 7;
const WIDTH: i32 = NODE_WIDTH as i32;
const HEIGHT: i32 = NODE_HEIGHT as i32;
/// The free cells between two siblings, and between two lines of nodes.
const GAP_X: i32 = 3;
const GAP_Y: i32 = 5;
/// The columns at the left of children in more than one line: the trunk that
/// goes down to each line, and a free column.
const TRUNK: i32 = 2;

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

    /// The columns that the tree takes with all siblings side by side.
    fn natural_width(&self) -> i32 {
        let children = self.children.iter().map(Self::natural_width);
        row_width(children).max(WIDTH)
    }
}

/// The columns of these widths side by side.
fn row_width(widths: impl Iterator<Item = i32>) -> i32 {
    widths
        .reduce(|total, width| total + GAP_X + width)
        .unwrap_or(0)
}

/// A node of the tree, with its top-left cell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node {
    pub(crate) x: i32,
    pub(crate) y: i32,
    /// The root has level 0.
    pub(crate) level: usize,
    pub(crate) name: String,
}

/// The line from a parent to a child.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edge {
    /// The level of the child.
    pub(crate) level: usize,
    /// From the parent to the child.
    pub(crate) points: Vec<(i32, i32)>,
}

/// A tree, or a part of one, with its top-left cell at `(0, 0)`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Layout {
    pub(crate) width: i32,
    pub(crate) height: i32,
    /// The column of the middle of the root.
    center: i32,
    /// A parent is before its children, so the root is the first. The order does not depend on the width.
    pub(crate) nodes: Vec<Node>,
    pub(crate) edges: Vec<Edge>,
}

impl Layout {
    /// Puts siblings side by side if they fit in `max_width` columns, and in more
    /// than one line under their parent if not. Only a window that is too narrow
    /// for one node and its trunks makes it wider than `max_width`.
    pub(crate) fn new(tree: &Tree, max_width: i32) -> Self {
        let child_width = if tree.natural_width() <= max_width {
            max_width
        } else {
            max_width - TRUNK
        };
        let mut lines: Vec<Vec<Self>> = Vec::new();
        for child in &tree.children {
            let child = Self::new(child, child_width);
            match lines.last_mut() {
                Some(line)
                    if row_width(line.iter().map(|layout| layout.width).chain([child.width]))
                        <= child_width =>
                {
                    line.push(child);
                }
                _ => lines.push(vec![child]),
            }
        }
        Self::join(&tree.name, lines)
    }

    /// A node over the lines of its children.
    fn join(name: &str, lines: Vec<Vec<Self>>) -> Self {
        let left = if lines.len() > 1 { TRUNK } else { 0 };
        let widths = lines
            .iter()
            .map(|line| row_width(line.iter().map(|child| child.width)));
        let inner = widths.max().unwrap_or(0).max(WIDTH);
        // Over the middle of the first line, so the line down to it has no kink.
        let center = lines.first().map_or(WIDTH / 2, |line| {
            let last = &line[line.len() - 1];
            let line_width = row_width(line.iter().map(|child| child.width));
            let last_center = line_width - last.width + last.center;
            left + (inner - line_width) / 2 + i32::midpoint(line[0].center, last_center)
        });
        let mut joined = Self {
            width: left + inner,
            height: HEIGHT,
            center,
            nodes: vec![Node {
                x: center - WIDTH / 2,
                y: 0,
                level: 0,
                name: name.to_owned(),
            }],
            edges: Vec::new(),
        };
        let first_bus = HEIGHT + GAP_Y / 2;
        for (index, line) in lines.into_iter().enumerate() {
            let bus = joined.height + GAP_Y / 2;
            let top = joined.height + GAP_Y;
            let line_width = row_width(line.iter().map(|child| child.width));
            let mut x = left + (inner - line_width) / 2;
            for child in line {
                let mut points = vec![(center, HEIGHT), (center, first_bus)];
                if index > 0 {
                    points.extend([(0, first_bus), (0, bus)]);
                }
                points.extend([(x + child.center, bus), (x + child.center, top - 1)]);
                joined.edges.push(Edge { level: 1, points });
                joined.height = joined.height.max(top + child.height);
                let width = child.width;
                joined.append(child, x, top);
                x += width + GAP_X;
            }
        }
        joined
    }

    fn append(&mut self, part: Self, x: i32, y: i32) {
        let nodes = part.nodes.into_iter();
        self.nodes.extend(nodes.map(|node| Node {
            x: node.x + x,
            y: node.y + y,
            level: node.level + 1,
            name: node.name,
        }));
        let edges = part.edges.into_iter();
        self.edges.extend(edges.map(|edge| {
            Edge {
                level: edge.level + 1,
                points: edge
                    .points
                    .into_iter()
                    .map(|(column, row)| (column + x, row + y))
                    .collect(),
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::{HEIGHT, Layout, Tree, WIDTH};

    fn binary(levels: u32, max_width: i32) -> Layout {
        let mut count = 0;
        let tree = Tree::binary(levels, &mut || {
            count += 1;
            count.to_string()
        });
        Layout::new(&tree, max_width)
    }

    fn places(layout: &Layout) -> Vec<(i32, i32)> {
        layout.nodes.iter().map(|node| (node.x, node.y)).collect()
    }

    #[test]
    fn a_tree_of_one_node_has_no_wires() {
        let layout = binary(1, 80);
        assert_eq!(places(&layout), [(0, 0)]);
        assert_eq!(layout.edges.len(), 0);
        assert_eq!((layout.width, layout.height), (WIDTH, HEIGHT));
    }

    #[test]
    fn children_that_fit_go_side_by_side_under_the_middle_of_the_parent() {
        let layout = binary(2, 33);
        assert_eq!(places(&layout), [(9, 0), (0, 12), (18, 12)]);
        assert_eq!(
            [&layout.edges[0].points[..], &layout.edges[1].points[..]],
            [
                [(16, 7), (16, 9), (7, 9), (7, 11)],
                [(16, 7), (16, 9), (25, 9), (25, 11)]
            ]
        );
    }

    #[test]
    fn children_that_do_not_fit_go_in_more_lines_on_a_trunk() {
        let layout = binary(2, 32);
        assert_eq!(places(&layout), [(2, 0), (2, 12), (2, 24)]);
        assert_eq!(layout.width, 17);
        assert_eq!(
            layout.edges[1].points,
            [(9, 7), (9, 9), (0, 9), (0, 21), (9, 21), (9, 23)]
        );
    }

    #[test]
    fn the_level_does_not_depend_on_the_line() {
        for max_width in [32, 80] {
            let nodes = binary(3, max_width).nodes;
            let levels: Vec<usize> = nodes.iter().map(|node| node.level).collect();
            assert_eq!(levels, [0, 1, 2, 2, 1, 2, 2]);
            // An edge for each node but the root.
            let edges = binary(3, max_width).edges;
            let mut edge_levels: Vec<usize> = edges.iter().map(|edge| edge.level).collect();
            edge_levels.sort_unstable();
            assert_eq!(edge_levels, [1, 1, 2, 2, 2, 2]);
        }
    }

    #[test]
    fn many_children_fill_each_line_first() {
        let leaf = |name: &str| Tree {
            name: name.to_owned(),
            children: Vec::new(),
        };
        let tree = Tree {
            name: "root".to_owned(),
            children: ["a", "b", "c", "d", "e"].map(leaf).into(),
        };
        let rows: Vec<i32> = Layout::new(&tree, 40).nodes.iter().map(|it| it.y).collect();
        assert_eq!(rows, [0, 12, 12, 24, 24, 36]);
    }

    #[test]
    fn at_each_width_the_tree_fits_and_no_wire_or_node_covers_a_node() {
        for max_width in 25..620 {
            let layout = binary(6, max_width);
            assert!(layout.width <= max_width, "{} > {max_width}", layout.width);
            assert_eq!((layout.nodes.len(), layout.edges.len()), (63, 62));
            for (index, &(x, y)) in places(&layout).iter().enumerate() {
                assert!(x >= 0 && x + WIDTH <= layout.width);
                assert!(y >= 0 && y + HEIGHT <= layout.height);
                for (other_x, other_y) in &places(&layout)[index + 1..] {
                    assert!((x - other_x).abs() >= WIDTH || (y - other_y).abs() >= HEIGHT);
                }
                for pair in layout.edges.iter().flat_map(|edge| edge.points.windows(2)) {
                    let (from, to) = (pair[0].min(pair[1]), pair[0].max(pair[1]));
                    let apart = to.0 < x
                        || from.0 >= x + WIDTH
                        || from.1.max(to.1) < y
                        || from.1.min(to.1) >= y + HEIGHT;
                    assert!(apart, "width {max_width}: {pair:?} covers ({x}, {y})");
                }
            }
        }
    }
}
