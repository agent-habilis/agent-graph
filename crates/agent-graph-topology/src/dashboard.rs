//! A mock of a dashboard for a running graph: a team fixes a bug, in a loop. All data
//! is made up. It shows what we want to see, not what the gossip can tell today.

mod story;

use std::io;
use std::ops::ControlFlow;
use std::time::Duration;

use story::{Agent, LENGTH, State, Story, TASKS, TEAM};
use visage_tui::terminal::{
    self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind, Size,
};
use visage_tui::{
    AlignItems, Animation, Attrs, Border, Color, ComponentBox, DivProps, FlexDirection,
    JustifyContent, Position, Side, Signal, Step, TextProps, View, Wire,
};

/// The time between two steps of the story.
const STEP: Duration = Duration::from_millis(500);
/// From this width on, the workers are side by side with the advisor at the left.
const WIDE: i32 = 78;
/// From this width on, the tasks are at the right.
const VERY_WIDE: i32 = 130;
const ADVISOR_WIDTH: i32 = 22;
const WORKER_HEIGHT: i32 = 8;
const LEADER_HEIGHT: i32 = 6;
const PULL_REQUEST_HEIGHT: i32 = 5;
/// The rows at the top that do not scroll.
const TOP_ROWS: i32 = 2;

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

fn hidden(size: Size) -> i32 {
    (page(&Story::at(0), size.0).1 - (size.1 - TOP_ROWS - bottom_rows(size.1))).max(0)
}

/// The rows at the bottom that do not scroll: the log with its border, and the footer.
fn bottom_rows(height: i32) -> i32 {
    let events = if height >= 36 { 6 } else { 3 };
    events + 3
}

fn screen(shown: Shown, size: Signal<Size>) -> ComponentBox {
    Box::pin(
        #[coroutine]
        static move || {
            loop {
                let (width, height) = size.get();
                let story = Story::at(shown.step.get());
                let (content, _) = page(&story, width);
                let window = DivProps {
                    scroll: (0, shown.top.get().min(hidden((width, height)))),
                    ..place(0, TOP_ROWS, width, height - TOP_ROWS - bottom_rows(height))
                };
                yield Step::View(View::div(
                    DivProps {
                        flex_grow: 1,
                        ..DivProps::default()
                    },
                    vec![
                        View::div(window, content),
                        View::div(
                            DivProps {
                                position: Position::Fixed(Side::Top),
                                ..DivProps::default()
                            },
                            vec![header(&story, width), legend(width)],
                        ),
                        View::div(
                            DivProps {
                                position: Position::Fixed(Side::Bottom),
                                ..DivProps::default()
                            },
                            vec![
                                log(&story, bottom_rows(height) - 1),
                                footer(&story, width, shown.paused.get()),
                            ],
                        ),
                    ],
                ));
            }
        },
    )
}

/// All that scrolls, and its rows.
fn page(story: &Story, width: i32) -> (Vec<View>, i32) {
    let inner = width - 2;
    let mut views = vec![at(1, 0, inner, 3, overall(story, inner))];
    let y = 3;
    if inner >= VERY_WIDE {
        let side = inner * 2 / 5;
        let main = inner - side - 2;
        let (map, map_height) = map(story, main);
        views.push(at(1, y, main, map_height, map));
        views.push(tasks(story, place(main + 3, y, side, TASKS_HEIGHT)));
        return (views, y + map_height);
    }
    let (map, map_height) = map(story, inner);
    // On a small window, the tasks are what one looks for first.
    let (map_y, tasks_y) = if inner >= WIDE - 2 {
        (y, y + map_height)
    } else {
        (y + TASKS_HEIGHT, y)
    };
    views.push(at(1, map_y, inner, map_height, map));
    views.push(tasks(story, place(1, tasks_y, inner, TASKS_HEIGHT)));
    (views, y + map_height + TASKS_HEIGHT)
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
        align_items: AlignItems::Center,
        ..props
    };
    View::div(props, rows)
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

