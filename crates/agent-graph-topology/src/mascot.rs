//! A mascot for each role of an agent: the speech bubble of
//! agent-gossip, with a hat, a prop, and a color.

use visage_tui::{Color, Pixels};

/// In pixels.
const WIDTH: u16 = 14;
const HEIGHT: u16 = 10;

/// The rows of the picture above the bubble, for the hat.
const BUBBLE_TOP: i32 = 4;

/// `o` is the color of the body, and `d` of the dots.
const BUBBLE: &[&str] = &[
    ".ooooooo.",
    "ooooooooo",
    "oodododoo",
    "ooooooooo",
    ".ooooooo.",
    "..oo.....",
];

/// The place of the prop: at the right of the bubble.
const PROP: (i32, i32) = (10, 4);

/// What an agent does in its graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Any role that is not one of the others.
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

/// Art is rows of letters: see [`Look::color`]. The hat starts at the top left.
struct Look {
    body: Color,
    dots: Color,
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

    #[expect(
        clippy::too_many_lines,
        reason = "it is a table, with one entry for each role"
    )]
    fn look(self) -> Look {
        match self {
            Self::Default => Look {
                body: Color::Blue,
                dots: Color::BrightWhite,
                hat: &[],
                prop: &["....", "....", "KKKK", "KCCK", "KKKK", "wwww"],
            },
            Self::Leader => Look {
                body: Color::Yellow,
                dots: Color::Black,
                hat: &[
                    ".........",
                    ".Y..Y..Y.",
                    ".YY.Y.YY.",
                    ".YYYYYYY.",
                    ".rYrCrYr.",
                ],
                prop: &["wRRR", "wRRR", "wRR.", "w...", "w...", "w..."],
            },
            Self::Worker => Look {
                body: Color::Cyan,
                dots: Color::Black,
                hat: &[
                    ".........",
                    "...YYY...",
                    "..YYyYY..",
                    ".YYYyYYY.",
                    "yyyyyyyyy",
                ],
                prop: &["wwww", "wwww", ".yy.", ".yy.", ".yy.", "...."],
            },
            Self::Advisor => Look {
                body: Color::Magenta,
                dots: Color::BrightWhite,
                hat: &[
                    ".....B...",
                    "....BB...",
                    "...BYB...",
                    "..BBBBB..",
                    "bbbbbbbbb",
                ],
                prop: &[".CC.", "CWCC", "CCCC", ".CC.", "yyyy", "...."],
            },
            Self::Researcher => Look {
                body: Color::Green,
                dots: Color::Black,
                hat: &[
                    ".........",
                    "....w....",
                    "..wwwww..",
                    "..yyyyy..",
                    "wwwwwwwww",
                ],
                prop: &["www.", "wBw.", "www.", "..y.", "...y", "...."],
            },
            Self::Architect => Look {
                body: Color::White,
                dots: Color::Black,
                hat: &[
                    ".........",
                    ".....r...",
                    "..rrrrrr.",
                    ".rrrrrrrr",
                    "..rrrrr..",
                ],
                prop: &["bbbb", "bWWb", "bWbb", "bWWb", "bbbb", "...."],
            },
            Self::Reviewer => Look {
                body: Color::Red,
                dots: Color::BrightWhite,
                hat: &[
                    ".........",
                    "..WWWWW..",
                    ".WwWwWwW.",
                    "WWWWWWWWW",
                    "Ww.....wW",
                    "wW.....Ww",
                    "Ww.....wW",
                    "WW.....WW",
                ],
                prop: &["...r", "..rr", ".rr.", ".r..", "w...", "...."],
            },
            Self::Tester => Look {
                body: Color::BrightGreen,
                dots: Color::Black,
                hat: &[
                    ".........",
                    ".........",
                    "....G....",
                    "..KKKKK..",
                    "KKCCKCCKK",
                    "..KKKKK..",
                ],
                prop: &[".ww.", ".ww.", ".ww.", "wMMw", "wMMw", "wwww"],
            },
            Self::Security => Look {
                body: Color::BrightBlack,
                dots: Color::BrightWhite,
                hat: &[
                    "...rr....",
                    "..rrrr...",
                    "...www...",
                    ".wwwwwww.",
                    "wwwwwwwww",
                    "w.......w",
                    "w.......w",
                    "w.......w",
                ],
                prop: &["wwww", "wBBw", "wYYw", "wBBw", ".ww.", "...."],
            },
            Self::Writer => Look {
                body: Color::BrightMagenta,
                dots: Color::Black,
                hat: &[
                    ".......r.",
                    "......rr.",
                    "..ggggr..",
                    ".ggggggg.",
                    "GGGGGGGGG",
                ],
                prop: &["yyyy", "wKKw", "wwww", "wKww", "yyyy", "...."],
            },
            Self::Operator => Look {
                body: Color::BrightBlue,
                dots: Color::BrightWhite,
                hat: &[
                    ".........",
                    ".........",
                    "..wwwww..",
                    ".w.....w.",
                    "w.......w",
                    "rr.....rr",
                    "rr.....rr",
                    "w........",
                    "ww.......",
                ],
                prop: &["w..w", "w..w", ".ww.", ".ww.", ".ww.", "...."],
            },
        }
    }

    /// The mascot when it stands still.
    #[must_use]
    pub fn portrait(self) -> Pixels {
        let look = self.look();
        let mut pixels = Pixels::new(WIDTH, HEIGHT);
        look.stamp(&mut pixels, BUBBLE, (0, BUBBLE_TOP));
        look.stamp(&mut pixels, look.hat, (0, 0));
        look.stamp(&mut pixels, look.prop, PROP);
        pixels
    }
}

impl Look {
    /// The color of a letter: small for a normal color, and a capital for its bright
    /// one. A letter that is not here is not drawn.
    fn color(&self, letter: char) -> Color {
        match letter {
            'o' => self.body,
            'd' => self.dots,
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

    use super::{BUBBLE, BUBBLE_TOP, HEIGHT, PROP, Role, WIDTH};

    #[test]
    fn all_art_fits_in_the_picture_and_has_only_known_letters() {
        for role in Role::ALL {
            let look = role.look();
            let parts = [
                (look.hat, (0, 0)),
                (look.prop, PROP),
                (BUBBLE, (0, BUBBLE_TOP)),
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
    fn each_mascot_has_its_own_shape_and_dots_that_nothing_covers() {
        let drawn = Role::ALL.map(|role| {
            let pixels = role.portrait();
            let dots = [2, 4, 6].map(|x| pixels.get(x, BUBBLE_TOP + 2));
            assert_eq!(dots, [role.look().dots; 3], "{role:?}");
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
