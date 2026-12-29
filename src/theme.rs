//! Colours: what they are, the names of the palettes, and the inks a program asks for.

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

    /// How bright it is to the eye, from 0 to 255,000.
    #[must_use]
    pub fn bright(self) -> u32 {
        // constant: the shares of red, green and blue in the light that the eye sees, in thousandths.
        let shares = [299, 587, 114];
        let parts = [self.red, self.green, self.blue].map(u32::from);
        parts
            .iter()
            .zip(shares)
            .map(|(part, share)| part * share)
            .sum()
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

/// The letters, the background and the 16 basic colours that a terminal has. `palettes` holds the table of each, and
/// which colour an ink stands for in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Palette {
    /// Draken's own: the letters and the background of the settings, and greens with a real red, yellow and blue so
    /// that errors and warnings stand out.
    Draken,
    /// Solarized, dark.
    SolarizedDark,
    /// Solarized, light.
    SolarizedLight,
    /// Dracula.
    Dracula,
    /// Nord.
    Nord,
    /// Gruvbox, dark.
    GruvboxDark,
    /// One Dark.
    OneDark,
    /// Tokyo Night.
    TokyoNight,
    /// Monokai.
    Monokai,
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
    fn a_mix_goes_from_one_colour_to_the_other() {
        let (black, white) = (Colour::BLACK, Colour::WHITE);
        assert_eq!(black.toward(white, 0.0), black);
        assert_eq!(black.toward(white, 1.0), white);
        assert_eq!(black.toward(white, 0.5).code(), "#808080");
        assert_eq!(black.toward(white, 7.0), white);
    }
}
