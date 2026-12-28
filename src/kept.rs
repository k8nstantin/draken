//! Amounts on the disk and the folder text is saved in: shapes that only a few parameters have.

use toml::Value;

use crate::shape::{Check, Control, Shape};

/// How much old text a terminal keeps on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// So many bytes; 0 is none.
    Bytes(u64),
    /// All of it, as long as the disk has room.
    Unlimited,
}

/// The word for all of it. constant: the settings file and the panel write the same.
const UNLIMITED: &str = "unlimited";

impl Kept {
    /// The most bytes.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        match self {
            Self::Bytes(bytes) => bytes,
            Self::Unlimited => u64::MAX,
        }
    }

    /// As the settings file has it.
    #[must_use]
    pub fn value(self) -> Value {
        match self {
            Self::Bytes(bytes) => Value::Integer(i64::try_from(bytes).unwrap_or(i64::MAX)),
            Self::Unlimited => Value::from(UNLIMITED),
        }
    }

    /// Out of the settings file.
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        History(u64::MAX).check(value)
    }

    /// The amount at a share of the way along the slider, from 0 to 1.
    #[must_use]
    pub fn stop(share: f64) -> Self {
        let far = |place: usize| (place as f64 / STOPS.len() as f64 - share).abs();
        let nearest = (0..=STOPS.len()).min_by(|one, other| far(*one).total_cmp(&far(*other)));
        let stop = nearest.and_then(|place| STOPS.get(place));
        stop.map_or(Self::Unlimited, |bytes| Self::Bytes(*bytes))
    }

    /// Where it stands on the slider, from 0 to 1.
    #[must_use]
    pub fn place(self) -> f64 {
        let below = STOPS.iter().filter(|stop| **stop < self.bytes()).count();
        below as f64 / STOPS.len() as f64
    }

    /// In words, with the lines it holds.
    #[must_use]
    pub fn told(self) -> String {
        let bytes = match self {
            Self::Unlimited => return "unlimited, while the disk has room".to_owned(),
            Self::Bytes(0) => return "nothing".to_owned(),
            Self::Bytes(bytes) => bytes,
        };
        let lines = match bytes / LINE {
            few @ 0..1_000 => few.to_string(),
            many @ 1_000..1_000_000 => format!("{} thousand", many / 1_000),
            many => format!("{} million", many / 1_000_000),
        };
        format!("{}, about {lines} lines", self::bytes(bytes))
    }
}

/// A count with the word for what is counted, as it is written and said: `1 day`, `30 days`.
#[must_use]
pub fn counted(count: u64, one: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {one}s")
    }
}

/// So many bytes in words.
#[must_use]
pub fn bytes(count: u64) -> String {
    let units = [("GiB", 1_u64 << 30), ("MiB", 1 << 20), ("KiB", 1 << 10)];
    let fits = units.iter().find(|(_, size)| count >= *size);
    let Some((name, size)) = fits else {
        return format!("{count} bytes");
    };
    let tenths = count.saturating_mul(10) / size;
    match (tenths / 10, tenths % 10) {
        (whole, 0) => format!("{whole} {name}"),
        (whole, part) => format!("{whole}.{part} {name}"),
    }
}

/// What the slider goes through before all of it.
const STOPS: [u64; 8] = [
    0,
    50 << 20,
    100 << 20,
    500 << 20,
    1 << 30,
    2 << 30,
    10 << 30,
    50 << 30,
];

/// The bytes of a line on the disk. constant: measured with coloured lines of 80 letters.
const LINE: u64 = 83;

impl Shape for Kept {
    fn written(&self, _name: &str) -> String {
        self.value().to_string()
    }
}

/// An amount of old text: up to so many bytes, or all of it.
#[derive(Debug)]
pub struct History(pub u64);

impl Check<Kept> for History {
    fn check(&self, value: &Value) -> Option<Kept> {
        if value.as_str() == Some(UNLIMITED) {
            return Some(Kept::Unlimited);
        }
        let bytes = u64::try_from(value.as_integer()?).ok()?;
        (bytes <= self.0).then_some(Kept::Bytes(bytes))
    }
    fn wants(&self) -> String {
        format!("whole bytes from 0 to {}, or \"{UNLIMITED}\"", self.0)
    }
    fn control(&self) -> Control {
        Control::Kept
    }
}

