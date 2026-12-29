//! The nine palettes: the table of each with where it is from, which colour an ink stands for in it, and by which name
//! the operator reads a palette or a colour.

use crate::shape::OneOf;
use crate::theme::{Colour, Ink, Palette};

/// One palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table {
    /// The colour of the letters. In `draken` the settings name it, and this one stands where they name none.
    pub letters: Colour,
    /// The colour of the background, by the same rule.
    pub background: Colour,
    /// The 16 basic colours that programs ask for by number.
    pub basic: [Colour; 16],
    /// Where the colours are from.
    pub source: &'static str,
}

/// Its neutral ones are those for green letters; in a terminal they follow the colour of its letters.
const DRAKEN: Table = Table {
    letters: Colour::hex(0x4f_d8_ff),
    background: Colour::BLACK,
    basic: [
        Colour::hex(0x0a_14_0c),
        Colour::hex(0xff_4a_3d),
        Colour::hex(0x00_ff_41),
        Colour::hex(0xe8_e3_37),
        Colour::hex(0x3f_a9_ff),
        Colour::hex(0x8a_ff_c1),
        Colour::hex(0x35_e0_a1),
        Colour::hex(0xb8_ff_c9),
        Colour::hex(0x4c_80_5a),
        Colour::hex(0xff_7a_6e),
        Colour::hex(0x7d_ff_9c),
        Colour::hex(0xff_f2_7a),
        Colour::hex(0x7c_c7_ff),
        Colour::hex(0xb8_ff_d9),
        Colour::hex(0x7d_ff_d4),
        Colour::hex(0xe9_ff_ee),
    ],
    source: "Draken's own: the palette matrix of its first design",
};

/// The 16 of Solarized, the same in the dark and in the light one.
const SOLARIZED: [Colour; 16] = [
    Colour::hex(0x07_36_42),
    Colour::hex(0xdc_32_2f),
    Colour::hex(0x85_99_00),
    Colour::hex(0xb5_89_00),
    Colour::hex(0x26_8b_d2),
    Colour::hex(0xd3_36_82),
    Colour::hex(0x2a_a1_98),
    Colour::hex(0xee_e8_d5),
    Colour::hex(0x00_2b_36),
    Colour::hex(0x00cb_4b16),
    Colour::hex(0x58_6e_75),
    Colour::hex(0x65_7b_83),
    Colour::hex(0x83_94_96),
    Colour::hex(0x6c_71_c4),
    Colour::hex(0x93_a1_a1),
    Colour::hex(0xfd_f6_e3),
];

const SOLARIZED_DARK: Table = Table {
    letters: Colour::hex(0x83_94_96),
    background: Colour::hex(0x00_2b_36),
    basic: SOLARIZED,
    source: "Ethan Schoonover, Solarized: the table of values for terminals, base0 on base03",
};

const SOLARIZED_LIGHT: Table = Table {
    letters: Colour::hex(0x65_7b_83),
    background: Colour::hex(0xfd_f6_e3),
    basic: SOLARIZED,
    source: "Ethan Schoonover, Solarized: the table of values for terminals, base00 on base3",
};

const DRACULA: Table = Table {
    letters: Colour::hex(0xf8_f8_f2),
    background: Colour::hex(0x28_2a_36),
    basic: [
        Colour::hex(0x21_22_2c),
        Colour::hex(0xff_55_55),
        Colour::hex(0x50_fa_7b),
        Colour::hex(0xf1_fa_8c),
        Colour::hex(0xbd_93_f9),
        Colour::hex(0xff_79_c6),
        Colour::hex(0x8b_e9_fd),
        Colour::hex(0xf8_f8_f2),
        Colour::hex(0x62_72_a4),
        Colour::hex(0xff_6e_6e),
        Colour::hex(0x69_ff_94),
        Colour::hex(0xff_ff_a5),
        Colour::hex(0xd6_ac_ff),
        Colour::hex(0xff_92_df),
        Colour::hex(0xa4_ff_ff),
        Colour::hex(0xff_ff_ff),
    ],
    source: "The Dracula specification: the ANSI colours",
};

const NORD: Table = Table {
    letters: Colour::hex(0xd8_de_e9),
    background: Colour::hex(0x2e_34_40),
    basic: [
        Colour::hex(0x3b_42_52),
        Colour::hex(0xbf_61_6a),
        Colour::hex(0xa3_be_8c),
        Colour::hex(0xeb_cb_8b),
        Colour::hex(0x81_a1_c1),
        Colour::hex(0xb4_8e_ad),
        Colour::hex(0x88_c0_d0),
        Colour::hex(0xe5_e9_f0),
        Colour::hex(0x4c_56_6a),
        Colour::hex(0xbf_61_6a),
        Colour::hex(0xa3_be_8c),
        Colour::hex(0xeb_cb_8b),
        Colour::hex(0x81_a1_c1),
        Colour::hex(0xb4_8e_ad),
        Colour::hex(0x8f_bc_bb),
        Colour::hex(0xec_ef_f4),
    ],
    source: "The Nord documentation: nord0 to nord15 as it maps them to a terminal",
};

