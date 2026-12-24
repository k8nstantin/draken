//! Colours: what they are, the palettes, and which colour a cell's ink stands for.

/// One solid colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Colour {
    /// How much red.
    pub red: u8,
    /// How much green.
    pub green: u8,
    /// How much blue.
    pub blue: u8,
}

impl Colour {
    /// Black: what an unpainted background is.
    pub const BLACK: Self = Self::hex(0x00_00_00);
    /// White: the brightest highlight.
    pub const WHITE: Self = Self::hex(0xff_ff_ff);
    /// What a failure is painted in.
    pub const ALARM: Self = Self::hex(0xff_4a_3d);

    /// The colour written as `0xrrggbb`.
    #[must_use]
    pub const fn hex(rgb: u32) -> Self {
        let [_, red, green, blue] = rgb.to_be_bytes();
        Self { red, green, blue }
    }

    /// Reads `#rrggbb`; anything else is `None`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(digits, 16).ok().map(Self::hex)
    }

    /// The colour as `#rrggbb`.
    #[must_use]
    pub fn code(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }

    /// Red, green and blue from 0 to 1.
    #[must_use]
    pub fn parts(self) -> [f32; 3] {
        [self.red, self.green, self.blue].map(|part| f32::from(part) / 255.0)
    }

    /// Next to black, with a touch of this colour: what is hollow in a monster, and the plate under Draken's own lines.
    #[must_use]
    pub fn hollow(self) -> Self {
        self.toward(Self::BLACK, 0.92)
    }

    /// Part of the way to another colour: 0 is this one, 1 the other.
    #[must_use]
    pub fn toward(self, other: Self, share: f32) -> Self {
        let share = share.clamp(0.0, 1.0);
        let mix = |from: u8, to: u8| {
            let value = f32::from(from) + (f32::from(to) - f32::from(from)) * share;
            u8::try_from(crate::units::whole(value)).unwrap_or(u8::MAX)
        };
        Self {
            red: mix(self.red, other.red),
            green: mix(self.green, other.green),
            blue: mix(self.blue, other.blue),
        }
    }
}

/// Which 16 basic colours programs get.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Palette {
    /// Greens, with a real red, yellow and blue so that errors and warnings stand out.
    Matrix,
    /// The usual 16.
    Classic,
}

/// The colour a program asked for, before it is looked up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ink {
    /// The terminal's own letter colour.
    Letters,
    /// The terminal's own background: see-through.
    Paper,
    /// One of the 256 colours.
    Listed(u8),
    /// A darker shade of one of the 16 basic colours.
    Dimmed(u8),
    /// A colour given as red, green and blue.
    Exact(Colour),
}

/// How far the black, the white, the grey and the bright white of the palette `matrix` are from the letters: first a
/// share of the way to white, then one to black. constant: with green letters they are the ones of the first design.
const NEUTRAL: [(u8, f32, f32); 4] = [
    (0, 0.5, 0.9216),
    (7, 0.7216, 0.0),
    (8, 0.594, 0.498),
    (15, 0.9137, 0.0),
];

/// Its neutral ones are those for green letters; `NEUTRAL` says how they follow others.
const MATRIX: [Colour; 16] = [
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
];

const CLASSIC: [Colour; 16] = [
    Colour::hex(0x00_00_00),
    Colour::hex(0xcd_31_31),
    Colour::hex(0x0d_bc_79),
    Colour::hex(0xe5_e5_10),
    Colour::hex(0x24_72_c8),
    Colour::hex(0xbc_3f_bc),
    Colour::hex(0x11_a8_cd),
    Colour::hex(0xe5_e5_e5),
    Colour::hex(0x66_66_66),
    Colour::hex(0xf1_4c_4c),
    Colour::hex(0x23_d1_8b),
    Colour::hex(0xf5_f5_43),
    Colour::hex(0x3b_8e_ea),
    Colour::hex(0xd6_70_d6),
    Colour::hex(0x29_b8_db),
    Colour::hex(0xff_ff_ff),
];

/// How much of a colour is left when a program asks for it dimmed.
const DIM_SHARE: f32 = 0.38;

