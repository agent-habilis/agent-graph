//! The full-screen view of `agent-graph topology`. For now it shows an example
//! tree, not a graph.

use std::ops::ControlFlow;
use std::rc::Rc;
use std::{io, iter};

use visage_tui::terminal::{
    self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind, Size,
};
use visage_tui::{
    AlignItems, Animation, Attrs, Border, Color, ComponentBox, DivProps, FlexDirection,
    JustifyContent, Padding, Position, Side, Signal, Step, TextProps, View, Wire,
};

use crate::names::Names;
use crate::role::{Agent, Role};
use crate::tree::{Edge, Gaps, Layout, Machine, NODE_HEIGHT, Node, Tree};

/// 63 nodes: higher than any window, also a wide one.
const LEVELS: u32 = 6;
const TITLE: &str = " agent-graph topology";
// Made up, until the screen shows a real graph.
const GRAPH: &str = "code-review";
const GOSSIP: &str = "misty-harbor";
const OPEN_NODES: usize = 1;
/// The path to the top node of each machine, and its name.
const MACHINES: [(&[usize], &str); 4] = [
    (&[0, 0, 0], "laptop"),
    (&[0, 1, 0, 1], "build-server"),
    (&[1, 0], "gpu-box"),
    (&[1, 1, 1], "cloud-vm"),
];
/// The first one that fits in the window is shown.
const HELP: [&str; 3] = [
    " q: quit   Home: root   scroll: drag, wheel, j/k, PgUp/PgDn",
    " q: quit   j/k, wheel: scroll",
    " q: quit",
];
/// The rows of the header, and of the footer.
const BAR_HEIGHT: u16 = 1;
/// The columns of ` 100% `, at the right of the footer.
const PROGRESS_WIDTH: i32 = 6;
/// The rows of one key press or one wheel step.
const STEP: i32 = 3;

/// Shows the example tree on the terminal until the user quits.
///
/// # Errors
///
/// When stdin or stdout is not a terminal, or on an I/O error of it.
pub fn show() -> io::Result<()> {
    let mut names = Names::new(fastrand::Rng::new());
    // The root is the first one, and the only leader.
    let mut roles = iter::once(Role::Leader).chain(iter::repeat_with(|| {
        let others = Role::ALL.into_iter().filter(|role| *role != Role::Leader);
        let others: Vec<Role> = others.collect();
        fastrand::choice(others).unwrap_or(Role::Default)
    }));
    let mut tree = Tree::binary(LEVELS, &mut || Agent {
        name: names.next(),
        role: roles.next().unwrap_or(Role::Default),
    });
    for (path, name) in MACHINES {
        if let Some(node) = tree.at(path) {
            node.machine = Some(name.to_owned());
        }
    }
    // The first layout is for a wide terminal: `screen` makes the real one.
    let camera = Camera::new(tree, (i32::MAX, 0));
    let shown = camera.clone();
    terminal::run(
        |size| {
            shown.resize(size.peek());
            screen(shown, size)
        },
        |event, size| on_event(&camera, event, size),
    )
}

/// The layout of the tree for the width of the window, and the rows of it that
/// the window shows. It scrolls only up and down: the layout fits the width.
#[derive(Clone)]
struct Camera {
    tree: Rc<Tree>,
    layout: Signal<Rc<Layout>>,
    /// The first row in the window.
    top: Signal<i32>,
    /// The row of the layout that the mouse holds, during a drag.
    held: Signal<Option<i32>>,
}

impl Camera {
    fn new(tree: Tree, size: Size) -> Self {
        Self {
            layout: Signal::new(Rc::new(Layout::new(&tree, size.0, gaps(size)))),
            tree: Rc::new(tree),
            top: Signal::new(0),
            held: Signal::new(None),
        }
    }

