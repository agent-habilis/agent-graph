//! A tree, and where its nodes and lines go. Positions are terminal cells.

use crate::role::Agent;

/// The columns of a node with enough room, and the least that a node can have.
pub(crate) const NODE_WIDTH: u16 = 15;
const WIDTH: i32 = NODE_WIDTH as i32;
const MIN_WIDTH: i32 = 5;
/// The rows of a node: its name and its role, with a border.
pub(crate) const NODE_HEIGHT: u16 = 4;
const HEIGHT: i32 = NODE_HEIGHT as i32;

/// The free cells between two siblings, and between two lines of nodes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gaps {
    x: i32,
    y: i32,
}

impl Gaps {
    pub(crate) const WIDE: Self = Self { x: 3, y: 5 };
    /// For a small window.
    pub(crate) const TIGHT: Self = Self { x: 1, y: 3 };

    /// The columns of these widths side by side.
    fn row_width(self, widths: impl Iterator<Item = i32>) -> i32 {
        widths
            .reduce(|total, width| total + self.x + width)
            .unwrap_or(0)
    }
}

/// The columns at the left of children in more than one line: the trunk that
/// goes down to each line, and a free column.
const TRUNK: i32 = 2;

/// The cells of a [`Machine`] around its nodes: the border and a free column at each
/// side, the border and the end of the line to the node at the top, and the border
/// at the bottom.
const MARGIN_X: i32 = 2;
const MARGIN_TOP: i32 = 2;
const MARGIN_BOTTOM: i32 = 1;

#[derive(Debug)]
pub(crate) struct Tree {
    pub(crate) agent: Agent,
    /// This node and all nodes below it are on the machine with this name.
    pub(crate) machine: Option<String>,
    pub(crate) children: Vec<Tree>,
}

impl Tree {
    /// A binary tree where each branch has `levels` nodes, at least one.
    pub(crate) fn binary(levels: u32, agent: &mut impl FnMut() -> Agent) -> Self {
        Self {
            agent: agent(),
            machine: None,
            children: if levels > 1 {
                vec![
                    Self::binary(levels - 1, agent),
                    Self::binary(levels - 1, agent),
                ]
            } else {
                Vec::new()
            },
        }
    }

    /// The node at the end of a path: the index of a child for each level.
    pub(crate) fn at(&mut self, path: &[usize]) -> Option<&mut Self> {
        path.iter()
            .try_fold(self, |tree, index| tree.children.get_mut(*index))
    }

    /// The columns that the tree takes with all siblings side by side.
    fn natural_width(&self, gaps: Gaps) -> i32 {
        let children = self.children.iter();
        let width = gaps
            .row_width(children.map(|child| child.natural_width(gaps)))
            .max(WIDTH);
        width + 2 * self.margin()
    }

    fn margin(&self) -> i32 {
        if self.machine.is_some() { MARGIN_X } else { 0 }
    }
}

/// A node of the tree, with its top-left cell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    /// The root has level 0.
    pub(crate) level: usize,
    pub(crate) agent: Agent,
}

/// The line from a parent to a child.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edge {
    /// The level of the child.
    pub(crate) level: usize,
    /// From the parent to the child.
    pub(crate) points: Vec<(i32, i32)>,
}

/// The box around the nodes that are on one machine, with its top-left cell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Machine {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) name: String,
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
    pub(crate) machines: Vec<Machine>,
}

impl Layout {
    /// Puts siblings side by side if they fit in `max_width` columns, and in more
    /// than one line under their parent if not. A node gets
    /// narrower when it has no room for its full width.
    pub(crate) fn new(tree: &Tree, max_width: i32, gaps: Gaps) -> Self {
        let max_width = max_width - 2 * tree.margin();
        let child_width = if tree.children.is_empty()
            || tree.natural_width(gaps) - 2 * tree.margin() <= max_width
        {
            max_width
        } else {
            max_width - TRUNK
        };
        let mut lines: Vec<Vec<Self>> = Vec::new();
        for child in &tree.children {
            let child = Self::new(child, child_width, gaps);
            match lines.last_mut() {
                Some(line)
                    if gaps
                        .row_width(line.iter().map(|layout| layout.width).chain([child.width]))
                        <= child_width =>
                {
                    line.push(child);
                }
                _ => lines.push(vec![child]),
            }
        }
        let node_width = child_width.clamp(MIN_WIDTH, WIDTH);
        let joined = Self::join(&tree.agent, node_width, lines, gaps);
        match &tree.machine {
            Some(name) => joined.on_machine(name),
            None => joined,
        }
    }

    fn on_machine(self, name: &str) -> Self {
        let mut boxed = self.moved(MARGIN_X, MARGIN_TOP);
        boxed.width += 2 * MARGIN_X;
        boxed.height += MARGIN_TOP + MARGIN_BOTTOM;
        boxed.center += MARGIN_X;
        boxed.machines.push(Machine {
            x: 0,
            y: 0,
            width: boxed.width,
            height: boxed.height,
            name: name.to_owned(),
        });
        boxed
    }