const GRUVBOX_DARK: Table = Table {
    letters: Colour::hex(0xeb_db_b2),
    background: Colour::hex(0x28_28_28),
    basic: [
        Colour::hex(0x28_28_28),
        Colour::hex(0xcc_24_1d),
        Colour::hex(0x98_97_1a),
        Colour::hex(0xd7_99_21),
        Colour::hex(0x45_85_88),
        Colour::hex(0xb1_62_86),
        Colour::hex(0x68_9d_6a),
        Colour::hex(0xa8_99_84),
        Colour::hex(0x92_83_74),
        Colour::hex(0xfb_49_34),
        Colour::hex(0xb8_bb_26),
        Colour::hex(0xfa_bd_2f),
        Colour::hex(0x83_a5_98),
        Colour::hex(0xd3_86_9b),
        Colour::hex(0x8e_c0_7c),
        Colour::hex(0xeb_db_b2),
    ],
    source: "Pavel Pertsev, gruvbox: the dark table, medium contrast",
};

const ONE_DARK: Table = Table {
    letters: Colour::hex(0xab_b2_bf),
    background: Colour::hex(0x28_2c_34),
    basic: [
        Colour::hex(0x28_2c_34),
        Colour::hex(0xe0_6c_75),
        Colour::hex(0x98_c3_79),
        Colour::hex(0xe5_c0_7b),
        Colour::hex(0x61_af_ef),
        Colour::hex(0xc6_78_dd),
        Colour::hex(0x56_b6_c2),
        Colour::hex(0xab_b2_bf),
        Colour::hex(0x5c_63_70),
        Colour::hex(0xe0_6c_75),
        Colour::hex(0x98_c3_79),
        Colour::hex(0xe5_c0_7b),
        Colour::hex(0x61_af_ef),
        Colour::hex(0xc6_78_dd),
        Colour::hex(0x56_b6_c2),
        Colour::hex(0xff_ff_ff),
    ],
    source: "Atom, One Dark: its colours as terminals map them",
};

const TOKYO_NIGHT: Table = Table {
    letters: Colour::hex(0xc0_ca_f5),
    background: Colour::hex(0x1a_1b_26),
    basic: [
        Colour::hex(0x15_16_1e),
        Colour::hex(0xf7_76_8e),
        Colour::hex(0x9e_ce_6a),
        Colour::hex(0xe0_af_68),
        Colour::hex(0x7a_a2_f7),
        Colour::hex(0xbb_9a_f7),
        Colour::hex(0x7d_cf_ff),
        Colour::hex(0xa9_b1_d6),
        Colour::hex(0x41_48_68),
        Colour::hex(0xf7_76_8e),
        Colour::hex(0x9e_ce_6a),
        Colour::hex(0xe0_af_68),
        Colour::hex(0x7a_a2_f7),
        Colour::hex(0xbb_9a_f7),
        Colour::hex(0x7d_cf_ff),
        Colour::hex(0xc0_ca_f5),
    ],
    source: "Tokyo Night, the variant Night: its terminal colours",
};

const MONOKAI: Table = Table {
    letters: Colour::hex(0xf8_f8_f2),
    background: Colour::hex(0x27_28_22),
    basic: [
        Colour::hex(0x27_28_22),
        Colour::hex(0xf9_26_72),
        Colour::hex(0xa6_e2_2e),
        Colour::hex(0xf4_bf_75),
        Colour::hex(0x66_d9_ef),
        Colour::hex(0xae_81_ff),
        Colour::hex(0xa1_ef_e4),
        Colour::hex(0xf8_f8_f2),
        Colour::hex(0x75_71_5e),
        Colour::hex(0xf9_26_72),
        Colour::hex(0xa6_e2_2e),
        Colour::hex(0xf4_bf_75),
        Colour::hex(0x66_d9_ef),
        Colour::hex(0xae_81_ff),
        Colour::hex(0xa1_ef_e4),
        Colour::hex(0xf9_f8_f5),
    ],
    source: "Wimer Hazenberg, Monokai: the classic one as terminals map it",
};

/// The table of a palette.
#[must_use]
pub const fn table(palette: Palette) -> &'static Table {
    match palette {
        Palette::Draken => &DRAKEN,
        Palette::SolarizedDark => &SOLARIZED_DARK,
        Palette::SolarizedLight => &SOLARIZED_LIGHT,
        Palette::Dracula => &DRACULA,
        Palette::Nord => &NORD,
        Palette::GruvboxDark => &GRUVBOX_DARK,
        Palette::OneDark => &ONE_DARK,
        Palette::TokyoNight => &TOKYO_NIGHT,
        Palette::Monokai => &MONOKAI,
    }
}

