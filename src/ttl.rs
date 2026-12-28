//! The time of the history: how long saved text is kept, forever or a count of days or of hours.

use std::time::Duration;

use toml::Value;

use crate::kept::counted;
use crate::shape::{Check, Control, Shape};

/// The word for no end. constant: the settings file and the panel write the same.
const FOREVER: &str = "forever";
/// The most days. constant: ten years, far beyond any time a text is kept for; the code needs an end to count with.
const DAYS_MOST: u32 = 3_650;
/// The most hours. constant: the same ten years in hours.
const HOURS_MOST: u32 = 87_600;
/// The units as the settings file has them, for one; an s follows for more. constant: the words of the file.
const DAY: &str = "day";
const HOUR: &str = "hour";
/// The seconds of an hour and of a day. constant: the clock.
const HOUR_SECS: u64 = 3_600;
const DAY_SECS: u64 = 24 * HOUR_SECS;

/// How long saved text is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ttl {
    /// Nothing is ever deleted, and nothing is looked through.
    Forever,
    /// So many days.
    Days(u32),
    /// So many hours.
    Hours(u32),
}

impl Ttl {
    /// The time it stands for; none for forever.
    #[must_use]
    pub const fn lasts(self) -> Option<Duration> {
        match self {
            Self::Forever => None,
            Self::Days(days) => Some(Duration::from_secs(days as u64 * DAY_SECS)),
            Self::Hours(hours) => Some(Duration::from_secs(hours as u64 * HOUR_SECS)),
        }
    }

    /// In words, as the settings file has it: `forever`, `30 days`, `1 day`, `12 hours`, `1 hour`.
    #[must_use]
    pub fn told(self) -> String {
        match self {
            Self::Forever => FOREVER.to_owned(),
            Self::Days(days) => counted(u64::from(days), DAY),
            Self::Hours(hours) => counted(u64::from(hours), HOUR),
        }
    }

    /// Out of what was written: the word for no end, or a count from 1 on and its unit, one space between them.
    #[must_use]
    pub fn of(written: &str) -> Option<Self> {
        if written == FOREVER {
            return Some(Self::Forever);
        }
        let (count, unit) = written.split_once(' ')?;
        if count.is_empty() || !count.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let count: u32 = count.parse().ok()?;
        // One s may follow the unit, whatever the count is.
        match unit.strip_suffix('s').unwrap_or(unit) {
            DAY if (1..=DAYS_MOST).contains(&count) => Some(Self::Days(count)),
            HOUR if (1..=HOURS_MOST).contains(&count) => Some(Self::Hours(count)),
            _ => None,
        }
    }
}

impl Shape for Ttl {
    fn written(&self, _name: &str) -> String {
        Value::from(self.told()).to_string()
    }
}

/// A time of the history.
#[derive(Debug)]
pub struct Time;

impl Check<Ttl> for Time {
    fn check(&self, value: &Value) -> Option<Ttl> {
        Ttl::of(value.as_str()?)
    }
    fn wants(&self) -> String {
        format!(
            "\"{FOREVER}\", or 1 to {DAYS_MOST} days as \"30 days\", or 1 to {HOURS_MOST} hours as \"12 hours\""
        )
    }
    fn control(&self) -> Control {
        Control::Text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(written: &str) -> Option<Ttl> {
        Time.check(&Value::from(written))
    }

    #[test]
    fn it_is_read_and_written_back_the_same() {
        for (written, ttl, secs) in [
            ("forever", Ttl::Forever, None),
            ("30 days", Ttl::Days(30), Some(2_592_000)),
            ("1 day", Ttl::Days(1), Some(86_400)),
            ("12 hours", Ttl::Hours(12), Some(43_200)),
            ("1 hour", Ttl::Hours(1), Some(3_600)),
            ("3650 days", Ttl::Days(3_650), Some(315_360_000)),
            ("87600 hours", Ttl::Hours(87_600), Some(315_360_000)),
        ] {
            assert_eq!(read(written), Some(ttl), "{written}");
            assert_eq!(ttl.told(), written);
            assert_eq!(ttl.written("history_ttl"), format!("\"{written}\""));
            assert_eq!(ttl.lasts().map(|time| time.as_secs()), secs, "{written}");
        }
    }

    #[test]
    fn one_of_several_and_several_of_one_are_read_and_written_right() {
        assert_eq!(read("1 hours"), Some(Ttl::Hours(1)));
        assert_eq!(read("1 days"), Some(Ttl::Days(1)));
        assert_eq!(read("2 day"), Some(Ttl::Days(2)));
        assert_eq!(Ttl::Days(2).told(), "2 days");
    }

    #[test]
    fn what_is_no_time_is_refused() {
        for wrong in [
            "0 days",
            "-1 days",
            "30",
            "days",
            "5 weeks",
            "3651 days",
            "87601 hours",
            "99999999999 days",
            "+3 days",
            "3  days",
            " 3 days",
            "3 days ",
            "1.5 days",
            "Forever",
            "",
        ] {
            assert_eq!(read(wrong), None, "{wrong:?}");
        }
        assert_eq!(Time.check(&Value::Integer(30)), None, "a bare number");
        assert_eq!(Time.check(&Value::Boolean(true)), None);
    }

    #[test]
    fn the_panel_is_told_what_it_wants_and_gets_a_field() {
        assert_eq!(Time.control(), Control::Text);
        assert_eq!(
            Time.wants(),
            "\"forever\", or 1 to 3650 days as \"30 days\", or 1 to 87600 hours as \"12 hours\""
        );
    }
}
