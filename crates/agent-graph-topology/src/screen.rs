//! The full-screen view of `agent-graph topology`. For now it shows an example
//! tree, not a graph.

use std::io;
use std::ops::ControlFlow;
use std::rc::Rc;

use visage_tui::terminal::{
    self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind, Size,
};
use visage_tui::view::{Align, Border, Justify};
use visage_tui::{BoxProps, ComponentBox, Signal, Step, View};

use crate::names::Names;
use crate::tree::{Layout, NODE_HEIGHT, NODE_WIDTH, Tree};

/// 63 nodes, 573 x 67 cells: larger than most terminals in both directions.
const LEVELS: u32 = 6;
const HELP: &str = " drag/arrows/hjkl/wheel: scroll   PgUp/PgDn: page   Home: root   q: quit";
const HELP_HEIGHT: i32 = 1;
/// The cells of one key press or one wheel step. Columns are about half as wide
/// as rows are high.
const STEP_X: i32 = 6;
const STEP_Y: i32 = 3;

/// Shows the example tree on the terminal until the user quits.
///
/// # Errors
///
/// When stdin or stdout is not a terminal, or on an I/O error of it.
pub fn show() -> io::Result<()> {
    let mut names = Names::new(fastrand::Rng::new());
    let layout = Rc::new(Layout::new(&Tree::binary(LEVELS, &mut || names.next())));
    let camera = Camera::new(&layout);
    let shown = camera.clone();
    terminal::run(
        |size| screen(layout, shown, size),
        |event, size| on_event(&camera, event, size),
    )
}

/// Which part of the canvas the window shows.
#[derive(Clone)]
struct Camera {
    canvas: Size,
    /// The middle of the window, as a cell of the canvas. A new window size
    /// keeps it. The root is the middle of the top.
    center: Signal<(i32, i32)>,
    /// The canvas cell that the mouse holds, during a drag.
    held: Signal<Option<(i32, i32)>>,
}

impl Camera {
    fn new(layout: &Layout) -> Self {
        Self {
            canvas: (layout.width, layout.height),
            center: Signal::new((layout.width / 2, 0)),
            held: Signal::new(None),
        }
    }

    /// The canvas cell at the top left of a window. A canvas that is smaller than
    /// the window goes in the middle of it.
    fn offset(&self, window: Size) -> (i32, i32) {
        let along = |center: i32, canvas: i32, shown: i32| {
            if canvas <= shown {
                (canvas - shown) / 2
            } else {
                (center - shown / 2).clamp(0, canvas - shown)
            }
        };
        let (x, y) = self.center.get();
        (
            along(x, self.canvas.0, window.0),
            along(y, self.canvas.1, window.1),
        )
    }

    /// Starts from what the window shows, so a move after an edge has an effect
    /// at once.
    fn scroll(&self, window: Size, by: (i32, i32)) {
        let (x, y) = self.offset(window);
        self.move_to(window, (x + by.0, y + by.1));
    }

    fn move_to(&self, window: Size, offset: (i32, i32)) {
        self.center
            .set((offset.0 + window.0 / 2, offset.1 + window.1 / 2));
    }

    /// Moves the canvas with the mouse: the cell under the pointer at the press
    /// stays under it, also after the pointer went past an edge and came back.
    fn drag(&self, window: Size, mouse: MouseEvent) {
        let (column, row) = (i32::from(mouse.column), i32::from(mouse.row));
        if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
            let (x, y) = self.offset(window);
            self.held.set(Some((x + column, y + row)));
        } else if mouse.kind == MouseEventKind::Drag(MouseButton::Left) {
            if let Some((x, y)) = self.held.peek() {
                self.move_to(window, (x - column, y - row));
            }
        } else if mouse.kind == MouseEventKind::Up(MouseButton::Left) {
            self.held.set(None);
        }
    }
}

/// The part of the terminal that shows the tree.
fn window(size: Size) -> Size {
    (size.0, (size.1 - HELP_HEIGHT).max(0))
}