/// Whether the black, the grey and the whites of a palette follow the colour of the letters. Only Draken's own do:
/// every other palette has its published colours, and nothing in it follows anything.
#[must_use]
pub const fn follows_letters(palette: Palette) -> bool {
    matches!(palette, Palette::Draken)
}

/// How far the black, the white, the grey and the bright white of the palette `draken` are from the letters: first a
/// share of the way to white, then one to black. constant: with green letters they are the ones of the first design.
const NEUTRAL: [(u8, f32, f32); 4] = [
    (0, 0.5, 0.9216),
    (7, 0.7216, 0.0),
    (8, 0.594, 0.498),
    (15, 0.9137, 0.0),
];

/// How much of a colour is left when a program asks for it dimmed.
const DIM_SHARE: f32 = 0.38;

impl Palette {
    /// One of the 256 colours: the 16 basic ones, the 6 x 6 x 6 cube, then 24 greys.
    #[must_use]
    pub fn listed(self, number: u8) -> Colour {
        if let Some(colour) = table(self).basic.get(usize::from(number)) {
            return *colour;
        }
        if number >= 232 {
            let grey = 8 + 10 * (number - 232);
            return Colour {
                red: grey,
                green: grey,
                blue: grey,
            };
        }
        let step = |digit: u8| if digit == 0 { 0 } else { 55 + 40 * digit };
        let cube = number - 16;
        Colour {
            red: step(cube / 36),
            green: step(cube / 6 % 6),
            blue: step(cube % 6),
        }
    }

    /// The colour of an ink; `letters` and `paper` are the terminal's own.
    #[must_use]
    pub fn colour(self, ink: Ink, letters: Colour, paper: Colour) -> Colour {
        match ink {
            Ink::Letters => letters,
            Ink::Paper => paper,
            Ink::Listed(number) => self.tinted(number, letters),
            Ink::Dimmed(number) => self
                .tinted(number, letters)
                .toward(Colour::BLACK, DIM_SHARE),
            Ink::Exact(colour) => colour,
        }
    }

    /// One of the 256 colours in a terminal whose letters have this colour. Black, grey and white mean nothing to a
    /// program, so in the palette `draken` they are of the colour of the letters; the others stay what they are, and
    /// in every other palette all do.
    fn tinted(self, number: u8, letters: Colour) -> Colour {
        let neutral = NEUTRAL.iter().find(|(index, _, _)| *index == number);
        match neutral.filter(|_| follows_letters(self)) {
            Some((_, white, black)) => letters
                .toward(Colour::WHITE, *white)
                .toward(Colour::BLACK, *black),
            None => self.listed(number),
        }
    }
}

/// The colours of the fallback by their names. constant: the names of the clickable sample 5.
const NAMED: [(u32, &str); 6] = [
    (0x4f_d8_ff, "Cyan"),
    (0x00_ff_41, "Green"),
    (0xff_b0_00, "Amber"),
    (0xff_4f_a3, "Pink"),
    (0xb9_ff_00, "Lime"),
    (0xff_ff_ff, "White"),
];

/// The name of a colour: one of the six of the fallback by its word, another one by its code.
#[must_use]
pub fn colour_name(colour: Colour) -> String {
    let named = NAMED.iter().find(|(rgb, _)| Colour::hex(*rgb) == colour);
    named.map_or_else(|| colour.code(), |(_, name)| (*name).to_owned())
}

/// The name of a palette as the menu shows it: that of the settings with a capital for each word.
#[must_use]
pub fn palette_name(palette: Palette) -> String {
    for_the_eye(palette.name())
}