    /// A node over the lines of its children.
    fn join(agent: &Agent, node_width: i32, lines: Vec<Vec<Self>>, gaps: Gaps) -> Self {
        let left = if lines.len() > 1 { TRUNK } else { 0 };
        let widths = lines
            .iter()
            .map(|line| gaps.row_width(line.iter().map(|child| child.width)));
        let inner = widths.max().unwrap_or(0).max(node_width);
        // Over the middle of the first line, so the line down to it has no kink.
        let center = lines.first().map_or(node_width / 2, |line| {
            let last = &line[line.len() - 1];
            let line_width = gaps.row_width(line.iter().map(|child| child.width));
            let last_center = line_width - last.width + last.center;
            left + (inner - line_width) / 2 + i32::midpoint(line[0].center, last_center)
        });
        // In a very narrow tree the child can be too near the edge for that.
        let half = node_width / 2;
        let center = center.clamp(left + half, left + inner - node_width + half);
        let mut joined = Self {
            width: left + inner,
            height: HEIGHT,
            center,
            nodes: vec![Node {
                x: center - node_width / 2,
                y: 0,
                width: node_width,
                level: 0,
                agent: agent.clone(),
            }],
            edges: Vec::new(),
            machines: Vec::new(),
        };
        let first_bus = HEIGHT + gaps.y / 2;
        for (index, line) in lines.into_iter().enumerate() {
            let bus = joined.height + gaps.y / 2;
            let top = joined.height + gaps.y;
            let line_width = gaps.row_width(line.iter().map(|child| child.width));
            let mut x = left + (inner - line_width) / 2;
            for child in line {
                let mut points = vec![(center, HEIGHT), (center, first_bus)];
                if index > 0 {
                    points.extend([(0, first_bus), (0, bus)]);
                }
                points.extend([
                    (x + child.center, bus),
                    (x + child.center, top + child.nodes[0].y - 1),
                ]);
                joined.edges.push(Edge { level: 1, points });
                joined.height = joined.height.max(top + child.height);
                let width = child.width;
                joined.append(child, x, top);
                x += width + gaps.x;
            }
        }
        joined
    }

    fn append(&mut self, part: Self, x: i32, y: i32) {
        let part = part.moved(x, y);
        self.nodes.extend(part.nodes.into_iter().map(|node| Node {
            level: node.level + 1,
            ..node
        }));
        self.edges.extend(part.edges.into_iter().map(|edge| Edge {
            level: edge.level + 1,
            ..edge
        }));
        self.machines.extend(part.machines);
    }

