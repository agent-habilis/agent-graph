//! What a component yields: what to show, not how. Sizes are cells, with no
//! percentages.

use std::fmt;
use std::rc::Rc;

use crate::component::ComponentBox;
use crate::style::{Attrs, Color};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Column,
    Row,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    Between,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Border {
    #[default]
    None,
    Single,
    Round,
    Double,
    Bold,
    Ascii,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Padding {
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
    pub left: u16,
}

impl Padding {
    #[must_use]
    pub fn all(n: u16) -> Self {
        Self {
            top: n,
            right: n,
            bottom: n,
            left: n,
        }
    }
}

/// A `box` node's props. `width`/`height` of `None` means "auto" (sized
/// from content, per `visage-tui`'s `-1` sentinel); `Some(n)` is an
/// absolute cell count.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoxProps {
    pub direction: Direction,
    pub width: Option<u16>,
    pub height: Option<u16>,
    /// 0 = does not grow/shrink to fill leftover space.
    pub flex: u16,
    pub padding: Padding,
    pub gap: u16,
    pub justify: Justify,
    pub align: Align,
    pub border: Border,
    /// The color of the border. [`Color::Inherit`] takes `fg`.
    pub border_fg: Color,
    /// The color of the content: text, lines, and the boxes in it.
    pub fg: Color,
    /// Fills the box, with its border.
    pub bg: Color,
    /// Takes the box out of the flow, and puts it at this `(x, y)` from the
    /// top-left cell of its parent's content.
    pub at: Option<(i32, i32)>,
    /// Moves the children by `(-x, -y)` cells. The box clips them, so this is
    /// all that scrolling is.
    pub scroll: (i32, i32),
}

/// How a text looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextProps {
    pub fg: Color,
    pub bg: Color,
    /// Added to the attributes of the parents.
    pub attrs: Attrs,
}

/// A nested component: its own independent component, mounted (or
/// reused) as a first-class part of the tree — this is what makes
/// children components too, matching `visage-dom`'s `comp` fiber, rather
/// than plain declarative data the parent alone re-renders wholesale.
///
/// `type_key` is how the reconciler decides "the same component slot as
/// last render" (reuse the already-running instance, preserving its own
/// signal state) from "a different one" (tear down, mount fresh) — see
/// [`View::component`] for where it comes from and why a bare closure
/// can't serve this role in Rust the way a component's function
/// reference does in JS.
pub struct ComponentView {
    pub(crate) type_key: usize,
    pub(crate) build: Box<dyn FnOnce() -> ComponentBox>,
}

/// A line from its first point to its last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wire {
    /// `(x, y)` from the top-left cell of the parent's content. Two points next to
    /// each other share their x or their y.
    pub points: Vec<(i32, i32)>,
    pub color: Color,
    /// Shown at the first point in place of the line, such as `○`. It has the color
    /// of the wire, and an animation does not change it. A character that is not one
    /// cell wide is not shown.
    pub start: Option<char>,
    /// As `start`, at the last point, such as `▼`.
    pub end: Option<char>,
    /// Shows a flow from the first point to the last. The rest of the line is dim.
    pub animation: Option<Animation>,
    /// The color of the part that moves. [`Color::Inherit`] takes `color`.
    pub animation_color: Color,
}

/// How a [`Wire`] shows its flow. Wires that start at the same point move
/// together, so they also look right where they share cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Animation {
    /// Small dots, far from each other, go along the line.
    Dots,
    /// Short parts of the line light up, one after the other.
    Dashes,
    /// One long part of the line lights up, with a pause after it.
    Pulse,
}

/// A declarative view tree, as produced by a component. Not `Clone` as a
/// whole (`Component` owns a one-shot builder closure, consumed exactly
/// once when it's actually mounted) — nothing in this crate needs to
/// clone a whole `View`; `patch()` takes one by reference and clones only
/// `Text`/`Box`'s own inner fields (`Rc<str>`, `BoxProps`) where needed.
#[derive(Debug)]
pub enum View {
    Text(TextProps, Rc<str>),
    Box(BoxProps, Vec<View>),
    /// Lines between points, under the siblings that come after it. Takes no
    /// room in the flow. Where lines meet they join: `┴`, `┬`, `┼`.
    Wires(Rc<[Wire]>),
    /// A `null`/`false` child — occupies nothing, matches `#hole`.
    Hole,
    Component(ComponentView),
}

impl fmt::Debug for ComponentView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComponentView")
            .field("type_key", &self.type_key)
            .finish_non_exhaustive()
    }
}

impl View {
    #[must_use]
    pub fn text(value: &str) -> Self {
        Self::styled_text(TextProps::default(), value)
    }

    #[must_use]
    pub fn styled_text(props: TextProps, value: &str) -> Self {
        View::Text(props, Rc::from(value))
    }

    #[must_use]
    pub fn wires(wires: Vec<Wire>) -> Self {
        View::Wires(Rc::from(wires))
    }

    #[must_use]
    pub fn boxed(props: BoxProps, children: Vec<View>) -> Self {
        View::Box(props, children)
    }

    /// Produces a nested component: `component_fn` is a plain function
    /// (never a closure) so its pointer is stable across every render —
    /// the same identity JS gets for free by comparing a component's
    /// function reference. `props` is captured once, at the moment this
    /// component is first mounted; a parent re-rendering with the *same*
    /// `component_fn` reuses the already-running child instance as-is
    /// and does not feed it new props. Ongoing data
    /// into an already-mounted child flows through a shared [`Signal`]
    /// captured by both sides, the same as any other reactive read.
    ///
    /// [`Signal`]: crate::signal::Signal
    pub fn component<Props: 'static>(
        component_fn: fn(Props) -> ComponentBox,
        props: Props,
    ) -> Self {
        View::Component(ComponentView {
            type_key: component_fn as usize,
            build: Box::new(move || component_fn(props)),
        })
    }
}
