//! A mock of a dashboard for a running graph: a team fixes a bug, in a loop. All data
//! is made up. It shows what we want to see, not what the gossip can tell today.

mod story;

use std::io;
use std::ops::ControlFlow;
use std::time::Duration;

use story::{Agent, LENGTH, State, Story};
use visage_tui::terminal::{
    self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind, Size,
};
use visage_tui::{
    AlignItems, Animation, Attrs, Border, Color, ComponentBox, DivProps, FlexDirection,
    JustifyContent, Padding, Position, Side, Signal, Step, TextProps, View, Wire,
};

/// The time between two steps of the story.
const STEP: Duration = Duration::from_millis(500);
/// With this many columns or more in the graph box, the workers are side by side.
const WIDE: i32 = 74;
/// From this height on, there is room for all entries of the tasks and the log.
const HIGH: i32 = 36;
/// Each agent has a card of the same size.
const CARD_HEIGHT: i32 = 7;
const MAX_CARD_WIDTH: i32 = 34;
/// One free column between a border and what is in it.
const SIDES: Padding = Padding {
    top: 0,
    right: 1,
    bottom: 0,
    left: 1,
};
/// The free columns between two cards.
const CARD_GAP: i32 = 4;
const PULL_REQUEST_HEIGHT: i32 = 6;
/// The rows over the graph box: the header, and the state of all work.
const TOP_ROWS: i32 = 3;

/// Shows the mock until the user quits.
///
/// # Errors
///
/// When stdin or stdout is not a terminal, or on an I/O error of it.
pub fn show_dashboard() -> io::Result<()> {
    let state = Shown {
        step: Signal::new(0),
        top: Signal::new(0),
        paused: Signal::new(false),
    };
    let (shown, ticking) = (state.clone(), state.clone());
    terminal::run_with_ticks(
        |size| screen(shown, size),
        |event, size| on_event(&state, event, size),
        STEP,
        || {
            if !ticking.paused.peek() {
                ticking.step.set((ticking.step.peek() + 1) % LENGTH);
            }
        },
    )
}

#[derive(Clone)]
struct Shown {
    step: Signal<i32>,
    top: Signal<i32>,
    paused: Signal<bool>,
}

fn on_event(shown: &Shown, event: &Event, size: Size) -> ControlFlow<()> {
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
        if key.code == KeyCode::Char(' ') {
            shown.paused.set(!shown.paused.peek());
        } else if matches!(key.code, KeyCode::Down | KeyCode::Char('j')) {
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
        shown
            .top
            .set((shown.top.peek().min(hidden) + rows).clamp(0, hidden));
    }
    ControlFlow::Continue(())
}

/// The rows of the map that do not fit in the graph box.
fn hidden(size: Size) -> i32 {
    let (width, height) = graph_window(size);
    (map(&Story::at(0), width).1 - height).max(0)
}

/// The columns and rows in the graph box. It takes all rows that are free.
fn graph_window((width, height): Size) -> Size {
    (
        width - 4,
        (height - TOP_ROWS - bottom_rows(height) - 2).max(0),
    )
}

/// How many entries the tasks and the log show.
fn entries(height: i32) -> i32 {
    if height >= HIGH { 5 } else { 2 }
}

/// The rows under the graph box: the tasks, the log, and the footer.
fn bottom_rows(height: i32) -> i32 {
    2 * (entries(height) + 2) + 1
}

fn screen(shown: Shown, size: Signal<Size>) -> ComponentBox {
    Box::pin(
        #[coroutine]
        static move || {
            loop {
                let size = size.get();
                let (width, height) = size;
                let story = Story::at(shown.step.get());
                let top = vec![header(&story, width), overall(&story, width - 2)];
                let bottom = vec![
                    tasks(&story, width, entries(height)),
                    log(&story, entries(height)),
                    footer(&story, width, shown.paused.get()),
                ];
                let fixed = |side, views| {
                    let props = DivProps {
                        position: Position::Fixed(side),
                        ..DivProps::default()
                    };
                    View::div(props, views)
                };
                yield Step::View(View::div(
                    DivProps {
                        flex_grow: 1,
                        ..DivProps::default()
                    },
                    vec![
                        graph(&story, size, shown.top.get()),
                        fixed(Side::Top, top),
                        fixed(Side::Bottom, bottom),
                    ],
                ));
            }
        },
    )
}