    /// The cell of the layout at the top left of the window. A layout that is
    /// smaller than the window goes in the middle of it.
    fn offset(&self, size: Size) -> (i32, i32) {
        let window = window(size);
        let layout = self.layout.get();
        let x = (layout.width - window.0).min(0) / 2;
        let y = if layout.height <= window.1 {
            (layout.height - window.1) / 2
        } else {
            self.top.get().clamp(0, layout.height - window.1)
        };
        (x, y)
    }

    /// How far down the window is, in percent. `None` when all of the tree is visible.
    fn progress(&self, size: Size) -> Option<i32> {
        let hidden = self.layout.get().height - window(size).1;
        (hidden > 0).then(|| self.offset(size).1 * 100 / hidden)
    }

    /// Makes the layout for a new size, and keeps the first node of the window
    /// where it is.
    fn resize(&self, size: Size) {
        let old = self.layout.peek();
        let new = Layout::new(&self.tree, size.0, gaps(size));
        let top = self.top.peek();
        let below = old.nodes.iter().enumerate();
        let first = below
            .filter(|(_, node)| node.y >= top)
            .min_by_key(|(_, node)| node.y);
        if let Some((index, node)) = first
            && top > 0
        {
            self.top.set(new.nodes[index].y - (node.y - top));
        }
        self.layout.set(Rc::new(new));
    }

    /// Starts from what the window shows, so a move after an edge has an effect
    /// at once.
    fn scroll(&self, size: Size, rows: i32) {
        let bottom = self.layout.peek().height - window(size).1;
        self.top
            .set((self.offset(size).1 + rows).clamp(0, bottom.max(0)));
    }

    /// Moves the tree with the mouse: the row under the pointer at the press
    /// stays under it, also after the pointer went past an edge and came back.
    fn drag(&self, size: Size, mouse: MouseEvent) {
        let row = i32::from(mouse.row);
        if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
            self.held.set(Some(self.offset(size).1 + row));
        } else if mouse.kind == MouseEventKind::Drag(MouseButton::Left) {
            if let Some(held) = self.held.peek() {
                self.top.set(held - row);
            }
        } else if mouse.kind == MouseEventKind::Up(MouseButton::Left) {
            self.held.set(None);
        }
    }
}

/// Less free space in a small window, such as a phone, so that more nodes fit.
fn gaps(size: Size) -> Gaps {
    if size.0 < 60 || size.1 < 30 {
        Gaps::TIGHT
    } else {
        Gaps::WIDE
    }
}

fn help(size: Size) -> &'static str {
    let width = usize::try_from(size.0 - PROGRESS_WIDTH).unwrap_or(0);
    let fits = HELP.into_iter().find(|text| text.len() <= width);
    fits.unwrap_or("")
}

/// The part of the terminal that shows the tree: between the header and the footer.
fn window(size: Size) -> Size {
    (size.0, (size.1 - 2 * i32::from(BAR_HEIGHT)).max(0))
}

fn screen(camera: Camera, size: Signal<Size>) -> ComponentBox {
    Box::pin(
        #[coroutine]
        static move || {
            loop {
                let page = DivProps {
                    flex_grow: 1,
                    padding: Padding {
                        top: BAR_HEIGHT,
                        bottom: BAR_HEIGHT,
                        ..Padding::default()
                    },
                    ..DivProps::default()
                };
                let window = DivProps {
                    flex_grow: 1,
                    scroll: camera.offset(size.get()),
                    ..DivProps::default()
                };
                // Each one is a component, so a scroll does not render the tree and
                // the header again.
                let tree = View::component(canvas, camera.layout.clone());
                yield Step::View(View::div(
                    page,
                    vec![
                        View::component(header, (camera.layout.clone(), size.clone())),
                        View::div(window, vec![tree]),
                        View::component(footer, (camera.clone(), size.clone())),
                    ],
                ));
            }
        },
    )
}

/// A row at one side of the screen that is always visible, with a text at each end.
fn bar(side: Side, left: View, right: View) -> View {
    let props = DivProps {
        position: Position::Fixed(side),
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        height: Some(BAR_HEIGHT),
        fg: Color::Black,
        bg: Color::White,
        ..DivProps::default()
    };
    View::div(props, vec![left, right])
}

