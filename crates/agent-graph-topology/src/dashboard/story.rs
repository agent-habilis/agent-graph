//! The data source of the mock: a made-up run. All of it follows from the step, so each step
//! always looks the same.

use visage_tui::Color;

use crate::role::Role;

/// The steps of the story, and then it starts again.
pub(super) const LENGTH: i32 = 120;
/// The seconds that one step stands for.
const SECONDS: i32 = 10;
/// The steps in which the question to the user is open.
const QUESTION: (i32, i32) = (28, 38);
const FIRST_ADVICE: i32 = 6;
const SECOND_ADVICE: i32 = 46;
const THIRD_ADVICE: i32 = 80;

#[derive(Debug, PartialEq)]
pub(super) struct Agent {
    /// Its nickname in the room, in `<>` as everywhere on the screen.
    pub(super) name: &'static str,
    pub(super) role: Role,
    pub(super) model: &'static str,
    pub(super) host: &'static str,
    pub(super) color: Color,
}

pub(super) const LEADER: Agent = Agent {
    name: "<nova>",
    role: Role::Leader,
    model: "opus 5.6",
    host: "laptop",
    color: Color::Yellow,
};
const KITE: Agent = Agent {
    name: "<kite>",
    role: Role::Worker,
    model: "sonnet 5.6",
    host: "laptop",
    color: Color::BrightBlue,
};
const WREN: Agent = Agent {
    name: "<wren>",
    role: Role::Tester,
    model: "haiku 5.5",
    host: "build-box",
    color: Color::Green,
};
const FINCH: Agent = Agent {
    name: "<finch>",
    role: Role::Writer,
    model: "haiku 5.5",
    host: "laptop",
    color: Color::Cyan,
};
pub(super) const ADVISOR: Agent = Agent {
    name: "<sage>",
    role: Role::Advisor,
    model: "fable 5.2",
    host: "cloud",
    color: Color::Magenta,
};
const TEAM: [Agent; 5] = [LEADER, KITE, WREN, FINCH, ADVISOR];

pub(super) fn workers() -> [&'static Agent; 3] {
    [&TEAM[1], &TEAM[2], &TEAM[3]]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Queued,
    Working,
    NeedsUser,
    Done,
}

#[derive(Debug)]
pub(super) struct Task {
    pub(super) label: &'static str,
    pub(super) owner: Agent,
    /// What the owner does, for its card.
    does: &'static str,
    /// What must end before it can start.
    pub(super) waits_for: &'static str,
    start: i32,
    end: i32,
    /// The steps in which it waits for the user.
    question: Option<(i32, i32)>,
}

const fn task(
    label: &'static str,
    owner: Agent,
    does: &'static str,
    waits_for: &'static str,
    (start, end): (i32, i32),
) -> Task {
    Task {
        label,
        owner,
        does,
        waits_for,
        start,
        end,
        question: None,
    }
}

const TASKS: [Task; 7] = [
    task(
        "reproduce the bug",
        WREN,
        "reproduces it",
        "the plan",
        (10, 26),
    ),
    Task {
        question: Some(QUESTION),
        ..task(
            "fix the token expiry",
            KITE,
            "fixes expiry",
            "the plan",
            (12, 60),
        )
    },
    task(
        "update the docs",
        FINCH,
        "updates docs",
        "the plan",
        (16, 52),
    ),
    task(
        "test an expired session",
        WREN,
        "writes tests",
        "the bug",
        (30, 66),
    ),
    task("run all checks", WREN, "runs checks", "the fix", (68, 90)),
    task("review the diff", ADVISOR, "reviews", "the fix", (70, 84)),
    task(
        "open the pull request",
        LEADER,
        "opens the PR",
        "the review",
        (90, 98),
    ),
];

impl Task {
    pub(super) fn state(&self, step: i32) -> State {
        if step < self.start {
            State::Queued
        } else if step >= self.end {
            State::Done
        } else if self
            .question
            .is_some_and(|(from, to)| (from..to).contains(&step))
        {
            State::NeedsUser
        } else {
            State::Working
        }
    }

    /// Does not move while the task waits for the user.
    pub(super) fn percent(&self, step: i32) -> i32 {
        let waited = |until: i32| {
            self.question
                .map_or(0, |(from, to)| (until.min(to) - from).max(0))
        };
        let worked = |until: i32| until - self.start - waited(until);
        (worked(step.clamp(self.start, self.end)) * 100 / worked(self.end)).clamp(0, 100)
    }

    /// How long it took until now.
    pub(super) fn time(&self, step: i32) -> String {
        let steps = step.clamp(self.start, self.end) - self.start;
        if steps == 0 {
            String::new()
        } else {
            format!("{}m", (steps * SECONDS + 59) / 60)
        }
    }
}