/// The color of each agent. The models are the first part to go in a small window.
fn legend(width: i32) -> View {
    let with_models = width >= 114;
    let entries = TEAM.iter().map(|agent| {
        let name = if with_models {
            format!("{} · {}", agent.model, agent.role)
        } else {
            agent.role.to_owned()
        };
        row(1, vec![text(agent.color, "■"), dim(&name)])
    });
    let entries = row(if with_models { 2 } else { 1 }, entries.collect());
    row(1, vec![text(Color::Inherit, ""), entries])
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
fn overall(story: &Story, width: i32) -> Vec<View> {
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
    if width >= WIDE - 2 {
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
    vec![row(2, numbers), row(0, vec![alert])]
}

/// The team, and how the work goes through it. Returns the views and the rows.
fn map(story: &Story, width: i32) -> (Vec<View>, i32) {
    if width >= WIDE - 2 {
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

fn wide_map(story: &Story, width: i32) -> (Vec<View>, i32) {
    let left = ADVISOR_WIDTH + 4;
    let main = width - left;
    let center = left + main / 2;
    let workers_y = LEADER_HEIGHT + 4;
    let pull_y = workers_y + WORKER_HEIGHT + 3;
    let height = pull_y + PULL_REQUEST_HEIGHT;
    let leader_width = 38;
    let leader_x = center - leader_width / 2;
    let worker_width = (main - 2) / 3;

    let mut wires = Vec::new();
    let mut cards = Vec::new();
    for (x, agent) in (0..3)
        .map(|index| left + index * (worker_width + 1))
        .zip(story::workers())
    {
        let middle = x + worker_width / 2;
        let bus = LEADER_HEIGHT + 2;
        let down = vec![
            (center, LEADER_HEIGHT),
            (center, bus),
            (middle, bus),
            (middle, bus + 1),
        ];
        wires.push(edge(down, agent.color, '▼', story.is_working(agent)));
        let out = workers_y + WORKER_HEIGHT;
        let result = vec![
            (middle, out),
            (middle, out + 1),
            (center, out + 1),
            (center, out + 2),
        ];
        wires.push(edge(result, agent.color, '▼', story.hands_in(agent)));
        let props = place(x, workers_y, worker_width, WORKER_HEIGHT);
        cards.push(worker(story, agent, worker_width - 2, props));
    }
    // The three moments when the advisor speaks.
    let advises = story.advises();
    for (y, to, moment) in [
        (3, leader_x - 1, 0),
        (14, left - 1, 1),
        (23, leader_x - 1, 2),
    ] {
        let points = vec![(ADVISOR_WIDTH, y), (to, y)];
        let mut wire = edge(points, Color::Magenta, '▶', advises == Some(moment));
        wire.animation = Some(Animation::Dashes);
        wires.push(wire);
    }

    let label = story.assign_label();
    let label_width = i32::try_from(label.chars().count()).unwrap_or(0);
    let mut views = vec![View::wires(wires)];
    views.push(advisor(story, place(0, 0, ADVISOR_WIDTH, height)));
    views.push(leader(
        story,
        place(leader_x, 0, leader_width, LEADER_HEIGHT),
    ));
    let label_x = center - label_width / 2;
    views.push(at(
        label_x,
        LEADER_HEIGHT + 1,
        label_width,
        1,
        vec![View::text(&label)],
    ));
    views.extend(cards);
    let pull = place(leader_x, pull_y, leader_width, PULL_REQUEST_HEIGHT);
    views.push(pull_request(story, pull));
    (views, height)
}

/// The workers below each other. The work goes down at their left, and the results
/// at their right.
fn narrow_map(story: &Story, width: i32) -> (Vec<View>, i32) {
    let center = width / 2;
    let workers_y = LEADER_HEIGHT + 2;
    let pull_y = workers_y + 3 * WORKER_HEIGHT + 2;
    let mut wires = Vec::new();
    let mut cards = Vec::new();
    for (index, agent) in (0..3).zip(story::workers()) {
        let y = workers_y + index * WORKER_HEIGHT;
        let middle = y + WORKER_HEIGHT / 2;
        let bus = LEADER_HEIGHT + 1;
        let down = vec![
            (center, LEADER_HEIGHT),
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
        let props = place(2, y, width - 4, WORKER_HEIGHT);
        cards.push(worker(story, agent, width - 6, props));
    }
    let mut views = vec![View::wires(wires)];
    views.push(leader(story, place(0, 0, width, LEADER_HEIGHT)));
    views.extend(cards);
    views.push(pull_request(
        story,
        place(0, pull_y, width, PULL_REQUEST_HEIGHT),
    ));
    let advisor_y = pull_y + PULL_REQUEST_HEIGHT;
    let agent = &story::ADVISOR;
    let (first, second) = story.advice();
    let rows = vec![
        bold(agent.color, &format!("{} · {}", agent.name, agent.role)),
        dim(agent.model),
        text(agent.color, &format!("» {first}")),
        text(agent.color, &format!("» {second}")),
    ];
    views.push(card(
        agent.color,
        Some(agent.host),
        place(0, advisor_y, width, 6),
        rows,
    ));
    (views, advisor_y + 6)
}

fn leader(story: &Story, props: DivProps) -> View {
    let agent = &story::LEADER;
    let used = story.context();
    let context = vec![
        dim("context"),
        progress_bar(used, 10, agent.color),
        dim(&format!("{used}%")),
    ];
    let rows = vec![
        bold(agent.color, &format!("{} · {}", agent.name, agent.role)),
        dim(agent.model),
        text(Color::BrightWhite, story.leader_does()),
        row(1, context),
    ];
    card(agent.color, Some(agent.host), props, rows)
}

fn worker(story: &Story, agent: &Agent, width: i32, props: DivProps) -> View {
    let state = story.state(agent);
    let percent = story.agent_percent(agent);
    let (sign, color) = sign(state, story.step);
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
    let rows = vec![
        bold(Color::BrightWhite, agent.name),
        text(agent.color, agent.role),
        dim(agent.model),
        row(1, bar),
        text(Color::White, story.does(agent)),
        text(color, &format!("{sign} {word}")),
    ];
    let border = if state == State::NeedsUser {
        Color::BrightYellow
    } else {
        agent.color
    };
    card(border, Some(agent.host), props, rows)
}

fn pull_request(story: &Story, props: DivProps) -> View {
    let ready = story.percent() == 100;
    let color = if ready {
        Color::BrightGreen
    } else {
        Color::Yellow
    };
    let checks = story.checks().map(|(name, state)| {
        let (sign, sign_color) = sign(state, story.step);
        text(sign_color, &format!("{sign} {name}"))
    });
    let title = if ready {
        "pull request · ready to merge"
    } else {
        "pull request · draft"
    };
    let (added, removed, files) = story.changes();
    let changes = vec![
        text(Color::Green, &format!("+{added}")),
        text(Color::Red, &format!("-{removed}")),
        dim(&format!("{files} files")),
    ];
    let rows = vec![bold(color, title), row(1, changes), row(2, checks.into())];
    card(color, None, props, rows)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "props are always made for one view"
)]
fn advisor(story: &Story, props: DivProps) -> View {
    let agent = &story::ADVISOR;
    let (first, second) = story.advice();
    let moment = |index: i32, name: &str| {
        let now = story.advises() == Some(index);
        let look = if now { bold } else { text };
        look(
            if now { Color::BrightWhite } else { agent.color },
            &format!(" ◇ {name}"),
        )
    };
    let note = |value: &str| dim(&format!(" ┆ {value}"));
    let said = |value: &str| row(1, vec![dim(" ┆"), bold(agent.color, &format!("» {value}"))]);
    let rows = vec![
        bold(agent.color, &format!("     {}", agent.name)),
        text(agent.color, "  advisor · on call"),
        moment(0, "before a plan"),
        note(""),
        note("reads the plan,"),
        note("the diff, and"),
        note("every result"),
        note(""),
        note("last advice:"),
        said(first),
        said(second),
        note(""),
        note(""),
        moment(1, "same error x2"),
        note(""),
        note(&format!("calls{:>11}", story.advice_count())),
        note(&format!("tokens{:>10}", format!("{}k", story.tokens() / 5))),
        note(""),
        note("never writes"),
        note("the code itself"),
        note(""),
        note(""),
        moment(2, "before done"),
    ];
    let props = DivProps {
        border: Border::Single,
        border_fg: agent.color,
        title: Some(agent.model.to_owned()),
        ..props
    };
    View::div(props, rows)
}

/// One row for each task, and the border.
const TASKS_HEIGHT: i32 = 9;

fn tasks(story: &Story, props: DivProps) -> View {
    let wide = props.width.unwrap_or(0) >= 56;
    let rows = TASKS.iter().map(|task| {
        let state = task.state(story.step);
        let percent = task.percent(story.step);
        let (sign, color) = sign(state, story.step);
        let name = match state {
            State::Queued => dim(task.label),
            State::Working | State::NeedsUser => bold(Color::BrightWhite, task.label),
            State::Done => text(Color::White, task.label),
        };
        let mut cells = vec![
            text(color, &format!(" {sign}")),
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
    panel(&format!("tasks {done}/{total}"), props, rows.collect())
}

/// The last things that happened in the graph. The newest is at the bottom.
fn log(story: &Story, height: i32) -> View {
    let events = story.log();
    let count = usize::try_from(height - 2).unwrap_or(0);
    let first = events.len().saturating_sub(count);
    let rows = events[first..].iter().map(|event| {
        row(
            1,
            vec![
                dim(&format!(" {}", story::time_of(event.step))),
                text(event.color, event.sign),
                column(5, bold(event.color, event.who)),
                flexible(text(Color::White, &event.text)),
            ],
        )
    });
    let props = DivProps {
        height: u16::try_from(height).ok(),
        ..DivProps::default()
    };
    panel("log", props, rows.collect())
}

#[cfg(test)]
mod tests {
    use visage_tui::Signal;
    use visage_tui::runtime::{Runtime, render_frame};
    use visage_tui::tui::layout_state::LayoutState;

    use super::story::LENGTH;
    use super::{Shown, screen};

    fn rows(step: i32, size: (i32, i32)) -> Vec<String> {
        let shown = Shown {
            step: Signal::new(step),
            top: Signal::new(0),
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
                for part in ["tasks ", "─ log ─", "pull request", "nova · leader", "kite"] {
                    assert!(shown.contains(part), "{part} at {width}, step {step}");
                }
            }
        }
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
