//! A mascot for each role of an agent: the figure of the
//! agent-habilis logo, with a hat, a prop, and a color.

use visage_tui::{Color, Pixels};

/// In pixels: the logo without its margin.
const WIDTH: u16 = 12;
const HEIGHT: u16 = 12;

/// The figure of the logo, pixel for pixel. `o` is the color of the body.
const FIGURE: &[&str] = &[
    "...oo..", "..oooo.", "ooooooo", "...oo.o", "...oo..", "..o..o.", "..o..o.",
];

/// The top-left pixels of the parts. The figure reaches for the prop at its left.
const FIGURE_AT: (i32, i32) = (5, 5);
const HAT_AT: (i32, i32) = (5, 0);
const PROP_AT: (i32, i32) = (0, 0);

/// What an agent does in its graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Any role that is not one of the others: the logo itself, with its slab.
    Default,
    Leader,
    Worker,
    Advisor,
    Researcher,
    Architect,
    Reviewer,
    Tester,
    Security,
    Writer,
    Operator,
}

/// Art is rows of letters: see [`Look::color`].
struct Look {
    body: Color,
    hat: &'static [&'static str],
    prop: &'static [&'static str],
}

impl Role {
    pub const ALL: [Self; 11] = [
        Self::Default,
        Self::Leader,
        Self::Worker,
        Self::Advisor,
        Self::Researcher,
        Self::Architect,
        Self::Reviewer,
        Self::Tester,
        Self::Security,
        Self::Writer,
        Self::Operator,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Leader => "leader",
            Self::Worker => "worker",
            Self::Advisor => "advisor",
            Self::Researcher => "researcher",
            Self::Architect => "architect",
            Self::Reviewer => "reviewer",
            Self::Tester => "tester",
            Self::Security => "security",
            Self::Writer => "writer",
            Self::Operator => "operator",
        }
    }

    fn look(self) -> Look {
        match self {
            Self::Default => Look {
                body: Color::White,
                hat: &[],
                prop: &[
                    "WWWW.", "WWWW.", "WWWW.", "WWWW.", "WWWW.", "WWWW.", "WWWW.", "WWWW.",
                    "WWWW.", "WWWW.", "WWWW.", "WWWW.",
                ],
            },
            Self::Leader => Look {
                body: Color::Yellow,
                hat: &[".......", ".......", "..Y..Y.", "..YYYY.", "..YrrY."],
                prop: &[
                    ".....", "RRRRw", ".RRRw", "RRRRw", "....w", "....w", "....w", "....w",
                    "....w", "....w", "....w", "....w",
                ],
            },
            Self::Worker => Look {
                body: Color::Blue,
                hat: &[".......", ".......", "...YY..", "..YYYY.", ".yyyyyy"],
                prop: &[
                    ".....", ".....", ".....", ".....", ".wwww", ".wwww", "..yy.", "..yyy",
                    "..yy.", "..yy.",
                ],
            },
            Self::Advisor => Look {
                body: Color::Magenta,
                hat: &["....B..", "...BB..", "...BY..", "..BBBB.", ".bbbbbb"],
                prop: &[
                    ".....", ".....", ".....", ".....", ".CCC.", "CWCCC", "CCCCC", "CCCCC",
                    ".CCC.", "..y..", "..y..", ".yyy.",
                ],
            },
            Self::Researcher => Look {
                body: Color::Cyan,
                hat: &[".......", ".......", "...ww..", "..yyyy.", ".wwwwww"],
                prop: &[
                    ".....", ".....", ".www.", "wBBBw", "wBWBw", "wBBBw", ".www.", "...yy",
                ],
            },
            Self::Architect => Look {
                body: Color::BrightMagenta,
                hat: &[".......", ".......", "....r..", "..rrrrr", "..rrrr."],
                prop: &[
                    ".....", ".....", ".....", "bbbbb", "bbWbb", "bWWWb", "bWbWb", "bWbWb",
                    "bbbbb", "w...w", "w...w", "w...w",
                ],
            },
            Self::Reviewer => Look {
                body: Color::Red,
                hat: &[
                    ".......", ".......", ".......", "...WW..", "..WWWW.", "..W..W.", "..W..W.",
                ],
                prop: &[
                    ".....", ".....", "..KK.", "..rr.", "..rr.", "..rr.", "..rr.", "..rrr",
                    "..rr.", "..ww.", "...w.", "RRRR.",
                ],
            },
            Self::Tester => Look {
                body: Color::Green,
                hat: &[".......", ".......", ".......", "...oo..", "..CWCC."],
                prop: &[
                    ".....", ".....", ".....", ".www.", ".w.w.", ".w.w.", "w...w", "wMMMw",
                    "wMWMw", "wMMMw", "wMMMw", ".www.",
                ],
            },
            Self::Security => Look {
                body: Color::BrightBlack,
                hat: &[
                    ".......", "...rr..", "...r...", "...ww..", "..wwww.", "..wKKw.",
                ],
                prop: &[
                    ".....", ".....", ".....", ".....", "wwwww", "wBBBw", "wBYBw", "wYYYw",
                    "wBYBw", "wBBBw", ".wBw.", "..w..",
                ],
            },
            Self::Writer => Look {
                body: Color::BrightYellow,
                hat: &[".......", ".......", ".....r.", "..ggrr.", ".GGGGGG"],
                prop: &[
                    ".....", ".....", ".....", "yyyyy", ".www.", ".KKw.", ".www.", ".KKK.",
                    ".www.", ".Kww.", ".www.", "yyyyy",
                ],
            },
            Self::Operator => Look {
                body: Color::BrightBlue,
                hat: &[
                    ".......", ".......", ".......", "..wwww.", "..woow.", "..roor.",
                ],
                prop: &[
                    ".....", ".....", ".....", ".w.w.", ".w.w.", ".www.", "..w..", "..www",
                    "..w..", "..w..", ".www.",
                ],
            },
        }
    }

    /// The mascot when it stands still.
    #[must_use]
    pub fn portrait(self) -> Pixels {
        let look = self.look();
        let mut pixels = Pixels::new(WIDTH, HEIGHT);
        look.stamp(&mut pixels, look.prop, PROP_AT);
        look.stamp(&mut pixels, FIGURE, FIGURE_AT);
        look.stamp(&mut pixels, look.hat, HAT_AT);
        pixels
    }
}