/// The box with all nodes. A map that is lower than the box is in the middle of it.
fn graph(story: &Story, size: Size, top: i32) -> View {
    let (width, height) = graph_window(size);
    let (views, rows) = map(story, width);
    let y = if rows <= height {
        (rows - height) / 2
    } else {
        top.min(rows - height)
    };
    let window = DivProps {
        width: u16::try_from(width).ok(),
        height: u16::try_from(height).ok(),
        scroll: (0, y),
        ..DivProps::default()
    };
    let props = place(0, TOP_ROWS, size.0, height + 2);
    panel("graph", props, vec![View::div(window, views)])
}

// The parts that a view is made of.

fn place(x: i32, y: i32, width: i32, height: i32) -> DivProps {
    DivProps {
        position: Position::At(x, y),
        width: u16::try_from(width).ok(),
        height: u16::try_from(height).ok(),
        ..DivProps::default()
    }
}

fn at(x: i32, y: i32, width: i32, height: i32, views: Vec<View>) -> View {
    View::div(place(x, y, width, height), views)
}

fn styled(fg: Color, attrs: Attrs, text: &str) -> View {
    let props = TextProps {
        fg,
        attrs,
        ..TextProps::default()
    };
    View::styled_text(props, text)
}

fn text(fg: Color, value: &str) -> View {
    styled(fg, Attrs::NONE, value)
}

fn bold(fg: Color, value: &str) -> View {
    styled(fg, Attrs::BOLD, value)
}

fn dim(value: &str) -> View {
    text(Color::BrightBlack, value)
}

fn row(gap: u16, views: Vec<View>) -> View {
    let props = DivProps {
        flex_direction: FlexDirection::Row,
        gap,
        ..DivProps::default()
    };
    View::div(props, views)
}

/// Takes the free columns of its row, and cuts what does not fit.
fn flexible(view: View) -> View {
    let props = DivProps {
        flex_grow: 1,
        flex_shrink: 1,
        ..DivProps::default()
    };
    View::div(props, vec![view])
}

/// A cell of a table.
fn column(width: u16, view: View) -> View {
    let props = DivProps {
        width: Some(width),
        ..DivProps::default()
    };
    View::div(props, vec![view])
}

/// A bar of `width` cells. The end of the full part moves by an eighth of a cell.
fn progress_bar(percent: i32, width: i32, color: Color) -> View {
    const PARTS: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
    let eighths = usize::try_from(percent.clamp(0, 100) * width * 8 / 100).unwrap_or(0);
    let full = format!("{}{}", "█".repeat(eighths / 8), PARTS[eighths % 8]);
    let cells = usize::try_from(width).unwrap_or(0);
    let rest = "░".repeat(cells - full.chars().count());
    row(0, vec![text(color, &full), dim(&rest)])
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "props are always made for one view"
)]
fn card(color: Color, title: Option<&str>, props: DivProps, rows: Vec<View>) -> View {
    let props = DivProps {
        border: Border::Single,
        border_fg: color,
        title: title.map(str::to_owned),
        padding: SIDES,
        align_items: AlignItems::Center,
        ..props
    };
    View::div(props, rows)
}

fn list(title: &str, entries: i32, rows: Vec<View>) -> View {
    let props = DivProps {
        height: u16::try_from(entries + 2).ok(),
        ..DivProps::default()
    };
    panel(title, props, rows)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "props are always made for one view"
)]
fn panel(title: &str, props: DivProps, rows: Vec<View>) -> View {
    let props = DivProps {
        border: Border::Round,
        border_fg: Color::BrightBlack,
        title: Some(title.to_owned()),
        padding: SIDES,
        fg: Color::White,
        ..props
    };
    View::div(props, rows)
}

/// The sign of a state, and its color. The sign of work in progress turns.
fn sign(state: State, step: i32) -> (&'static str, Color) {
    const TURN: [&str; 4] = ["◐", "◓", "◑", "◒"];
    match state {
        State::Queued => ("○", Color::BrightBlack),
        State::Working => {
            let index = usize::try_from(step.rem_euclid(4)).unwrap_or(0);
            (TURN[index], Color::BrightBlue)
        }
        State::NeedsUser => ("?", Color::BrightYellow),
        State::Done => ("✓", Color::BrightGreen),
    }
}

// The sections.

fn header(story: &Story, width: i32) -> View {
    let props = DivProps {
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        fg: Color::Black,
        bg: Color::White,
        ..DivProps::default()
    };
    let left = if width >= 60 {
        " agent-graph · fix-login · squad"
    } else {
        " agent-graph · fix-login"
    };
    let right = format!("{} ", story.clock());
    View::div(
        props,
        vec![bold(Color::Black, left), text(Color::Black, &right)],
    )
}