/// The two ends of the header: the first pair that fits in the width. The gossip is
/// the first part to go, and the title is the last.
fn header_texts(total: usize, width: i32) -> (String, String) {
    let filled = total.saturating_sub(OPEN_NODES);
    let named = format!("{TITLE} · {GRAPH}");
    let pairs = [
        (
            named.clone(),
            format!(" {filled}/{total} nodes · {GOSSIP} "),
        ),
        (named.clone(), format!(" {filled}/{total} nodes ")),
        (named, format!(" {filled}/{total} ")),
        (TITLE.to_owned(), format!(" {filled}/{total} ")),
    ];
    let width = usize::try_from(width).unwrap_or(0);
    pairs
        .into_iter()
        .find(|(left, right)| left.chars().count() + right.chars().count() <= width)
        .unwrap_or_else(|| (TITLE.to_owned(), String::new()))
}

fn header((layout, size): (Signal<Rc<Layout>>, Signal<Size>)) -> ComponentBox {
    Box::pin(
        #[coroutine]
        static move || {
            loop {
                let title = TextProps {
                    attrs: Attrs::BOLD,
                    ..TextProps::default()
                };
                let (left, right) = header_texts(layout.get().nodes.len(), size.get().0);
                yield Step::View(bar(
                    Side::Top,
                    View::styled_text(title, &left),
                    View::text(&right),
                ));
            }
        },
    )
}

fn footer((camera, size): (Camera, Signal<Size>)) -> ComponentBox {
    Box::pin(
        #[coroutine]
        static move || {
            loop {
                let size = size.get();
                let progress = camera
                    .progress(size)
                    .map_or_else(String::new, |percent| format!("{percent}% "));
                yield Step::View(bar(
                    Side::Bottom,
                    View::text(help(size)),
                    View::text(&progress),
                ));
            }
        },
    )
}

fn canvas(layout: Signal<Rc<Layout>>) -> ComponentBox {
    Box::pin(
        #[coroutine]
        static move || {
            loop {
                let layout = layout.get();
                let props = DivProps {
                    position: Position::At(0, 0),
                    width: u16::try_from(layout.width).ok(),
                    height: u16::try_from(layout.height).ok(),
                    ..DivProps::default()
                };
                let mut children = vec![View::wires(layout.edges.iter().map(wire).collect())];
                children.extend(layout.machines.iter().map(machine_box));
                children.extend(layout.nodes.iter().map(square));
                yield Step::View(View::div(props, children));
            }
        },
    )
}

/// How the nodes of one level look: the lines of the square, its background, and
/// the name in it.
struct Look {
    border: Color,
    fill: Color,
    text: Color,
    attrs: Attrs,
    /// The edges that go to this level.
    edge: Color,
}

/// One look for each level, so that the nodes of a level that continues on more
/// lines are easy to find.
const LOOKS: [Look; 6] = [
    Look {
        border: Color::BrightWhite,
        fill: Color::Magenta,
        text: Color::BrightWhite,
        attrs: Attrs::BOLD,
        edge: Color::Inherit,
    },
    Look {
        border: Color::Cyan,
        fill: Color::Inherit,
        text: Color::BrightCyan,
        attrs: Attrs::BOLD,
        edge: Color::Cyan,
    },
    Look {
        border: Color::Black,
        fill: Color::Yellow,
        text: Color::Black,
        attrs: Attrs::NONE,
        edge: Color::Yellow,
    },
    Look {
        border: Color::Green,
        fill: Color::Inherit,
        text: Color::BrightGreen,
        attrs: Attrs::UNDERLINE,
        edge: Color::Green,
    },
    Look {
        border: Color::BrightWhite,
        fill: Color::Blue,
        text: Color::BrightWhite,
        attrs: Attrs::ITALIC,
        edge: Color::Blue,
    },
    Look {
        border: Color::Red,
        fill: Color::Inherit,
        text: Color::BrightRed,
        attrs: Attrs::NONE,
        edge: Color::Red,
    },
];