fn screen(layout: Rc<Layout>, camera: Camera, size: Signal<Size>) -> ComponentBox {
    Box::pin(
        #[coroutine]
        static move || {
            loop {
                let tree = BoxProps {
                    flex: 1,
                    scroll: camera.offset(window(size.get())),
                    ..BoxProps::default()
                };
                yield Step::View(View::boxed(
                    BoxProps {
                        flex: 1,
                        ..BoxProps::default()
                    },
                    vec![
                        // Its own component, so a scroll does not render it again.
                        View::boxed(tree, vec![View::component(canvas, Rc::clone(&layout))]),
                        View::text(HELP),
                    ],
                ));
            }
        },
    )
}

fn canvas(layout: Rc<Layout>) -> ComponentBox {
    Box::pin(
        #[coroutine]
        static move || {
            let props = BoxProps {
                at: Some((0, 0)),
                width: u16::try_from(layout.width).ok(),
                height: u16::try_from(layout.height).ok(),
                ..BoxProps::default()
            };
            loop {
                let mut children = vec![View::wires(layout.wires.clone())];
                children.extend(layout.nodes.iter().map(|(x, y, name)| node(*x, *y, name)));
                yield Step::View(View::boxed(props.clone(), children));
            }
        },
    )
}

fn node(x: i32, y: i32, name: &str) -> View {
    let props = BoxProps {
        at: Some((x, y)),
        width: Some(NODE_WIDTH),
        height: Some(NODE_HEIGHT),
        border: Border::Single,
        align: Align::Center,
        justify: Justify::Center,
        ..BoxProps::default()
    };
    View::boxed(props, vec![View::text(name)])
}

fn on_event(camera: &Camera, event: &Event, size: Size) -> ControlFlow<()> {
    let window = window(size);
    let by = if let Event::Key(key) = event {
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
            camera.center.set((camera.canvas.0 / 2, 0));
            return ControlFlow::Continue(());
        }
        key_scroll(key.code, window)
    } else if let Event::Mouse(mouse) = event {
        camera.drag(window, *mouse);
        wheel_scroll(mouse.kind, mouse.modifiers.contains(KeyModifiers::SHIFT))
    } else {
        None
    };
    if let Some(by) = by {
        camera.scroll(window, by);
    }
    ControlFlow::Continue(())
}

fn key_scroll(code: KeyCode, window: Size) -> Option<(i32, i32)> {
    let page = (window.1 - STEP_Y).max(1);
    let keys = [
        (KeyCode::Left, 'h', (-STEP_X, 0)),
        (KeyCode::Down, 'j', (0, STEP_Y)),
        (KeyCode::Up, 'k', (0, -STEP_Y)),
        (KeyCode::Right, 'l', (STEP_X, 0)),
        (KeyCode::PageDown, ' ', (0, page)),
        (KeyCode::PageUp, 'b', (0, -page)),
    ];
    keys.into_iter()
        .find(|(key, letter, _)| code == *key || code == KeyCode::Char(*letter))
        .map(|(_, _, by)| by)
}

fn wheel_scroll(kind: MouseEventKind, shift: bool) -> Option<(i32, i32)> {
    let wheel = [
        (MouseEventKind::ScrollUp, (0, -STEP_Y)),
        (MouseEventKind::ScrollDown, (0, STEP_Y)),
        (MouseEventKind::ScrollLeft, (-STEP_X, 0)),
        (MouseEventKind::ScrollRight, (STEP_X, 0)),
    ];
    let (_, (x, y)) = wheel.into_iter().find(|(wheel, _)| *wheel == kind)?;
    // Shift turns the wheel sideways, for a mouse with one wheel.
    Some(if shift && x == 0 {
        (y.signum() * STEP_X, 0)
    } else {
        (x, y)
    })
}

#[cfg(test)]
mod tests {
    use std::ops::ControlFlow;
    use std::rc::Rc;

    use visage_tui::Signal;
    use visage_tui::runtime::{Runtime, render_frame};
    use visage_tui::terminal::{
        Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind, Size,
    };
    use visage_tui::tui::layout_state::LayoutState;

    use super::{Camera, on_event, screen};
    use crate::tree::{Layout, Tree};

    const SIZE: Size = (40, 12);

    fn layout(levels: u32) -> Rc<Layout> {
        let mut count = 0;
        Rc::new(Layout::new(&Tree::binary(levels, &mut || {
            count += 1;
            format!("node-{count}")
        })))
    }