impl Look {
    /// The color of a letter: small for a normal color, and a capital for its bright
    /// one. A letter that is not here is not drawn.
    fn color(&self, letter: char) -> Color {
        match letter {
            'o' => self.body,
            'k' => Color::Black,
            'r' => Color::Red,
            'g' => Color::Green,
            'y' => Color::Yellow,
            'b' => Color::Blue,
            'w' => Color::White,
            'c' => Color::Cyan,
            'K' => Color::BrightBlack,
            'R' => Color::BrightRed,
            'G' => Color::BrightGreen,
            'Y' => Color::BrightYellow,
            'B' => Color::BrightBlue,
            'M' => Color::BrightMagenta,
            'C' => Color::BrightCyan,
            'W' => Color::BrightWhite,
            _ => Color::Inherit,
        }
    }

    /// Draws the art over the picture, with its top-left pixel at `(left, top)`.
    fn stamp(&self, pixels: &mut Pixels, art: &[&str], (left, top): (i32, i32)) {
        for (y, row) in (top..).zip(art) {
            for (x, letter) in (left..).zip(row.chars()) {
                let color = self.color(letter);
                if color != Color::Inherit {
                    pixels.set(x, y, color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use visage_tui::Color;

    use super::{FIGURE, FIGURE_AT, HAT_AT, HEIGHT, PROP_AT, Role, WIDTH};

    #[test]
    fn all_art_fits_in_the_picture_and_has_only_known_letters() {
        for role in Role::ALL {
            let look = role.look();
            let parts = [
                (look.hat, HAT_AT),
                (look.prop, PROP_AT),
                (FIGURE, FIGURE_AT),
            ];
            for (art, (left, top)) in parts {
                let bottom = top + i32::try_from(art.len()).unwrap();
                assert!(bottom <= i32::from(HEIGHT), "{role:?}");
                for row in art {
                    let right = left + i32::try_from(row.len()).unwrap();
                    assert!(right <= i32::from(WIDTH), "{role:?}: {row}");
                    for letter in row.chars().filter(|letter| *letter != '.') {
                        assert_ne!(look.color(letter), Color::Inherit, "{letter}");
                    }
                }
            }
        }
    }

    #[test]
    fn each_mascot_has_its_own_shape_and_a_hand_that_nothing_covers() {
        let drawn = Role::ALL.map(|role| {
            let pixels = role.portrait();
            let hand = (FIGURE_AT.0, FIGURE_AT.1 + 2);
            assert_eq!(pixels.get(hand.0, hand.1), role.look().body, "{role:?}");
            // Without colors: a theme can make two of them look the same.
            let cells =
                (0..i32::from(HEIGHT)).flat_map(|y| (0..i32::from(WIDTH)).map(move |x| (x, y)));
            cells
                .map(|(x, y)| pixels.get(x, y) != Color::Inherit)
                .collect::<Vec<_>>()
        });
        for (index, shape) in drawn.iter().enumerate() {
            assert!(
                !drawn[index + 1..].contains(shape),
                "{:?}",
                Role::ALL[index]
            );
        }
    }
}