/// A name of the settings file as the operator reads it: with a capital for each word, and no line between them.
#[must_use]
pub fn for_the_eye(name: &str) -> String {
    let words = name.split('_').map(|word| {
        let mut letters = word.chars();
        let first = letters.next().map(|first| first.to_ascii_uppercase());
        first.into_iter().chain(letters).collect::<String>()
    });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::OneOf;

    /// The letters, the background and four of the 16 colours of each palette: black, red, bright black and bright
    /// white.
    const PUBLISHED: [(Palette, [&str; 6]); 9] = [
        (
            Palette::Draken,
            [
                "#4fd8ff", "#000000", "#0a140c", "#ff4a3d", "#4c805a", "#e9ffee",
            ],
        ),
        (
            Palette::SolarizedDark,
            [
                "#839496", "#002b36", "#073642", "#dc322f", "#002b36", "#fdf6e3",
            ],
        ),
        (
            Palette::SolarizedLight,
            [
                "#657b83", "#fdf6e3", "#073642", "#dc322f", "#002b36", "#fdf6e3",
            ],
        ),
        (
            Palette::Dracula,
            [
                "#f8f8f2", "#282a36", "#21222c", "#ff5555", "#6272a4", "#ffffff",
            ],
        ),
        (
            Palette::Nord,
            [
                "#d8dee9", "#2e3440", "#3b4252", "#bf616a", "#4c566a", "#eceff4",
            ],
        ),
        (
            Palette::GruvboxDark,
            [
                "#ebdbb2", "#282828", "#282828", "#cc241d", "#928374", "#ebdbb2",
            ],
        ),
        (
            Palette::OneDark,
            [
                "#abb2bf", "#282c34", "#282c34", "#e06c75", "#5c6370", "#ffffff",
            ],
        ),
        (
            Palette::TokyoNight,
            [
                "#c0caf5", "#1a1b26", "#15161e", "#f7768e", "#414868", "#c0caf5",
            ],
        ),
        (
            Palette::Monokai,
            [
                "#f8f8f2", "#272822", "#272822", "#f92672", "#75715e", "#f9f8f5",
            ],
        ),
    ];

    #[test]
    fn each_palette_has_its_published_letters_background_and_basic_colours() {
        for (palette, wanted) in PUBLISHED {
            let table = table(palette);
            let has = [
                table.letters,
                table.background,
                table.basic[0],
                table.basic[1],
                table.basic[8],
                table.basic[15],
            ];
            assert_eq!(has.map(Colour::code), wanted, "{}", palette.name());
            assert!(!table.source.is_empty(), "{}", palette.name());
        }
    }

    #[test]
    fn there_are_nine_palettes_and_only_draken_follows_the_letters() {
        // `matrix` is a second name of one of them.
        let mut all: Vec<Palette> = Vec::new();
        for (_, one) in Palette::ALL {
            if !all.contains(one) {
                all.push(*one);
            }
        }
        assert_eq!(all.len(), 9);
        let follow: Vec<Palette> = all
            .into_iter()
            .filter(|one| follows_letters(*one))
            .collect();
        assert_eq!(follow, [Palette::Draken]);
    }

    #[test]
    fn the_256_colours_are_the_usual_ones_past_the_first_16() {
        let of = |number| Palette::Draken.listed(number).code();
        assert_eq!(of(16), "#000000");
        assert_eq!(of(21), "#0000ff");
        assert_eq!(of(196), "#ff0000");
        assert_eq!(of(231), "#ffffff");
        assert_eq!(of(232), "#080808");
        assert_eq!(of(255), "#eeeeee");
        assert_eq!(of(2), "#00ff41");
        assert_eq!(Palette::Dracula.listed(1).code(), "#ff5555");
    }

    #[test]
    fn the_neutral_colours_follow_the_letters_and_no_other_does() {
        let shown = |palette: Palette, number, letters| {
            palette.colour(Ink::Listed(number), letters, Colour::BLACK)
        };
        let (green, blue) = (Colour::hex(0x00_ff_41), Colour::hex(0x4f_d8_ff));
        for number in 0..=255 {
            let first = Palette::Draken.listed(number);
            let now = shown(Palette::Draken, number, green);
            let far = [
                first.red.abs_diff(now.red),
                first.green.abs_diff(now.green),
                first.blue.abs_diff(now.blue),
            ];
            assert!(far.iter().all(|by| *by <= 2), "{number}: {first:?} {now:?}");
            let bluish = shown(Palette::Draken, number, blue);
            if [0, 7, 8, 15].contains(&number) {
                assert!(bluish.blue >= bluish.green && bluish.green > bluish.red);
            } else {
                assert_eq!(bluish, first, "{number}");
            }
            // In every other palette no colour follows anything, and past the 16 all palettes are the same.
            for (_, other) in Palette::ALL
                .iter()
                .filter(|(_, one)| *one != Palette::Draken)
            {
                assert_eq!(shown(*other, number, blue), other.listed(number));
                if number > 15 {
                    assert_eq!(other.listed(number), first, "{number}");
                }
            }
        }
    }

    #[test]
    fn an_ink_of_the_terminal_follows_its_own_colours() {
        let (green, paper) = (Colour::hex(0x00_ff_41), Colour::hex(0x01_02_03));
        let colour = |ink| Palette::Dracula.colour(ink, green, paper);
        assert_eq!(colour(Ink::Letters), green);
        assert_eq!(colour(Ink::Paper), paper);
        assert_eq!(colour(Ink::Exact(Colour::WHITE)), Colour::WHITE);
        assert_eq!(colour(Ink::Dimmed(15)).code(), "#9e9e9e");
    }
}