fn footer(story: &Story, width: i32, paused: bool) -> View {
    let props = DivProps {
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::SpaceBetween,
        fg: Color::Black,
        bg: Color::White,
        ..DivProps::default()
    };
    let help = match (width >= 60, paused) {
        (true, false) => " q: quit   space: pause   j/k, wheel: scroll",
        (true, true) => " q: quit   space: go on   j/k, wheel: scroll",
        (false, _) => " q: quit   space: pause",
    };
    let (done, total) = story.done();
    let count = format!("{} working · {done}/{total} done ", story.working());
    View::div(props, vec![View::text(help), View::text(&count)])
}

/// The state of all work: a bar, the numbers, and what waits for the user.
fn overall(story: &Story, width: i32) -> View {
    let percent = story.percent();
    let color = if percent == 100 {
        Color::BrightGreen
    } else {
        Color::BrightBlue
    };
    let mut numbers = vec![
        progress_bar(percent, (width / 3).clamp(8, 40), color),
        bold(Color::BrightWhite, &format!("{percent}%")),
        dim(&story.time_left()),
    ];
    if width >= WIDE {
        numbers.push(dim(&format!("{}k tokens", story.tokens())));
    }
    numbers.push(dim(&story.cost()));
    let alert = story.question().map_or_else(
        || dim("nothing waits for you"),
        |question| {
            let props = TextProps {
                fg: Color::Black,
                bg: Color::BrightYellow,
                attrs: Attrs::BOLD,
            };
            View::styled_text(props, &format!(" needs you · {question} "))
        },
    );
    // In a row, so that the color of the alert ends with its text.
    let props = DivProps {
        padding: SIDES,
        ..DivProps::default()
    };
    View::div(props, vec![row(2, numbers), row(0, vec![alert])])
}

/// The team, and how the work goes through it. Returns the views and the rows.
fn map(story: &Story, width: i32) -> (Vec<View>, i32) {
    if width >= WIDE {
        wide_map(story, width)
    } else {
        narrow_map(story, width)
    }
}

/// An edge that shows a flow only while there is one.
fn edge(points: Vec<(i32, i32)>, color: Color, end: char, flows: bool) -> Wire {
    Wire {
        points,
        color: if flows { color } else { Color::BrightBlack },
        end: Some(end),
        animation: flows.then_some(Animation::Dots),
        ..Wire::default()
    }
}

/// The advisor and the leader over the three workers, and the pull request below them.
fn wide_map(story: &Story, width: i32) -> (Vec<View>, i32) {
    let card_width = ((width - 2 * CARD_GAP) / 3).min(MAX_CARD_WIDTH);
    let left = (width - 3 * card_width - 2 * CARD_GAP) / 2;
    let column = |index: i32| left + index * (card_width + CARD_GAP);
    let middle = column(1);
    let center = middle + card_width / 2;
    let bus = CARD_HEIGHT + 2;
    let workers_y = bus + 2;
    let out = workers_y + CARD_HEIGHT;
    let pull_y = out + 3;

    let mut wires = Vec::new();
    let mut cards = Vec::new();
    for (index, agent) in (0..3).zip(story::workers()) {
        let x = column(index);
        let to = x + card_width / 2;
        let down = vec![
            (center, CARD_HEIGHT),
            (center, bus),
            (to, bus),
            (to, bus + 1),
        ];
        wires.push(edge(down, agent.color, '▼', story.is_working(agent)));
        let result = vec![
            (to, out),
            (to, out + 1),
            (center, out + 1),
            (center, out + 2),
        ];
        wires.push(edge(result, agent.color, '▼', story.hands_in(agent)));
        let props = place(x, workers_y, card_width, CARD_HEIGHT);
        cards.push(worker(story, agent, card_width - 4, props));
    }
    let row = CARD_HEIGHT / 2;
    let to_leader = vec![(left + card_width, row), (middle - 1, row)];
    wires.push(advice(story, to_leader, '▶'));

    let label = story.assign_label();
    let label_width = i32::try_from(label.chars().count()).unwrap_or(0);
    let label_x = center - label_width / 2;
    let mut views = vec![View::wires(wires)];
    views.push(advisor(story, place(left, 0, card_width, CARD_HEIGHT)));
    views.push(leader(story, place(middle, 0, card_width, CARD_HEIGHT)));
    views.push(at(
        label_x,
        CARD_HEIGHT + 1,
        label_width,
        1,
        vec![View::text(&label)],
    ));
    views.extend(cards);
    let pull = place(middle, pull_y, card_width, PULL_REQUEST_HEIGHT);
    views.push(pull_request(story, pull));
    (views, pull_y + PULL_REQUEST_HEIGHT)
}

