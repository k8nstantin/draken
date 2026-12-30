//! What the card of the phone shows on the drum of the Mac.

use std::sync::Arc;
use std::time::Instant;

use qrcode::{Color, EcLevel, QrCode};

/// A QR code as its modules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Qr {
    /// How many modules it has on each side.
    pub side: usize,
    /// Which of them are dark, row by row.
    dark: Vec<bool>,
}

impl Qr {
    /// The code of these letters; none when they are too many.
    #[must_use]
    pub fn of(letters: &str) -> Option<Self> {
        let code = QrCode::with_error_correction_level(letters, EcLevel::M).ok()?; // safe-because: the card says so
        Some(Self {
            side: code.width(),
            dark: code
                .into_colors()
                .iter()
                .map(|one| *one == Color::Dark)
                .collect(),
        })
    }

    /// The runs of dark modules: the column and the row where each begins, and how many modules it is long.
    #[must_use]
    pub fn runs(&self) -> Vec<[usize; 3]> {
        let mut runs = Vec::new();
        for (row, line) in self.dark.chunks(self.side.max(1)).enumerate() {
            let mut column = 0;
            for run in line.chunk_by(|one, next| one == next) {
                if run.first() == Some(&true) {
                    runs.push([column, row, run.len()]);
                }
                column += run.len();
            }
        }
        runs
    }
}

/// What the card shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Face {
    /// There is no card.
    #[default]
    None,
    /// A code was asked for and is on its way.
    Coming,
    /// A code to scan.
    Code {
        /// Its squares.
        qr: Arc<Qr>,
        /// The name of the phone that is paired, whose place another one takes.
        instead_of: Option<String>,
    },
    /// The same code after a while: no phone has come, and something may be in the way.
    Hint(Arc<Qr>),
    /// The time of the code is over: a click brings a new one.
    Over,
    /// The phone that is paired, and how it stands.
    Paired {
        /// Its name.
        name: String,
        /// How it stands.
        says: String,
    },
    /// Why there is no code.
    Trouble(String),
}

/// What the windows know of the phone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stands {
    /// What the card shows.
    pub face: Face,
    /// Whether wireless is on, when a phone is paired.
    pub paired: Option<bool>,
    /// Since when the phone is in that has used the code, until the drum closes.
    pub came: Option<Instant>,
}

impl Stands {
    /// Whether the drum has the card.
    #[must_use]
    pub fn has_card(&self) -> bool {
        self.face != Face::None
    }

    /// Whether a code is shown or about to be: then the drum stays open whatever is clicked.
    #[must_use]
    pub const fn has_code(&self) -> bool {
        match self.face {
            Face::Coming | Face::Code { .. } | Face::Hint(_) => true,
            Face::None | Face::Over | Face::Paired { .. } | Face::Trouble(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Qr;

    #[test]
    fn the_code_is_as_large_as_measured_and_its_runs_are_its_dark_modules() {
        let letters = "x".repeat(130);
        let qr = Qr::of(&letters).unwrap();
        assert_eq!(qr.side, 49);
        let dark: usize = qr.runs().iter().map(|[_, _, long]| long).sum();
        assert_eq!(dark, qr.dark.iter().filter(|dark| **dark).count());
        // The corner of every code: seven dark ones, and one dark, five light, one dark below.
        assert_eq!(qr.runs()[0], [0, 0, 7]);
        assert!(qr.runs().contains(&[0, 1, 1]) && qr.runs().contains(&[6, 1, 1]));
        assert_eq!(Qr::of(&"x".repeat(5_000)), None);
    }
}