/// Bytes from the first to the second.
#[derive(Debug)]
pub struct Bytes(pub u64, pub u64);

impl Check<u64> for Bytes {
    fn check(&self, value: &Value) -> Option<u64> {
        let bytes = u64::try_from(value.as_integer()?).ok()?;
        (self.0..=self.1).contains(&bytes).then_some(bytes)
    }
    fn wants(&self) -> String {
        format!("whole bytes from {} to {}", self.0, self.1)
    }
    fn control(&self) -> Control {
        Control::Number {
            low: self.0 as f64,
            high: self.1 as f64,
            whole: true,
        }
    }
}

impl Shape for u64 {
    fn written(&self, _name: &str) -> String {
        self.to_string()
    }
}

/// A folder of at most so many bytes, from the top of the disk or from the operator's home.
#[derive(Debug)]
pub struct Folder(pub usize);

impl Check<String> for Folder {
    fn check(&self, value: &Value) -> Option<String> {
        let text = value.as_str()?;
        // constant: how a path from the top of the disk or from home begins, on every Mac
        let rooted = ["/", "~/"].iter().any(|start| text.starts_with(start));
        let good = rooted && text.len() <= self.0 && !text.contains(char::is_control);
        good.then(|| text.to_owned())
    }
    fn wants(&self) -> String {
        format!(
            "a folder that begins with / or ~/, of at most {} bytes",
            self.0
        )
    }
    fn control(&self) -> Control {
        Control::Text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slider_goes_through_every_amount_and_tells_its_lines() {
        let told: Vec<String> = (0..=8)
            .map(|place| Kept::stop(f64::from(place) / 8.0).told())
            .collect();
        assert_eq!(
            told,
            [
                "nothing",
                "50 MiB, about 631 thousand lines",
                "100 MiB, about 1 million lines",
                "500 MiB, about 6 million lines",
                "1 GiB, about 12 million lines",
                "2 GiB, about 25 million lines",
                "10 GiB, about 129 million lines",
                "50 GiB, about 646 million lines",
                "unlimited, while the disk has room",
            ]
        );
        for place in 0..=8 {
            let share = f64::from(place) / 8.0;
            assert!((Kept::stop(share).place() - share).abs() < 1e-9);
            assert_eq!(
                Kept::of(&Kept::stop(share).value()),
                Some(Kept::stop(share))
            );
        }
    }

    #[test]
    fn old_text_is_kept_up_to_a_limit_or_without_one() {
        let check = |value: Value| History(100).check(&value);
        assert_eq!(check(Value::from(0)), Some(Kept::Bytes(0)));
        assert_eq!(check(Value::from(100)), Some(Kept::Bytes(100)));
        assert_eq!(check(Value::from("unlimited")), Some(Kept::Unlimited));
        for wrong in [
            Value::from(101),
            Value::from(-1),
            Value::from("all"),
            Value::from(1.5),
        ] {
            assert_eq!(check(wrong.clone()), None, "{wrong}");
        }
        for kept in [Kept::Bytes(7), Kept::Unlimited] {
            let table: toml::Table = format!("x = {}", kept.written("x")).parse().unwrap();
            assert_eq!(
                check(table["x"].clone()),
                Some(kept),
                "it reads what it wrote"
            );
        }
    }

    #[test]
    fn a_folder_begins_at_the_top_or_at_home() {
        let check = |text: &str| Folder(10).check(&Value::from(text)).is_some();
        assert!(check("/tmp/x") && check("~/draken"));
        assert!(!check("draken") && !check("~draken") && !check("") && !check("/a\nb"));
        assert!(check("/234567890") && !check("/2345678901"));
        assert!(Bytes(5, 6).check(&Value::from(4)).is_none());
        assert_eq!(Bytes(5, 6).check(&Value::from(6)), Some(6));
    }
}