/// The edge from the advisor to the leader: no other agent talks to the advisor.
fn advice(story: &Story, points: Vec<(i32, i32)>, end: char) -> Wire {
    let flows = story.advises();
    let mut wire = edge(points, story::ADVISOR.color, end, flows);
    wire.animation = flows.then_some(Animation::Dashes);
    wire
}

/// The cards below each other. The work goes down at their left, and the results at
/// their right.
fn narrow_map(story: &Story, width: i32) -> (Vec<View>, i32) {
    let center = width / 2;
    let card_width = width - 4;
    let leader_y = CARD_HEIGHT + 2;
    let leader_end = leader_y + CARD_HEIGHT;
    let bus = leader_end + 1;
    let workers_y = bus + 1;
    let pull_y = workers_y + 3 * CARD_HEIGHT + 2;
    let to_leader = vec![(center, CARD_HEIGHT), (center, leader_y - 1)];
    let mut wires = vec![advice(story, to_leader, '▼')];
    let mut cards = Vec::new();
    for (index, agent) in (0..3).zip(story::workers()) {
        let y = workers_y + index * CARD_HEIGHT;
        let middle = y + CARD_HEIGHT / 2;
        let down = vec![
            (center, leader_end),
            (center, bus),
            (0, bus),
            (0, middle),
            (1, middle),
        ];
        wires.push(edge(down, agent.color, '▶', story.is_working(agent)));
        let result = vec![
            (width - 2, middle),
            (width - 1, middle),
            (width - 1, pull_y - 2),
            (center, pull_y - 2),
            (center, pull_y - 1),
        ];
        wires.push(edge(result, agent.color, '▼', story.hands_in(agent)));
        let props = place(2, y, card_width, CARD_HEIGHT);
        cards.push(worker(story, agent, card_width - 4, props));
    }
    let mut views = vec![View::wires(wires)];
    views.push(advisor(story, place(2, 0, card_width, CARD_HEIGHT)));
    views.push(leader(story, place(2, leader_y, card_width, CARD_HEIGHT)));
    views.extend(cards);
    let pull = place(2, pull_y, card_width, PULL_REQUEST_HEIGHT);
    views.push(pull_request(story, pull));
    (views, pull_y + PULL_REQUEST_HEIGHT)
}

/// The card of an agent: its nickname, its role and its model, and three rows on what it does.
fn agent_card(agent: &Agent, border: Color, props: DivProps, rows: [View; 3]) -> View {
    let mut all = vec![bold(agent.color, agent.role.label()), dim(agent.model)];
    all.extend(rows);
    card(border, Some(agent.name), props, all)
}

fn state_text(state: State, word: &str, step: i32) -> View {
    let (sign, color) = sign(state, step);
    text(color, &format!("{sign} {word}"))
}

fn leader(story: &Story, props: DivProps) -> View {
    let agent = &story::LEADER;
    let used = story.context();
    let context = vec![
        dim("context"),
        progress_bar(used, 6, agent.color),
        dim(&format!("{used}%")),
    ];
    let state = if story.percent() == 100 {
        state_text(State::Done, "done", story.step)
    } else {
        state_text(State::Working, "working", story.step)
    };
    let does = text(Color::White, story.leader_does());
    agent_card(agent, agent.color, props, [row(1, context), does, state])
}

fn worker(story: &Story, agent: &Agent, width: i32, props: DivProps) -> View {
    let state = story.state(agent);
    let percent = story.agent_percent(agent);
    let word = match state {
        State::Queued => "idle",
        State::Working => "working",
        State::NeedsUser => "needs you",
        State::Done => "done",
    };
    let bar = vec![
        progress_bar(percent, (width - 6).clamp(4, 24), agent.color),
        dim(&format!("{percent:>3}%")),
    ];
    let border = if state == State::NeedsUser {
        Color::BrightYellow
    } else {
        agent.color
    };
    let does = text(Color::White, story.does(agent));
    let state = state_text(state, word, story.step);
    agent_card(agent, border, props, [row(1, bar), does, state])
}

fn advisor(story: &Story, props: DivProps) -> View {
    let agent = &story::ADVISOR;
    let (first, second) = story.advice();
    let state = if story.advises() {
        state_text(State::Working, "advises", story.step)
    } else if story.is_working(agent) {
        state_text(State::Working, "reviews", story.step)
    } else {
        state_text(State::Queued, "on call", story.step)
    };
    let rows = [text(Color::White, first), text(Color::White, second), state];
    agent_card(agent, agent.color, props, rows)
}

