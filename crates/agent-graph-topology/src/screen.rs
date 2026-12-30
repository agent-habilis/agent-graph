//! The full-screen view of `agent-graph topology`. For now it shows an example
//! tree, not a graph.

use std::io;
use std::ops::ControlFlow;
use std::rc::Rc;

use visage_tui::terminal::{
    self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind, Size,
};
use visage_tui::view::{Align, Border, Justify};
use visage_tui::{
    Animation, Attrs, BoxProps, Color, ComponentBox, Signal, Step, TextProps, View, Wire,
};

use crate::names::Names;
use crate::tree::{Edge, Gaps, Layout, NODE_HEIGHT, Node, Tree};

/// 63 nodes: higher than any window, also a wide one.
const LEVELS: u32 = 6;
/// The first one that fits in the window is shown.
const HELP: [&str; 3] = [
    " q: quit   Home: root   scroll: drag, wheel, j/k, PgUp/PgDn",
    " q: quit   j/k, wheel: scroll",
    " q: quit",
];
const HELP_HEIGHT: i32 = 1;
/// The rows of one key press or one wheel step.
const STEP: i32 = 3;

/// Shows the example tree on the terminal until the user quits.
///
/// # Errors
///
/// When stdin or stdout is not a terminal, or on an I/O error of it.
pub fn show() -> io::Result<()> {
    let mut names = Names::new(fastrand::Rng::new());
    let tree = Tree::binary(LEVELS, &mut || names.next());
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
    let width = usize::try_from(size.0).unwrap_or(0);
    let fits = HELP.into_iter().find(|text| text.len() <= width);
    fits.unwrap_or("")
}

/// The part of the terminal that shows the tree.
fn window(size: Size) -> Size {
    (size.0, (size.1 - HELP_HEIGHT).max(0))
}

fn screen(camera: Camera, size: Signal<Size>) -> ComponentBox {
    Box::pin(
        #[coroutine]
        static move || {
            loop {
                let window = BoxProps {
                    flex: 1,
                    scroll: camera.offset(size.get()),
                    ..BoxProps::default()
                };
                let help_look = TextProps {
                    attrs: Attrs::DIM,
                    ..TextProps::default()
                };
                // Its own component, so a scroll does not render it again.
                let tree = View::component(canvas, camera.layout.clone());
                yield Step::View(View::boxed(
                    BoxProps {
                        flex: 1,
                        ..BoxProps::default()
                    },
                    vec![
                        View::boxed(window, vec![tree]),
                        View::styled_text(help_look, help(size.get())),
                    ],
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
                let props = BoxProps {
                    at: Some((0, 0)),
                    width: u16::try_from(layout.width).ok(),
                    height: u16::try_from(layout.height).ok(),
                    ..BoxProps::default()
                };
                let mut children = vec![View::wires(layout.edges.iter().map(wire).collect())];
                children.extend(layout.nodes.iter().map(square));
                yield Step::View(View::boxed(props, children));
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

fn square(node: &Node) -> View {
    let look = &LOOKS[node.level % LOOKS.len()];
    let props = BoxProps {
        at: Some((node.x, node.y)),
        width: u16::try_from(node.width).ok(),
        height: Some(NODE_HEIGHT),
        border: Border::Single,
        border_fg: look.border,
        bg: look.fill,
        align: Align::Center,
        justify: Justify::Center,
        ..BoxProps::default()
    };
    let text = TextProps {
        fg: look.text,
        attrs: look.attrs,
        ..TextProps::default()
    };
    View::boxed(props, vec![View::styled_text(text, &node.name)])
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

    use super::{Camera, HELP, on_event, screen};
    use crate::tree::Tree;

    const SIZE: Size = (40, 12);

    fn camera(levels: u32, size: Size) -> Camera {
        let mut count = 0;
        let tree = Tree::binary(levels, &mut || {
            count += 1;
            format!("node-{count}")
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
        let shown = rows(&camera(2, (35, 12)), (35, 12));
        let expected = [
            "",
            "          ┌─────────────┐",
            "          │   node-1    │",
            "          └─────────────┘",
            "                 ○",
            "         ┌───────┴───────┐",
            "         ▼               ▼",
            "  ┌─────────────┐ ┌─────────────┐",
            "  │   node-2    │ │   node-3    │",
            "  └─────────────┘ └─────────────┘",
        ];
        assert_eq!(shown[..expected.len()], expected);
    }

    #[test]
    fn a_line_that_is_too_wide_continues_below_on_a_trunk() {
        let shown = rows(&camera(2, (17, 15)), (17, 15));
        let expected = [
            "  ┌─────────────┐",
            "  │   node-1    │",
            "  └─────────────┘",
            "         ○",
            "┌────────┤",
            "│        ▼",
            "│ ┌─────────────┐",
            "│ │   node-2    │",
            "│ └─────────────┘",
            "│",
            "•────────┐",
            "         ▼",
            "  ┌─────────────┐",
            "  │   node-3    │",
        ];
        assert_eq!(shown[..expected.len()], expected);
    }

    #[test]
    fn home_goes_back_to_the_root() {
        let camera = camera(6, SIZE);
        let first = rows(&camera, SIZE);
        assert!(first[1].contains("node-1"), "{first:?}");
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
        let end = camera.layout.peek().height - 11;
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
        assert!(rows(&camera, SIZE)[5].contains(&name));
        for width in [120, 60, 30] {
            let _ = on_event(&camera, &Event::Resize(0, 0), (width, 12));
            assert!(camera.layout.peek().width <= width);
            assert!(rows(&camera, (width, 12))[5].contains(&name), "{width}");
        }
    }

    #[test]
    fn a_small_window_has_tight_gaps_and_a_short_help() {
        let wide = camera(2, (80, 40));
        assert_eq!(rows(&wide, (80, 40))[39].trim(), HELP[0].trim());
        let tight = [(59, 40), (80, 29)];
        for size in tight {
            let height = camera(2, size).layout.peek().height;
            assert!(height < wide.layout.peek().height, "{size:?}");
        }
        assert_eq!(rows(&wide, (40, 12))[11].trim(), HELP[1].trim());
        assert_eq!(rows(&wide, (20, 12))[11].trim(), HELP[2].trim());
    }

    #[test]
    fn q_and_escape_quit() {
        let camera = camera(1, SIZE);
        assert!(press(&camera, KeyCode::Char('q')).is_break());
        assert!(press(&camera, KeyCode::Esc).is_break());
        assert!(press(&camera, KeyCode::Enter).is_continue());
    }
}
