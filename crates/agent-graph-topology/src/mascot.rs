//! A mascot for each role of an agent: the figure of the
//! agent-habilis logo, with a hat, a prop, and a color.

use visage_tui::{Color, Pixels};

/// In pixels: the logo without its margin.
const WIDTH: u16 = 13;
const HEIGHT: u16 = 12;

/// The figure of the logo, pixel for pixel. `o` is the color of the body.
const FIGURE: &[&str] = &[
    "...oo..", "..oooo.", "ooooooo", "...oo.o", "...oo..", "..o..o.", "..o..o.",
];

/// The top-left pixels of the parts. The figure reaches for the prop at its
/// left, with one free column between them, as in the logo.
const FIGURE_AT: (i32, i32) = (6, 5);
const HAT_AT: (i32, i32) = (6, 0);
const PROP_AT: (i32, i32) = (0, 0);

/// The looks to choose from, for each role.
pub const VARIATIONS: usize = 4;

/// What an agent does in its graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Any role that is not one of the others: the logo, with round corners
    /// on its slab.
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

/// Art is rows of letters: see [`Role::color`].
struct Look {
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

    fn body(self) -> Color {
        match self {
            Self::Default => Color::White,
            Self::Leader => Color::Yellow,
            Self::Worker => Color::Blue,
            Self::Advisor => Color::Magenta,
            Self::Researcher => Color::Cyan,
            Self::Architect => Color::BrightMagenta,
            Self::Reviewer => Color::Red,
            Self::Tester => Color::Green,
            Self::Security => Color::BrightBlack,
            Self::Writer => Color::BrightYellow,
            Self::Operator => Color::BrightBlue,
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "it is a table, with one entry for each role"
    )]
    fn looks(self) -> [Look; VARIATIONS] {
        match self {
            Self::Default => [
                Look {
                    hat: &[],
                    prop: &[
                        "..WW.", ".WWWW", ".WWWW", ".WWWW", ".WWWW", ".WWWW", ".WWWW", ".WWWW",
                        ".WWWW", ".WWWW", ".WWWW", "..WW.",
                    ],
                },
                Look {
                    hat: &[],
                    prop: &[
                        ".....", ".....", ".....", ".....", "KKKKK", "KGKKK", "KKGKK", "KKKKK",
                        "..K..", "..K..", ".KKK.",
                    ],
                },
                Look {
                    hat: &[],
                    prop: &[
                        ".....", ".....", ".....", ".bbb.", "bbbbb", "bWbWb", "bbbbb", ".bbbb",
                        ".b...",
                    ],
                },
                Look {
                    hat: &[],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".....", ".....", ".....", "yyyyy",
                        "yYYYy", "yYyYy", "yYYYy", "yyyyy",
                    ],
                },
            ],
            Self::Leader => [
                Look {
                    hat: &[".......", ".......", "..Y..Y.", "..YYYY.", "..YrrY."],
                    prop: &[
                        ".....", "RRRRw", ".RRRw", "RRRRw", "....w", "....w", "....w", "....w",
                        "....w", "....w", "....w", "....w",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "..WWWW.", ".WWYWWW", "..KKKK."],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".....", "w....", "wwr..", "wwwrr",
                        "wwr..", "w....",
                    ],
                },
                Look {
                    hat: &[".......", "..KKKK.", "..KKKK.", "..rrrr.", ".KKKKKK"],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".KKK.", "yWWWy", "yKKWy", "yWWWy",
                        "yKKWy", "yWWWy", "yyyyy",
                    ],
                },
                Look {
                    hat: &[
                        ".......", ".......", ".......", "..G..G.", "..GooG.", "..GooG.",
                    ],
                    prop: &[
                        ".....", ".....", ".....", ".....", "YYWYY", "YYWYY", ".YYY.", "..Y..",
                        "..Y..", "..Y..", ".yyy.", ".yyy.",
                    ],
                },
            ],
            Self::Worker => [
                Look {
                    hat: &[".......", ".......", "...YY..", "..YYYY.", ".yyyyyy"],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".wwww", ".wwww", "..yy.", "..yy.",
                        "..yy.", "..yy.",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "..RRRR.", "RRRRRR."],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".....", ".....", ".www.", ".w.w.",
                        "rrrrr", "rrYrr", "rrrrr", "rrrrr",
                    ],
                },
                Look {
                    hat: &[
                        ".......", ".......", ".......", "..KKKK.", "..KYYK.", "..KKKK.",
                    ],
                    prop: &[
                        ".....", ".....", ".....", ".....", "Y.Y..", ".YY..", "YRY..", ".Kwww",
                        "...w.",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "...oo..", "..rrrrr"],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".....", ".....", ".....", "rrwrr",
                        "wwwww", "rwrrr", "wwwww", "rrwrr",
                    ],
                },
            ],
            Self::Advisor => [
                Look {
                    hat: &["....B..", "...BB..", "...BY..", "..BBBB.", ".bbbbbb"],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".CCC.", "CWCCC", "CCCCC", "CCCCC",
                        ".CCC.", "..y..", "..y..", ".yyy.",
                    ],
                },
                Look {
                    hat: &[
                        ".......", ".......", ".......", "...bb..", "..bbbb.", "..boob.", "..b..b.",
                    ],
                    prop: &[
                        ".....", ".CCC.", ".CWC.", ".CCC.", "..y..", "..y..", "..y..", "..y..",
                        "..y..", "..y..", "..y..", "..y..",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", ".KKKKKK", ".YKKKK."],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".....", ".....", ".....", "rrrrr",
                        "GGGG.", "bbbbb", "YYYY.", "rrrrr",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "...WW..", "..WYYW.", "..WWWW."],
                    prop: &[
                        ".....", ".....", ".....", ".....", "..Y..", "YYYYY", "Y.Y.Y", "w.y.w",
                        "..y..", "..y..", "..y..", ".yyy.",
                    ],
                },
            ],
            Self::Researcher => [
                Look {
                    hat: &[".......", ".......", "...ww..", "..yyyy.", ".wwwwww"],
                    prop: &[
                        ".....", ".....", ".www.", "wBBBw", "wBWBw", "wBBBw", ".www.", "...yy",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "...yy..", "..yyyy.", ".yyKKyy"],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".....", "WWbWW", "WKbKW", "WWbWW",
                        "WKbKW", "bbbbb",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "...oo..", "..YKKK."],
                    prop: &[
                        ".....", ".....", ".....", ".....", "ggGBB", "gGyBB", "gryGB", "gGGyy",
                        "BGGgg",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "..GGGG.", ".GGGGGG"],
                    prop: &[
                        ".....", ".....", ".....", ".....", "CC...", "wwy..", ".wyy.", "..yyy",
                        "..w..", ".w.w.", ".w.w.", "w...w",
                    ],
                },
            ],
            Self::Architect => [
                Look {
                    hat: &[".......", ".......", "....r..", "..rrrrr", "..rrrr."],
                    prop: &[
                        ".....", ".....", ".....", "bbbbb", "bbWbb", "bWWWb", "bWbWb", "bWbWb",
                        "bbbbb", "w...w", "w...w", "w...w",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "...WW..", "..WWWW.", ".WWWWWW"],
                    prop: &[
                        ".....", ".....", ".....", "..y..", ".yyy.", ".w.w.", ".w.w.", ".w.w.",
                        "w...w", "w...w", "w...w",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "...oo..", "..WKKW."],
                    prop: &[
                        ".....", ".....", ".....", "y....", "yy...", "yyy..", "y.yy.", "yyyyy",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "..KKKK.", "..rrrr.", ".KKKKKK"],
                    prop: &[
                        ".....", "..w..", "..w..", ".www.", ".wYw.", ".www.", ".wYw.", "wwwww",
                        "wYwYw", "wwwww", "wYwYw", "wwwww",
                    ],
                },
            ],
            Self::Reviewer => [
                Look {
                    hat: &[
                        ".......", ".......", ".......", "...WW..", "..WWWW.", "..W..W.", "..W..W.",
                    ],
                    prop: &[
                        ".....", ".....", "..KK.", "..rr.", "..rr.", "..rr.", "..rr.", "..rr.",
                        "..rr.", "..ww.", "...w.", "RRRR.",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "...oo..", ".GGGoo."],
                    prop: &[
                        ".....", ".....", ".....", "WWWWW", "WGKKW", "WWWWW", "WRKKW", "WWWWW",
                        "WGKKW", "WWWWW",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "...oo..", "..KooK."],
                    prop: &[
                        ".....", ".....", ".....", "KKKKK", "KGGGK", "KGGKK", "KRRKK", "KRRRK",
                        "KGGKK", "KKKKK",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", ".KKKKKK", "..KKKK."],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".....", "yyy..", "yyy..", "yyyyy",
                        "yyy..", "yyy..", ".....", "KKKK.",
                    ],
                },
            ],
            Self::Tester => [
                Look {
                    hat: &[".......", ".......", ".......", "...oo..", "..CWCC."],
                    prop: &[
                        ".....", ".....", ".....", ".www.", ".w.w.", ".w.w.", "w...w", "wMMMw",
                        "wMWMw", "wMMMw", "wMMMw", ".www.",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "..RRRR.", "..RWWR."],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".....", "r...r", ".KKK.", "rRKRr",
                        ".RKR.", "rRKRr", ".RKR.", "r...r",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "...MM..", "...MM..", "...MM.."],
                    prop: &[
                        ".....", ".....", ".....", ".....", "...Y.", "..w..", ".KKK.", "KKWKK",
                        "KKKKK", "KKKKK", ".KKK.",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "..CCCC.", "..CCCC."],
                    prop: &[
                        ".....", ".....", ".....", ".....", "w.w.w", "r.Y.B", "r.Y.B", "yyyyy",
                        "r.Y.B", "yyyyy",
                    ],
                },
            ],
            Self::Security => [
                Look {
                    hat: &[
                        ".......", "...rr..", "...r...", "...ww..", "..wwww.", "..wKKw.",
                    ],
                    prop: &[
                        ".....", ".....", ".....", ".....", "wwwww", "wBBBw", "wBYBw", "wYYYw",
                        "wBYBw", "wBBBw", ".wBw.", "..w..",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "..BBBB.", ".BBYYBB", "..bbbb."],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".www.", ".w.w.", "YYYYY", "YYkYY",
                        "YYkYY", "YYYYY",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "...oo..", "..rrrrr"],
                    prop: &[
                        "..W..", "..W..", "..W..", "..W..", "..W..", "..W..", ".yyy.", "..r..",
                        "..r..",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "..yyyy.", "..wwww.", ".yyyyyy"],
                    prop: &[
                        ".....", ".....", ".....", ".YYY.", ".Y.Y.", ".YYY.", "..Y..", "..Y..",
                        "..Y..", ".YY..", "..Y..", ".YY..",
                    ],
                },
            ],
            Self::Writer => [
                Look {
                    hat: &[".......", ".......", ".....r.", "..ggrr.", ".GGGGGG"],
                    prop: &[
                        ".....", ".....", ".....", "yyyyy", ".www.", ".KKw.", ".www.", ".KKK.",
                        ".www.", ".Kww.", ".www.", "yyyyy",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "....b..", "..bbbbb", "..bbbb."],
                    prop: &[
                        ".....", ".....", ".....", ".....", ".WWW.", ".WKW.", ".WWW.", "KKKKK",
                        "KwKwK", "KKKKK", "w...w", "w...w",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "...rr..", "..rrrr."],
                    prop: &[
                        ".....", ".....", "..MM.", "..ww.", "..yy.", "..yy.", "..yy.", "..yy.",
                        "..yy.", "..WW.", "..K..",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "..KKKK.", "..KWWK.", ".KKKKKK"],
                    prop: &[
                        ".....", ".....", ".....", ".....", "WWWWW", "WKKKW", "WWWWW", "WKWKW",
                        "WWWKW", "WKWKW", "WWWWW",
                    ],
                },
            ],
            Self::Operator => [
                Look {
                    hat: &[
                        ".......", ".......", ".......", "..wwww.", "..woow.", "..roor.",
                    ],
                    prop: &[
                        ".....", ".....", ".....", ".w.w.", ".w.w.", ".www.", "..w..", "..w..",
                        "..w..", "..w..", ".www.",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "..gggg.", "..ggggg"],
                    prop: &[
                        ".....", ".....", ".....", "KKKKK", "KGKRK", "KKKKK", "KGKGK", "KKKKK",
                        "KYKGK", "KKKKK", "KGKGK", "KKKKK",
                    ],
                },
                Look {
                    hat: &[".......", ".......", ".......", "..WWWW.", "..WCCW."],
                    prop: &[
                        ".....", "..r..", ".rrr.", ".WWW.", ".WCW.", ".WWW.", ".WWW.", "rWWWr",
                        "rWWWr", ".YRY.", "..Y..",
                    ],
                },
                Look {
                    hat: &[".......", ".......", "...R...", "...w...", "..wwww."],
                    prop: &[
                        ".....", ".....", ".....", "w...r", "ww.w.", "wwww.", ".www.", "..w..",
                        "..K..", "..K..", ".KKK.", "KKKKK",
                    ],
                },
            ],
        }
    }

    /// Each variation of the mascot when it stands still.
    #[must_use]
    pub fn portraits(self) -> [Pixels; VARIATIONS] {
        self.looks().map(|look| {
            let mut pixels = Pixels::new(WIDTH, HEIGHT);
            self.stamp(&mut pixels, look.prop, PROP_AT);
            self.stamp(&mut pixels, FIGURE, FIGURE_AT);
            self.stamp(&mut pixels, look.hat, HAT_AT);
            pixels
        })
    }

    /// The color of a letter: small for a normal color, and a capital for its bright
    /// one. A letter that is not here is not drawn.
    fn color(self, letter: char) -> Color {
        match letter {
            'o' => self.body(),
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
    fn stamp(self, pixels: &mut Pixels, art: &[&str], (left, top): (i32, i32)) {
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
            for look in role.looks() {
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
                            assert_ne!(role.color(letter), Color::Inherit, "{letter}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn each_mascot_has_its_own_shape_and_does_not_touch_its_prop() {
        let mut shapes = Vec::new();
        for role in Role::ALL {
            for (index, pixels) in role.portraits().iter().enumerate() {
                let between = FIGURE_AT.0 - 1;
                for y in 0..i32::from(HEIGHT) {
                    assert_eq!(pixels.get(between, y), Color::Inherit, "{role:?} {index}");
                }
                // Without colors: a theme can make two of them look the same.
                let cells =
                    (0..i32::from(HEIGHT)).flat_map(|y| (0..i32::from(WIDTH)).map(move |x| (x, y)));
                let shape: Vec<bool> = cells
                    .map(|(x, y)| pixels.get(x, y) != Color::Inherit)
                    .collect();
                assert!(!shapes.contains(&shape), "{role:?} {index}");
                shapes.push(shape);
            }
        }
    }
}