/// One animation for each level, and then the first one again.
const FLOWS: [Animation; 3] = [Animation::Dots, Animation::Dashes, Animation::Pulse];

fn wire(edge: &Edge) -> Wire {
    let look = &LOOKS[edge.level % LOOKS.len()];
    Wire {
        points: edge.points.clone(),
        color: look.edge,
        start: Some('○'),
        end: Some('▼'),
        animation: Some(FLOWS[(edge.level - 1) % FLOWS.len()]),
        ..Wire::default()
    }
}

/// Has no fill, so the lines under it are visible.
fn machine_box(machine: &Machine) -> View {
    let props = DivProps {
        position: Position::At(machine.x, machine.y),
        width: u16::try_from(machine.width).ok(),
        height: u16::try_from(machine.height).ok(),
        border: Border::Round,
        border_fg: Color::BrightBlack,
        title: Some(machine.name.clone()),
        fg: Color::BrightWhite,
        ..DivProps::default()
    };
    View::div(props, Vec::new())
}

fn square(node: &Node) -> View {
    let look = &LOOKS[node.level % LOOKS.len()];
    let props = DivProps {
        position: Position::At(node.x, node.y),
        width: u16::try_from(node.width).ok(),
        height: Some(NODE_HEIGHT),
        border: Border::Single,
        border_fg: look.border,
        bg: look.fill,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..DivProps::default()
    };
    let text = TextProps {
        fg: look.text,
        attrs: look.attrs,
        ..TextProps::default()
    };
    let role = TextProps {
        fg: look.text,
        ..TextProps::default()
    };
    View::div(
        props,
        vec![
            View::styled_text(text, &node.agent.name),
            View::styled_text(role, node.agent.role.label()),
        ],
    )
}

fn on_event(camera: &Camera, event: &Event, size: Size) -> ControlFlow<()> {
    if let Event::Resize(..) = event {
        camera.resize(size);
    } else if let Event::Key(key) = event {
        if key.kind == KeyEventKind::Release {
            return ControlFlow::Continue(());
        }
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        if matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
            || (control && key.code == KeyCode::Char('c'))
        {
            return ControlFlow::Break(());
        }
        if key.code == KeyCode::Home {
            camera.top.set(0);
        } else if let Some(rows) = key_scroll(key.code, size) {
            camera.scroll(size, rows);
        }
    } else if let Event::Mouse(mouse) = event {
        camera.drag(size, *mouse);
        if mouse.kind == MouseEventKind::ScrollUp {
            camera.scroll(size, -STEP);
        } else if mouse.kind == MouseEventKind::ScrollDown {
            camera.scroll(size, STEP);
        }
    }
    ControlFlow::Continue(())
}

/// The rows that a key scrolls.
fn key_scroll(code: KeyCode, size: Size) -> Option<i32> {
    let page = (window(size).1 - STEP).max(1);
    let keys = [
        (KeyCode::Down, 'j', STEP),
        (KeyCode::Up, 'k', -STEP),
        (KeyCode::PageDown, ' ', page),
        (KeyCode::PageUp, 'b', -page),
    ];
    keys.into_iter()
        .find(|(key, letter, _)| code == *key || code == KeyCode::Char(*letter))
        .map(|(_, _, rows)| rows)
}

#[cfg(test)]
mod tests {
    use std::ops::ControlFlow;

    use visage_tui::Signal;
    use visage_tui::runtime::{Runtime, render_frame};
    use visage_tui::terminal::{
        Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind, Size,
    };
    use visage_tui::tui::layout_state::LayoutState;

    use super::{Camera, HELP, header_texts, on_event, screen};
    use crate::role::{Agent, Role};
    use crate::tree::Tree;

    const SIZE: Size = (40, 12);