    /// The same nodes, lines, and boxes at another place. The size does not change.
    fn moved(mut self, x: i32, y: i32) -> Self {
        for node in &mut self.nodes {
            node.x += x;
            node.y += y;
        }
        for point in self.edges.iter_mut().flat_map(|edge| &mut edge.points) {
            point.0 += x;
            point.1 += y;
        }
        for machine in &mut self.machines {
            machine.x += x;
            machine.y += y;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{Gaps, HEIGHT, Layout, MIN_WIDTH, Machine, Tree, WIDTH};
    use crate::role::{Agent, Role};

    fn worker(name: &str) -> Agent {
        Agent {
            name: name.to_owned(),
            role: Role::Worker,
        }
    }

    fn binary(levels: u32, max_width: i32) -> Layout {
        let mut count = 0;
        let tree = Tree::binary(levels, &mut || {
            count += 1;
            worker(&count.to_string())
        });
        Layout::new(&tree, max_width, Gaps::WIDE)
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
        assert_eq!(places(&layout), [(9, 0), (0, 9), (18, 9)]);
        assert_eq!(
            [&layout.edges[0].points[..], &layout.edges[1].points[..]],
            [
                [(16, 4), (16, 6), (7, 6), (7, 8)],
                [(16, 4), (16, 6), (25, 6), (25, 8)]
            ]
        );
    }

    #[test]
    fn children_that_do_not_fit_go_in_more_lines_on_a_trunk() {
        let layout = binary(2, 32);
        assert_eq!(places(&layout), [(2, 0), (2, 9), (2, 18)]);
        assert_eq!(layout.width, 17);
        assert_eq!(
            layout.edges[1].points,
            [(9, 4), (9, 6), (0, 6), (0, 15), (9, 15), (9, 17)]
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
            agent: worker(name),
            machine: None,
            children: Vec::new(),
        };
        let tree = Tree {
            agent: worker("root"),
            machine: None,
            children: ["a", "b", "c", "d", "e"].map(leaf).into(),
        };
        let rows: Vec<i32> = Layout::new(&tree, 40, Gaps::WIDE)
            .nodes
            .iter()
            .map(|it| it.y)
            .collect();
        assert_eq!(rows, [0, 9, 9, 18, 18, 27]);
    }

    #[test]
    fn a_node_gets_narrower_only_without_room_for_its_full_width() {
        let widths = |max_width| {
            let nodes = binary(2, max_width).nodes;
            nodes.iter().map(|node| node.width).collect::<Vec<_>>()
        };
        assert_eq!(widths(17), [WIDTH, WIDTH, WIDTH]);
        assert_eq!(widths(12), [10, 10, 10]);
        assert_eq!(widths(1), [MIN_WIDTH, MIN_WIDTH, MIN_WIDTH]);
    }

    #[test]
    fn at_each_width_the_tree_fits_and_no_wire_or_node_covers_a_node() {
        let mut count = 0;
        let tree = Tree::binary(6, &mut || {
            count += 1;
            worker(&count.to_string())
        });
        for (max_width, gaps) in (15..620).flat_map(|it| [(it, Gaps::WIDE), (it, Gaps::TIGHT)]) {
            let layout = Layout::new(&tree, max_width, gaps);
            assert!(layout.width <= max_width, "{} > {max_width}", layout.width);
            assert_eq!((layout.nodes.len(), layout.edges.len()), (63, 62));
            for (index, node) in layout.nodes.iter().enumerate() {
                let (x, y, width) = (node.x, node.y, node.width);
                assert!(x >= 0 && x + width <= layout.width);
                assert!(y >= 0 && y + HEIGHT <= layout.height);
                for other in &layout.nodes[index + 1..] {
                    let beside = x + width <= other.x || other.x + other.width <= x;
                    assert!(beside || (y - other.y).abs() >= HEIGHT);
                }
                for pair in layout.edges.iter().flat_map(|edge| edge.points.windows(2)) {
                    let (from, to) = (pair[0].min(pair[1]), pair[0].max(pair[1]));
                    let apart = to.0 < x
                        || from.0 >= x + width
                        || from.1.max(to.1) < y
                        || from.1.min(to.1) >= y + HEIGHT;
                    assert!(apart, "width {max_width}: {pair:?} covers ({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn a_machine_is_a_box_around_a_node_and_all_nodes_below_it() {
        let mut count = 0;
        let mut tree = Tree::binary(3, &mut || {
            count += 1;
            worker(&count.to_string())
        });
        tree.at(&[1]).expect("a child").machine = Some("laptop".to_owned());
        assert!(tree.at(&[1, 0, 0]).is_none(), "it is below the last level");
        let layout = Layout::new(&tree, 80, Gaps::WIDE);
        let [
            Machine {
                x,
                y,
                width,
                height,
                ..
            },
        ] = layout.machines[..]
        else {
            panic!("one machine: {:?}", layout.machines);
        };
        assert_eq!((x, y, width, height), (36, 9, 37, 16));
        let inside: Vec<&str> = layout
            .nodes
            .iter()
            .filter(|node| {
                node.x > x
                    && node.x + node.width < x + width
                    && node.y > y
                    && node.y + HEIGHT < y + height
            })
            .map(|node| node.agent.name.as_str())
            .collect();
        assert_eq!(inside, ["5", "6", "7"]);
        // The line goes through the border, to the node.
        let node = &layout.nodes[4];
        assert!(
            layout
                .edges
                .iter()
                .any(|edge| { edge.points.last() == Some(&(node.x + WIDTH / 2, node.y - 1)) })
        );
    }

    #[test]
    fn at_each_width_machines_fit_and_hold_only_their_own_nodes() {
        let mut count = 0;
        let mut tree = Tree::binary(6, &mut || {
            count += 1;
            worker(&count.to_string())
        });
        let paths: [&[usize]; 3] = [&[0, 0, 0], &[0, 1, 1, 1], &[1, 0]];
        for path in paths {
            tree.at(path).expect("a node").machine = Some("laptop".to_owned());
        }
        for (max_width, gaps) in (19..620).flat_map(|it| [(it, Gaps::WIDE), (it, Gaps::TIGHT)]) {
            let layout = Layout::new(&tree, max_width, gaps);
            assert!(layout.width <= max_width, "{} > {max_width}", layout.width);
            let mut held = Vec::new();
            for machine in &layout.machines {
                let (left, top) = (machine.x, machine.y);
                let (right, bottom) = (left + machine.width, top + machine.height);
                assert!(left >= 0 && right <= layout.width && bottom <= layout.height);
                let mut inside = 0;
                for node in &layout.nodes {
                    let (node_right, node_bottom) = (node.x + node.width, node.y + HEIGHT);
                    if node.x > left && node_right < right && node.y > top && node_bottom < bottom {
                        inside += 1;
                    } else {
                        let apart = node_right <= left
                            || node.x >= right
                            || node_bottom <= top
                            || node.y >= bottom;
                        assert!(apart, "width {max_width}: a border covers a node");
                    }
                }
                held.push(inside);
            }
            assert_eq!(held, [7, 3, 15], "width {max_width}");
        }
    }
}