fn pull_request(story: &Story, props: DivProps) -> View {
    let (color, state) = if story.percent() == 100 {
        (Color::BrightGreen, "ready to merge")
    } else {
        (Color::Yellow, "draft")
    };
    let (added, removed, files) = story.changes();
    let changes = vec![
        text(Color::Green, &format!("+{added}")),
        text(Color::Red, &format!("-{removed}")),
        dim(&format!("{files} files")),
    ];
    let mut rows = vec![bold(color, state), row(1, changes)];
    for pair in story.checks().chunks(2) {
        let checks = pair
            .iter()
            .map(|(name, check)| state_text(*check, name, story.step));
        rows.push(row(2, checks.collect()));
    }
    card(color, Some("pull request"), props, rows)
}

fn tasks(story: &Story, width: i32, entries: i32) -> View {
    let count = usize::try_from(entries).unwrap_or(0);
    let wide = width >= 56;
    let rows = story.shown_tasks(count).into_iter().map(|task| {
        let state = task.state(story.step);
        let percent = task.percent(story.step);
        let (sign, color) = sign(state, story.step);
        let name = match state {
            State::Queued => dim(task.label),
            State::Working | State::NeedsUser => bold(Color::BrightWhite, task.label),
            State::Done => text(Color::White, task.label),
        };
        let mut cells = vec![
            text(color, sign),
            flexible(name),
            column(7, text(task.owner.color, task.owner.name)),
        ];
        if wide {
            let bar = if state == State::Queued {
                dim(task.waits_for)
            } else {
                progress_bar(percent, 12, color)
            };
            cells.push(column(12, bar));
        }
        cells.push(column(4, dim(&format!("{percent:>3}%"))));
        cells.push(column(5, dim(&format!("{:>4}", task.time(story.step)))));
        row(1, cells)
    });
    let (done, total) = story.done();
    list(&format!("tasks {done}/{total}"), entries, rows.collect())
}

/// The last things that happened in the graph. The newest is at the bottom.
fn log(story: &Story, entries: i32) -> View {
    let count = usize::try_from(entries).unwrap_or(0);
    let events = story.log();
    let first = events.len().saturating_sub(count);
    let rows = events[first..].iter().map(|event| {
        row(
            1,
            vec![
                dim(&story::time_of(event.step)),
                text(event.color, event.sign),
                column(7, bold(event.color, event.who)),
                flexible(text(Color::White, &event.text)),
            ],
        )
    });
    list("log", entries, rows.collect())
}

#[cfg(test)]
mod tests {
    use visage_tui::Signal;
    use visage_tui::runtime::{Runtime, render_frame};
    use visage_tui::tui::layout_state::LayoutState;

    use super::story::LENGTH;
    use super::{Shown, hidden, screen};

    fn rows(step: i32, size: (i32, i32)) -> Vec<String> {
        scrolled(step, size, 0)
    }

    fn scrolled(step: i32, size: (i32, i32), top: i32) -> Vec<String> {
        let shown = Shown {
            step: Signal::new(step),
            top: Signal::new(top),
            paused: Signal::new(false),
        };
        let mut app = Runtime::terminal(screen(shown, Signal::new(size)));
        let (_, buffer) = render_frame(&mut app, &mut LayoutState::new(), None, size.0, size.1);
        let width = usize::try_from(size.0).expect("a test screen has a small width");
        let rows = buffer.chars.chunks(width);
        rows.map(|row| row.concat().trim_end().to_owned()).collect()
    }

    #[test]
    fn each_step_shows_all_sections_at_each_width() {
        for step in 0..LENGTH {
            for width in [44, 80, 120, 180] {
                let shown = rows(step, (width, 90)).join("\n");
                for part in [
                    "tasks ",
                    "─ graph ─",
                    "─ log ─",
                    "pull request",
                    "opus 5.6",
                    "sonnet 5.6",
                ] {
                    assert!(shown.contains(part), "{part} at {width}, step {step}");
                }
            }
        }
    }

    #[test]
    fn a_scroll_moves_only_the_nodes() {
        let size = (48, 52);
        let (before, after) = (rows(20, size), scrolled(20, size, hidden(size)));
        let (first, end) = (4, 52 - 16);
        assert_eq!(before[..first], after[..first]);
        assert_eq!(before[end..], after[end..]);
        let has = |shown: &[String], part: &str| shown.iter().any(|row| row.contains(part));
        assert!(has(&before, "<sage>") && !has(&before, "pull request ─"));
        assert!(!has(&after[..end], "<sage>") && has(&after, "pull request ─"));
    }

    #[test]
    fn a_question_is_shown_only_while_it_waits() {
        let asks = |step| {
            rows(step, (80, 50))
                .iter()
                .any(|row| row.contains("needs you ·"))
        };
        assert!(!asks(27));
        assert!(asks(30));
        assert!(!asks(40));
    }
}