    fn camera(levels: u32, size: Size) -> Camera {
        let mut count = 0;
        let tree = Tree::binary(levels, &mut || {
            count += 1;
            Agent {
                name: format!("node-{count}"),
                role: if count == 1 {
                    Role::Leader
                } else {
                    Role::Worker
                },
            }
        });
        Camera::new(tree, size)
    }

    fn press(camera: &Camera, code: KeyCode) -> ControlFlow<()> {
        let event = Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        on_event(camera, &event, SIZE)
    }

    fn rows(camera: &Camera, size: Size) -> Vec<String> {
        let mut app = Runtime::terminal(screen(camera.clone(), Signal::new(size)));
        let (_, buffer) = render_frame(&mut app, &mut LayoutState::new(), None, size.0, size.1);
        let width = usize::try_from(size.0).expect("a test screen has a small width");
        let rows = buffer.chars.chunks(width);
        rows.map(|row| row.concat().trim_end().to_owned()).collect()
    }

    #[test]
    fn a_small_tree_is_in_the_middle_of_the_window() {
        let shown = rows(&camera(2, (35, 15)), (35, 15));
        let expected = [
            " agent-graph topology          2/3",
            "",
            "          ┌─────────────┐",
            "          │   node-1    │",
            "          │  \u{f04aa} leader   │",
            "          └─────────────┘",
            "                 ○",
            "         ┌───────┴───────┐",
            "         ▼               ▼",
            "  ┌─────────────┐ ┌─────────────┐",
            "  │   node-2    │ │   node-3    │",
            "  │  \u{f1322} worker   │ │  \u{f1322} worker   │",
            "  └─────────────┘ └─────────────┘",
        ];
        assert_eq!(shown[..expected.len()], expected);
    }

    #[test]
    fn a_line_that_is_too_wide_continues_below_on_a_trunk() {
        let shown = rows(&camera(2, (17, 16)), (17, 16));
        let expected = [
            " agent-graph top…",
            "  ┌─────────────┐",
            "  │   node-1    │",
            "  │  \u{f04aa} leader   │",
            "  └─────────────┘",
            "         ○",
            "┌────────┤",
            "│        ▼",
            "│ ┌─────────────┐",
            "│ │   node-2    │",
            "│ │  \u{f1322} worker   │",
            "│ └─────────────┘",
            "•",
            "└────────┐",
            "         ▼",
        ];
        assert_eq!(shown[..expected.len()], expected);
    }

    #[test]
    fn home_goes_back_to_the_root() {
        let camera = camera(6, SIZE);
        let first = rows(&camera, SIZE);
        assert!(first[2].contains("node-1"), "{first:?}");
        for code in [KeyCode::Down, KeyCode::PageDown, KeyCode::Char('j')] {
            assert!(press(&camera, code).is_continue());
            assert_ne!(rows(&camera, SIZE), first);
        }
        assert!(press(&camera, KeyCode::Home).is_continue());
        assert_eq!(rows(&camera, SIZE), first);
    }

    #[test]
    fn scroll_stops_at_each_end_and_comes_back_at_once() {
        let camera = camera(6, SIZE);
        for _ in 0..500 {
            let _ = press(&camera, KeyCode::Down);
        }
        let end = camera.layout.peek().height - 10;
        assert_eq!(camera.offset(SIZE).1, end);
        let _ = press(&camera, KeyCode::Up);
        assert_eq!(camera.offset(SIZE).1, end - 3);
        for _ in 0..500 {
            let _ = press(&camera, KeyCode::Char('k'));
        }
        assert_eq!(camera.offset(SIZE).1, 0);
    }