    fn press(camera: &Camera, code: KeyCode) -> ControlFlow<()> {
        let event = Event::Key(KeyEvent::new(code, KeyModifiers::NONE));
        on_event(camera, &event, SIZE)
    }

    fn rows(layout: &Rc<Layout>, camera: &Camera, size: Size) -> Vec<String> {
        let component = screen(Rc::clone(layout), camera.clone(), Signal::new(size));
        let mut app = Runtime::terminal(component);
        let (_, buffer) = render_frame(&mut app, &mut LayoutState::new(), None, size.0, size.1);
        let width = usize::try_from(size.0).expect("a test screen has a small width");
        let rows = buffer.chars.chunks(width);
        rows.map(|row| row.concat().trim_end().to_owned()).collect()
    }

    #[test]
    fn a_small_tree_is_in_the_middle_of_the_window() {
        let layout = layout(2);
        let shown = rows(&layout, &Camera::new(&layout), (35, 20));
        let expected = [
            "          ┌─────────────┐",
            "          │             │",
            "          │             │",
            "          │   node-1    │",
            "          │             │",
            "          │             │",
            "          └─────────────┘",
            "                 │",
            "                 │",
            "        ┌────────┴────────┐",
            "        │                 │",
            "        │                 │",
            " ┌─────────────┐   ┌─────────────┐",
        ];
        assert_eq!(shown[..expected.len()], expected);
    }

    #[test]
    fn it_opens_on_the_root_and_home_goes_back_to_it() {
        let layout = layout(6);
        let camera = Camera::new(&layout);
        let first = rows(&layout, &camera, SIZE);
        assert!(first[3].contains("node-1"), "{first:?}");
        for code in [KeyCode::Down, KeyCode::PageDown, KeyCode::Char('l')] {
            assert!(press(&camera, code).is_continue());
            assert_ne!(rows(&layout, &camera, SIZE), first);
        }
        assert!(press(&camera, KeyCode::Home).is_continue());
        assert_eq!(rows(&layout, &camera, SIZE), first);
    }

    #[test]
    fn scroll_stops_at_each_edge_and_comes_back_at_once() {
        let layout = layout(6);
        let camera = Camera::new(&layout);
        let window = (40, 11);
        for _ in 0..500 {
            let _ = press(&camera, KeyCode::Right);
            let _ = press(&camera, KeyCode::Down);
        }
        let end = (layout.width - 40, layout.height - 11);
        assert_eq!(camera.offset(window), end);
        let _ = press(&camera, KeyCode::Left);
        let _ = press(&camera, KeyCode::Up);
        assert_eq!(camera.offset(window), (end.0 - 6, end.1 - 3));
        for _ in 0..500 {
            let _ = press(&camera, KeyCode::Char('h'));
            let _ = press(&camera, KeyCode::Char('k'));
        }
        assert_eq!(camera.offset(window), (0, 0));
    }

    #[test]
    fn a_drag_keeps_the_held_cell_under_the_pointer() {
        let layout = layout(6);
        let camera = Camera::new(&layout);
        let window = (40, 11);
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
        let (x, y) = camera.offset(window);

        mouse(MouseEventKind::Drag(button), 1, 1);
        assert_eq!(camera.offset(window), (x, y), "nothing is held yet");

        mouse(MouseEventKind::Down(button), 20, 5);
        mouse(MouseEventKind::Drag(button), 12, 3);
        assert_eq!(camera.offset(window), (x + 8, y + 2));
        // Past the top edge, and back.
        mouse(MouseEventKind::Drag(button), 30, 10);
        assert_eq!(camera.offset(window), (x - 10, 0));
        mouse(MouseEventKind::Drag(button), 12, 3);
        assert_eq!(camera.offset(window), (x + 8, y + 2));

        mouse(MouseEventKind::Up(button), 12, 3);
        mouse(MouseEventKind::Drag(button), 0, 0);
        assert_eq!(camera.offset(window), (x + 8, y + 2), "the drag is over");
    }

    #[test]
    fn q_and_escape_quit() {
        let camera = Camera::new(&layout(1));
        assert!(press(&camera, KeyCode::Char('q')).is_break());
        assert!(press(&camera, KeyCode::Esc).is_break());
        assert!(press(&camera, KeyCode::Enter).is_continue());
    }
}