#[derive(Debug)]
pub(super) struct LogEvent {
    pub(super) step: i32,
    pub(super) who: &'static str,
    pub(super) color: Color,
    /// What kind of event it is, as one character.
    pub(super) sign: &'static str,
    pub(super) text: String,
}

/// The time of day at a step.
pub(super) fn time_of(step: i32) -> String {
    let seconds = step * SECONDS;
    format!("14:{:02}:{:02}", 5 + seconds / 60, seconds % 60)
}

/// The run at one step.
#[derive(Debug)]
pub(super) struct Story {
    pub(super) step: i32,
}

impl Story {
    pub(super) fn at(step: i32) -> Self {
        Self { step }
    }

    pub(super) fn clock(&self) -> String {
        time_of(self.step)
    }

    /// At most `count` tasks. The oldest finished ones go first, and then the ones that
    /// are the furthest from their start.
    pub(super) fn shown_tasks(&self, count: usize) -> Vec<&'static Task> {
        let mut hidden = TASKS.len().saturating_sub(count);
        let mut shown: Vec<&Task> = TASKS.iter().collect();
        shown.retain(|task| {
            let hide = hidden > 0 && task.state(self.step) == State::Done;
            hidden -= usize::from(hide);
            !hide
        });
        shown.truncate(count);
        shown
    }

    pub(super) fn done(&self) -> (usize, usize) {
        let done = TASKS
            .iter()
            .filter(|task| task.state(self.step) == State::Done);
        (done.count(), TASKS.len())
    }

    pub(super) fn working(&self) -> usize {
        let states = TASKS.iter().map(|task| task.state(self.step));
        states.filter(|state| *state == State::Working).count()
    }

    /// Long tasks count for more.
    pub(super) fn percent(&self) -> i32 {
        let size = |task: &Task| task.end - task.start;
        let all: i32 = TASKS.iter().map(size).sum();
        let worked: i32 = TASKS
            .iter()
            .map(|task| task.percent(self.step) * size(task))
            .sum();
        worked / all
    }

    pub(super) fn time_left(&self) -> String {
        let end = TASKS.iter().map(|task| task.end).max().unwrap_or(0);
        let steps = end - self.step;
        if steps > 0 {
            format!("~{}m left", (steps * SECONDS + 59) / 60)
        } else {
            "finished".to_owned()
        }
    }

    /// In thousands.
    pub(super) fn tokens(&self) -> i32 {
        18 + self.step.min(98) * 4
    }

    pub(super) fn cost(&self) -> String {
        let cents = self.tokens() * 3 / 4;
        format!("${}.{:02}", cents / 100, cents % 100)
    }

    pub(super) fn question(&self) -> Option<&'static str> {
        (QUESTION.0..QUESTION.1)
            .contains(&self.step)
            .then_some("<kite>: keep the old cookie?")
    }

    fn tasks_of(agent: &Agent) -> impl Iterator<Item = &'static Task> {
        TASKS.iter().filter(move |task| task.owner == *agent)
    }

    /// The task that the agent has now, or its last one.
    fn current(&self, agent: &Agent) -> Option<&'static Task> {
        Self::tasks_of(agent)
            .filter(|task| task.start <= self.step)
            .last()
    }

    pub(super) fn state(&self, agent: &Agent) -> State {
        self.current(agent)
            .map_or(State::Queued, |task| task.state(self.step))
    }

    pub(super) fn is_working(&self, agent: &Agent) -> bool {
        self.state(agent) == State::Working
    }

    pub(super) fn agent_percent(&self, agent: &Agent) -> i32 {
        self.current(agent)
            .map_or(0, |task| task.percent(self.step))
    }

    pub(super) fn does(&self, agent: &Agent) -> &'static str {
        self.current(agent)
            .map_or("waits for work", |task| task.does)
    }

    /// The result of a task goes to the pull request for some steps after its end.
    pub(super) fn hands_in(&self, agent: &Agent) -> bool {
        Self::tasks_of(agent).any(|task| (task.end..task.end + 8).contains(&self.step))
    }

    pub(super) fn leader_does(&self) -> &'static str {
        match self.step {
            ..10 => "makes the plan",
            10..68 => "assigns the work",
            68..90 => "waits for review",
            90..98 => "opens the PR",
            _ => "all done",
        }
    }

    pub(super) fn assign_label(&self) -> String {
        let busy = workers()
            .into_iter()
            .filter(|agent| self.is_working(agent))
            .count();
        format!(" assign · {busy}/3 working ")
    }

    /// The part of the context window that the leader uses.
    pub(super) fn context(&self) -> i32 {
        12 + self.step.min(98) / 2
    }

    /// Lines added and removed, and files.
    pub(super) fn changes(&self) -> (i32, i32, i32) {
        let fix = TASKS[1].percent(self.step);
        let docs = TASKS[2].percent(self.step);
        let tests = TASKS[3].percent(self.step);
        let files = [fix, docs, tests].map(|percent| (percent + 49) / 50);
        (
            (fix * 64 + docs * 31 + tests * 119) / 100,
            fix * 38 / 100,
            files.iter().sum(),
        )
    }

    pub(super) fn checks(&self) -> [(&'static str, State); 4] {
        let state = |start: i32, end: i32| {
            if self.step < start {
                State::Queued
            } else if self.step < end {
                State::Working
            } else {
                State::Done
            }
        };
        [
            ("fmt", state(68, 70)),
            ("lint", state(70, 76)),
            ("tests", state(76, 90)),
            ("review", state(70, 84)),
        ]
    }

    pub(super) fn advises(&self) -> bool {
        [FIRST_ADVICE, SECOND_ADVICE, THIRD_ADVICE]
            .into_iter()
            .any(|start| (start..start + 6).contains(&self.step))
    }

    fn advice_count(&self) -> usize {
        let moments = [FIRST_ADVICE, SECOND_ADVICE, THIRD_ADVICE];
        moments.iter().filter(|start| **start <= self.step).count()
    }

    /// The last advice, in two short lines.
    pub(super) fn advice(&self) -> (&'static str, &'static str) {
        match self.advice_count() {
            0 => ("none yet", ""),
            1 => ("find the cause", "before the fix"),
            2 => ("wrong fixture,", "not the code"),
            _ => ("good to go,", "ship it"),
        }
    }

    /// All that happened in the graph until now, the oldest first.
    pub(super) fn log(&self) -> Vec<LogEvent> {
        let event = |step, agent: &Agent, sign, text: String| LogEvent {
            step,
            who: agent.name,
            color: agent.color,
            sign,
            text,
        };
        let say = |step, agent: &Agent, sign, text: &str| event(step, agent, sign, text.to_owned());
        let mut events = vec![say(0, &LEADER, "+", "opened the room fix-login")];
        for (step, agent) in (1..).zip(&TEAM[1..]) {
            let text = format!("joined the room as {} · {}", agent.role.label(), agent.host);
            events.push(event(step, agent, "+", text));
        }
        events.extend([
            say(FIRST_ADVICE, &ADVISOR, "»", "find the cause before the fix"),
            say(QUESTION.0, &KITE, "?", "asks you: keep the old cookie?"),
            LogEvent {
                step: QUESTION.1,
                who: "you",
                color: Color::BrightYellow,
                sign: "!",
                text: "answered <kite>: no, drop it".to_owned(),
            },
            say(
                SECOND_ADVICE - 2,
                &LEADER,
                "?",
                "asks <sage>: <wren> has the same error x2",
            ),
            say(SECOND_ADVICE, &ADVISOR, "»", "wrong fixture, not the code"),
            say(THIRD_ADVICE, &ADVISOR, "»", "good to go, ship it"),
            say(104, &FINCH, "-", "left the room"),
        ]);
        for task in &TASKS {
            let (start, end) = (task.start, task.end);
            events.push(event(
                start,
                &task.owner,
                "▸",
                format!("started: {}", task.label),
            ));
            events.push(event(
                end,
                &task.owner,
                "✓",
                format!("finished: {}", task.label),
            ));
        }
        events.retain(|entry| entry.step <= self.step);
        events.sort_by_key(|entry| entry.step);
        events
    }
}

#[cfg(test)]
mod tests {
    use super::{LENGTH, QUESTION, State, Story, TASKS};

    #[test]
    fn progress_never_goes_back_and_ends_at_100() {
        let percents: Vec<i32> = (0..LENGTH).map(|step| Story::at(step).percent()).collect();
        assert!(percents.is_sorted(), "{percents:?}");
        assert_eq!((percents[0], percents.last()), (0, Some(&100)));
    }

    #[test]
    fn the_short_task_list_has_all_tasks_in_progress() {
        for step in 0..LENGTH {
            let story = Story::at(step);
            let shown = story.shown_tasks(5);
            assert_eq!(shown.len(), 5);
            let working = shown
                .iter()
                .filter(|task| task.state(step) == State::Working);
            assert_eq!(working.count(), story.working(), "step {step}");
        }
    }

    #[test]
    fn a_task_stands_still_while_it_waits_for_the_user() {
        let task = &TASKS[1];
        let before = task.percent(QUESTION.0);
        for step in QUESTION.0..QUESTION.1 {
            assert_eq!(task.state(step), State::NeedsUser);
            assert_eq!(task.percent(step), before);
        }
        assert!(task.percent(QUESTION.1 + 5) > before);
    }
}