impl Palette {
    /// One of the 256 colours: the 16 basic ones, the 6 x 6 x 6 cube, then 24 greys.
    #[must_use]
    pub fn listed(self, number: u8) -> Colour {
        let basic = match self {
            Self::Matrix => &MATRIX,
            Self::Classic => &CLASSIC,
        };
        if let Some(colour) = basic.get(usize::from(number)) {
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
    /// program, so in the palette `matrix` they are of the colour of the letters; the others stay what they are.
    fn tinted(self, number: u8, letters: Colour) -> Colour {
        let neutral = NEUTRAL.iter().find(|(index, _, _)| *index == number);
        match (self, neutral) {
            (Self::Matrix, Some((_, white, black))) => letters
                .toward(Colour::WHITE, *white)
                .toward(Colour::BLACK, *black),
            (Self::Matrix | Self::Classic, _) => self.listed(number),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_read_only_as_six_hex_digits() {
        assert_eq!(
            Colour::parse("#00ff41"),
            Some(Colour {
                red: 0,
                green: 255,
                blue: 65
            })
        );
        for wrong in [
            "00ff41", "#0f4", "#00ff4g", "", "#00ff411", "#+0ff41", "#é0f41",
        ] {
            assert_eq!(Colour::parse(wrong), None, "{wrong}");
        }
        assert_eq!(
            Colour {
                red: 0,
                green: 255,
                blue: 65
            }
            .code(),
            "#00ff41"
        );
    }

    #[test]
    fn the_256_colours_are_the_usual_ones_past_the_first_16() {
        let of = |number| Palette::Matrix.listed(number).code();
        assert_eq!(of(16), "#000000");
        assert_eq!(of(21), "#0000ff");
        assert_eq!(of(196), "#ff0000");
        assert_eq!(of(231), "#ffffff");
        assert_eq!(of(232), "#080808");
        assert_eq!(of(255), "#eeeeee");
        assert_eq!(of(2), "#00ff41");
        assert_eq!(Palette::Classic.listed(1).code(), "#cd3131");
    }

    #[test]
    fn a_mix_goes_from_one_colour_to_the_other() {
        let (black, white) = (Colour::BLACK, Colour::WHITE);
        assert_eq!(black.toward(white, 0.0), black);
        assert_eq!(black.toward(white, 1.0), white);
        assert_eq!(black.toward(white, 0.5).code(), "#808080");
        assert_eq!(black.toward(white, 7.0), white);
    }

    #[test]
    fn the_neutral_colours_follow_the_letters_and_no_other_does() {
        let shown = |palette: Palette, number, letters| {
            palette.colour(Ink::Listed(number), letters, Colour::BLACK)
        };
        let (green, blue) = (Colour::hex(0x00_ff_41), Colour::hex(0x4f_d8_ff));
        for number in 0..=255 {
            let first = Palette::Matrix.listed(number);
            let now = shown(Palette::Matrix, number, green);
            let far = [
                first.red.abs_diff(now.red),
                first.green.abs_diff(now.green),
                first.blue.abs_diff(now.blue),
            ];
            assert!(far.iter().all(|by| *by <= 2), "{number}: {first:?} {now:?}");
            let bluish = shown(Palette::Matrix, number, blue);
            if [0, 7, 8, 15].contains(&number) {
                assert!(bluish.blue >= bluish.green && bluish.green > bluish.red);
            } else {
                assert_eq!(bluish, first, "{number}");
            }
            let classic = Palette::Classic.listed(number);
            assert_eq!(shown(Palette::Classic, number, blue), classic);
        }
    }

    #[test]
    fn an_ink_of_the_terminal_follows_its_own_colours() {
        let (green, paper) = (Colour::hex(0x00_ff_41), Colour::hex(0x01_02_03));
        let colour = |ink| Palette::Classic.colour(ink, green, paper);
        assert_eq!(colour(Ink::Letters), green);
        assert_eq!(colour(Ink::Paper), paper);
        assert_eq!(colour(Ink::Exact(Colour::WHITE)), Colour::WHITE);
        assert_eq!(colour(Ink::Dimmed(15)).code(), "#9e9e9e");
    }
}