    #[test]
    fn a_drag_keeps_the_held_row_under_the_pointer_and_does_not_go_sideways() {
        let camera = camera(6, SIZE);
        let mouse = |kind, column, row| {
            let modifiers = KeyModifiers::NONE;
            let event = Event::Mouse(MouseEvent {
                kind,
                column,
                row,
                modifiers,
            });
            assert!(on_event(&camera, &event, SIZE).is_continue());
        };
        let button = MouseButton::Left;
        let (x, y) = camera.offset(SIZE);

        mouse(MouseEventKind::Drag(button), 1, 1);
        assert_eq!(camera.offset(SIZE), (x, y), "nothing is held yet");

        mouse(MouseEventKind::Down(button), 20, 5);
        mouse(MouseEventKind::Drag(button), 2, 3);
        assert_eq!(camera.offset(SIZE), (x, y + 2));
        // Past the top, and back.
        mouse(MouseEventKind::Drag(button), 30, 10);
        assert_eq!(camera.offset(SIZE), (x, 0));
        mouse(MouseEventKind::Drag(button), 12, 3);
        assert_eq!(camera.offset(SIZE), (x, y + 2));

        mouse(MouseEventKind::Up(button), 12, 3);
        mouse(MouseEventKind::Drag(button), 0, 0);
        assert_eq!(camera.offset(SIZE), (x, y + 2), "the drag is over");
    }

    #[test]
    fn a_new_width_makes_a_new_layout_and_keeps_the_first_node_in_place() {
        let camera = camera(6, SIZE);
        let (index, row) = (20, 4);
        camera.top.set(camera.layout.peek().nodes[index].y - row);
        let name = format!("node-{}", index + 1);
        assert!(rows(&camera, SIZE)[6].contains(&name));
        for width in [120, 60, 30] {
            let _ = on_event(&camera, &Event::Resize(0, 0), (width, 12));
            assert!(camera.layout.peek().width <= width);
            assert!(rows(&camera, (width, 12))[6].contains(&name), "{width}");
        }
    }

    #[test]
    fn a_small_window_has_tight_gaps_and_a_short_help() {
        let wide = camera(2, (80, 40));
        assert_eq!(rows(&wide, (80, 40))[39], HELP[0]);
        let tight = [(59, 40), (80, 29)];
        for size in tight {
            let height = camera(2, size).layout.peek().height;
            assert!(height < wide.layout.peek().height, "{size:?}");
        }
        assert!(rows(&wide, (40, 12))[11].starts_with(HELP[1]));
        assert!(rows(&wide, (20, 12))[11].starts_with(HELP[2]));
    }

    #[test]
    fn the_header_and_the_footer_stay_during_a_scroll() {
        let camera = camera(6, SIZE);
        let first = rows(&camera, SIZE);
        assert_eq!(first[0], " agent-graph topology             62/63");
        assert!(first[11].ends_with(" 0%"), "{first:?}");
        for _ in 0..500 {
            let _ = press(&camera, KeyCode::Down);
        }
        let last = rows(&camera, SIZE);
        assert_eq!(last[0], first[0]);
        assert!(last[11].starts_with(HELP[1]) && last[11].ends_with(" 100%"));
        assert!(
            last[10].contains("┘"),
            "the last row of the tree is not covered"
        );
    }

    #[test]
    fn a_narrow_header_drops_the_gossip_first_and_the_title_last() {
        let header = |width| {
            let (left, right) = header_texts(63, width);
            format!("{left}|{right}")
        };
        let cases = [
            (
                63,
                " agent-graph topology · code-review| 62/63 nodes · misty-harbor ",
            ),
            (62, " agent-graph topology · code-review| 62/63 nodes "),
            (47, " agent-graph topology · code-review| 62/63 "),
            (41, " agent-graph topology| 62/63 "),
            (27, " agent-graph topology|"),
        ];
        for (width, expected) in cases {
            assert_eq!(header(width), expected, "{width}");
        }
    }

    #[test]
    fn q_and_escape_quit() {
        let camera = camera(1, SIZE);
        assert!(press(&camera, KeyCode::Char('q')).is_break());
        assert!(press(&camera, KeyCode::Esc).is_break());
        assert!(press(&camera, KeyCode::Enter).is_continue());
    }
}
