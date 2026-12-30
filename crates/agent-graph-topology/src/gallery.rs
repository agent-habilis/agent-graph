//! All mascots on one screen, to look at them.

use std::io;
use std::ops::ControlFlow;
use std::rc::Rc;

use visage_tui::terminal::{
    self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind, Size,
};
use visage_tui::{
    AlignItems, Attrs, ComponentBox, DivProps, FlexDirection, FlexWrap, JustifyContent, Signal,
    Step, TextProps, View,
};

use crate::mascot::Role;

/// The columns and rows of a mascot with its name, and the gap around it.
const CARD: Size = (12, 8);
const GAP: u16 = 2;

/// Shows the mascots until the user quits.
///
/// # Errors
///
/// When stdin or stdout is not a terminal, or on an I/O error of it.
pub fn show_mascots() -> io::Result<()> {
    let top = Signal::new(0);
    let shown = top.clone();
    terminal::run(
        |size| gallery(size, shown),
        |event, size| on_event(&top, event, size),
    )
}

/// The rows that do not fit in the window.
fn hidden((width, height): Size) -> i32 {
    let gap = i32::from(GAP);
    let count = i32::try_from(Role::ALL.len()).unwrap_or(i32::MAX);
    let columns = ((width + gap) / (CARD.0 + gap)).max(1);
    let lines = (count + columns - 1) / columns;
    (lines * (CARD.1 + gap) - gap - height).max(0)
}

fn gallery(size: Signal<Size>, top: Signal<i32>) -> ComponentBox {
    Box::pin(
        #[coroutine]
        static move || {
            loop {
                let page = DivProps {
                    flex_grow: 1,
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    justify_content: JustifyContent::Center,
                    gap: GAP,
                    scroll: (0, top.get().min(hidden(size.get()))),
                    ..DivProps::default()
                };
                yield Step::View(View::div(page, Role::ALL.map(card).into()));
            }
        },
    )
}

fn card(role: Role) -> View {
    let props = DivProps {
        width: u16::try_from(CARD.0).ok(),
        height: u16::try_from(CARD.1).ok(),
        align_items: AlignItems::Center,
        gap: 1,
        ..DivProps::default()
    };
    let name = TextProps {
        attrs: Attrs::BOLD,
        ..TextProps::default()
    };
    View::div(
        props,
        vec![
            View::sprite(Rc::from([role.portrait()])),
            View::styled_text(name, role.name()),
        ],
    )
}

fn on_event(top: &Signal<i32>, event: &Event, size: Size) -> ControlFlow<()> {
    let mut rows = 0;
    if let Event::Key(key) = event {
        if key.kind == KeyEventKind::Release {
            return ControlFlow::Continue(());
        }
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        if matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
            || (control && key.code == KeyCode::Char('c'))
        {
            return ControlFlow::Break(());
        }
        if matches!(key.code, KeyCode::Down | KeyCode::Char('j')) {
            rows = 3;
        } else if matches!(key.code, KeyCode::Up | KeyCode::Char('k')) {
            rows = -3;
        }
    } else if let Event::Mouse(mouse) = event {
        if mouse.kind == MouseEventKind::ScrollDown {
            rows = 3;
        } else if mouse.kind == MouseEventKind::ScrollUp {
            rows = -3;
        }
    }
    if rows != 0 {
        let hidden = hidden(size);
        top.set((top.peek().min(hidden) + rows).clamp(0, hidden));
    }
    ControlFlow::Continue(())
}
