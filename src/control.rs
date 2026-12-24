//! What one parameter is changed with in the settings panel: how its value is told, the next one up or down, and the
//! value that a slider or a typed text stands for.

use toml::Value;

use crate::kept::{Kept, bytes};
use crate::shape::Control;

/// The highest number a slider reaches; above it there is less and more. constant: a pixel of it is one step.
const SLIDER: f64 = 200.0;
/// How many steps a slider has at least. constant: fine enough to see.
const STEPS: f64 = 50.0;

/// What a switch that is on says, in the panel and in the menu. constant: the words of the panel
pub const ON: &str = "on";
/// What one that is off says.
pub const OFF: &str = "off"; // constant: see `ON`

/// A slider the mouse has hold of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slide {
    /// The parameter it changes.
    pub name: &'static str,
    /// Where it begins, and how long it is, in pixels.
    pub track: [f32; 2],
    /// What it goes through.
    pub range: Range,
}

/// What a slider goes through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Range {
    /// Numbers.
    Numbers {
        /// The lowest.
        low: f64,
        /// The highest.
        high: f64,
        /// Whether they have no part behind the point.
        whole: bool,
    },
    /// The amounts of old text.
    Kept,
}

impl Slide {
    /// The value at a place of the mouse.
    #[must_use]
    pub fn value(&self, x: f32) -> Value {
        let [from, long] = self.track;
        let share = f64::from(((x - from) / long.max(1.0)).clamp(0.0, 1.0));
        match self.range {
            Range::Numbers { low, high, whole } => {
                let step = if whole {
                    1.0
                } else {
                    round((high - low) / STEPS, false).min(1.0)
                };
                let at = (share * (high - low) / step).round() * step + low;
                number(at.clamp(low, high), whole)
            }
            Range::Kept => Kept::stop(share).value(),
        }
    }
}

/// The slider of a parameter, if it has one, and where its knob stands, from 0 to 1.
#[must_use]
pub fn slider(name: &str, control: &Control, value: &Value) -> Option<(Range, f64)> {
    match *control {
        // The end of a name tells its unit: a time has better steps than a slider gives it.
        Control::Number { low, high, whole } if high <= SLIDER && unit(name).is_empty() => {
            let at = (as_number(value)? - low) / (high - low).max(f64::EPSILON);
            Some((Range::Numbers { low, high, whole }, at.clamp(0.0, 1.0)))
        }
        Control::Kept => Some((Range::Kept, Kept::of(value)?.place())),
        Control::Number { .. }
        | Control::Colour
        | Control::Colours
        | Control::Switch
        | Control::OneOf(_)
        | Control::Several(_)
        | Control::Text => None,
    }
}

/// The next value down or up: 1, 2, 5, 10 and so on, and for bytes the half or the double.
#[must_use]
pub fn step(name: &str, control: &Control, value: &Value, up: bool) -> Option<Value> {
    let Control::Number { low, high, whole } = *control else {
        return None;
    };
    let now = as_number(value)?;
    let next = if name.ends_with("_bytes") {
        if up { now * 2.0 } else { now / 2.0 }
    } else if up {
        round((now * 1.001).max(1.0), true)
    } else {
        round(now * 0.999, false)
    };
    let next = if whole { next.floor() } else { next };
    Some(number(next.clamp(low, high), whole))
}

/// The round number at a number or right below it, or with `up` right above it: 1, 2 or 5 with any zeros. Whole
/// numbers below 1 are 0.
fn round(value: f64, up: bool) -> f64 {
    if value <= 0.0 {
        return 0.0;
    }
    let ten = 10_f64.powf(value.log10().floor());
    let steps = [1.0, 2.0, 5.0, 10.0].map(|step| step * ten);
    let close = 1.0 + 1e-9;
    if up {
        let above = steps.iter().find(|step| **step * close >= value);
        above.copied().unwrap_or(value)
    } else {
        let below = steps.iter().rev().find(|step| **step <= value * close);
        below.copied().unwrap_or(value)
    }
}

fn as_number(value: &Value) -> Option<f64> {
    value
        .as_float()
        .or_else(|| value.as_integer().map(|whole| whole as f64))
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "every whole number of a parameter is far below the largest"
)]
fn number(value: f64, whole: bool) -> Value {
    if whole {
        Value::Integer(value.round() as i64)
    } else {
        // Without the tail that comes of adding up steps.
        Value::Float((value * 1_000.0).round() / 1_000.0)
    }
}

/// The unit that stands behind a number, told by the end of its name.
fn unit(name: &str) -> &'static str {
    if name.ends_with("_ms") {
        " ms"
    } else if name.ends_with("_secs") {
        " s"
    } else {
        ""
    }
}

/// A value as the panel tells it.
#[must_use]
pub fn told(name: &str, control: &Control, value: &Value) -> String {
    match (control, value) {
        (Control::Kept, _) => Kept::of(value).map_or_else(String::new, Kept::told),
        (Control::Number { .. }, Value::Integer(count)) if name.ends_with("_bytes") => {
            bytes(u64::try_from(*count).unwrap_or(0))
        }
        (Control::Number { .. }, _) => format!("{}{}", field(control, value), unit(name)),
        (Control::Switch, Value::Boolean(on)) => if *on { ON } else { OFF }.to_owned(),
        _ => field(control, value),
    }
}

/// A value as it is typed in a field.
#[must_use]
pub fn field(control: &Control, value: &Value) -> String {
    match value {
        Value::String(text) if *control == Control::Text => text.chars().map(escaped).collect(),
        Value::String(text) => text.clone(),
        Value::Array(items) => {
            let items = items.iter().filter_map(Value::as_str);
            items.collect::<Vec<_>>().join(", ")
        }
        Value::Integer(_)
        | Value::Float(_)
        | Value::Boolean(_)
        | Value::Datetime(_)
        | Value::Table(_) => value.to_string(),
    }
}

/// A letter as TOML writes it between quotes.
fn escaped(char: char) -> String {
    match char {
        '\\' | '"' => format!("\\{char}"),
        _ if char.is_control() => format!("\\u{:04X}", u32::from(char)),
        _ => char.to_string(),
    }
}

/// The value that was typed in a field. What cannot be one is text, which the check of the parameter refuses.
#[must_use]
pub fn typed(control: &Control, text: &str) -> Value {
    let raw = || Value::from(text.trim());
    match control {
        Control::Number { whole: true, .. } => {
            text.trim().parse().map_or_else(|_| raw(), Value::Integer)
        }
        Control::Number { .. } => text.trim().parse().map_or_else(|_| raw(), Value::Float),
        Control::Kept => text.trim().parse().map_or_else(|_| raw(), Value::Integer),
        Control::Switch => text.trim().parse().map_or_else(|_| raw(), Value::Boolean),
        Control::Colours | Control::Several(_) => {
            let items = text
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty());
            Value::Array(items.map(Value::from).collect())
        }
        // Between quotes, as in the settings file; what is wrong there is taken letter by letter.
        Control::Text => read(&format!("\"{text}\"")).unwrap_or_else(|| Value::from(text)),
        Control::Colour | Control::OneOf(_) => raw(),
    }
}

/// A value as the settings file writes it.
#[must_use]
pub fn read(written: &str) -> Option<Value> {
    let table = format!("value = {written}").parse::<toml::Table>();
    table.ok()?.remove("value") // safe-because: what is no TOML is no value
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: Control = Control::Number {
        low: 0.0,
        high: 86_400.0,
        whole: true,
    };

    #[test]
    fn less_and_more_go_through_round_numbers_and_stop_at_the_ends() {
        let steps = |up: bool, mut value: Value| {
            let mut seen = vec![];
            for _ in 0..30 {
                value = step("asleep_secs", &WHOLE, &value, up).unwrap();
                seen.push(value.as_integer().unwrap());
            }
            seen.dedup();
            seen
        };
        assert_eq!(
            steps(true, Value::Integer(0)),
            [
                1, 2, 5, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000, 50_000,
                86_400
            ]
        );
        assert_eq!(
            steps(false, Value::Integer(300)),
            [200, 100, 50, 20, 10, 5, 2, 1, 0]
        );
        let size = Control::Number {
            low: f64::from(1 << 30),
            high: 100.0 * f64::from(1 << 30),
            whole: true,
        };
        let ten = Value::Integer(10 << 30);
        let more = step("disk_free_min_bytes", &size, &ten, true).unwrap();
        assert_eq!(told("disk_free_min_bytes", &size, &more), "20 GiB");
    }

    #[test]
    fn a_slider_reaches_both_ends_and_goes_in_steps() {
        let range = |low, high, whole| Range::Numbers { low, high, whole };
        let slide = |range| Slide {
            name: "any",
            track: [100.0, 300.0],
            range,
        };
        let one = slide(range(0.0, 1.0, false));
        for (x, wanted) in [
            (0.0, 0.0),
            (100.0, 0.0),
            (250.0, 0.5),
            (400.0, 1.0),
            (9e9, 1.0),
        ] {
            assert_eq!(one.value(x), Value::Float(wanted), "{x}");
        }
        assert_eq!(one.value(256.0), Value::Float(0.52));
        let whole = slide(range(1.0, 8.0, true));
        assert_eq!(whole.value(400.0), Value::Integer(8));
        assert_eq!(slide(Range::Kept).value(400.0), Value::from("unlimited"));
        assert_eq!(slide(Range::Kept).value(0.0), Value::Integer(0));
        let control = Control::Number {
            low: 0.0,
            high: 12.0,
            whole: false,
        };
        let (_, place) = slider("fire_width", &control, &Value::Float(6.0)).unwrap();
        assert!((place - 0.5).abs() < 1e-9);
        assert_eq!(slider("asleep_secs", &WHOLE, &Value::Integer(6)), None);
    }

    #[test]
    fn what_a_field_shows_is_the_value_when_it_is_typed_again() {
        let odd = "\u{1b}\r a \"quoted\" C:\\ ü";
        for (control, value) in [
            (Control::Text, Value::from(odd)),
            (Control::Text, Value::from("/bin/zsh")),
            (Control::Colour, Value::from("#4fd8ff")),
            (Control::Colours, Value::from(vec!["#4fd8ff", "#000000"])),
            (WHOLE, Value::Integer(12)),
            (Control::Kept, Value::from("unlimited")),
            (Control::Kept, Value::Integer(5)),
            (
                Control::Number {
                    low: 0.0,
                    high: 1.0,
                    whole: false,
                },
                Value::Float(0.38),
            ),
        ] {
            assert_eq!(typed(&control, &field(&control, &value)), value);
        }
        assert_eq!(typed(&Control::Text, "a\"b"), Value::from("a\"b"));
        assert_eq!(
            typed(&WHOLE, "many"),
            Value::from("many"),
            "refused by its check"
        );
    }

    #[test]
    fn values_are_told_with_their_unit() {
        let told = |name, control: &Control, value: Value| told(name, control, &value);
        assert_eq!(told("decode_ms", &WHOLE, Value::Integer(120)), "120 ms");
        assert_eq!(told("asleep_secs", &WHOLE, Value::Integer(60)), "60 s");
        assert_eq!(
            told("paste_max_bytes", &WHOLE, Value::Integer(16 << 20)),
            "16 MiB"
        );
        assert_eq!(told("notify", &Control::Switch, Value::Boolean(true)), "on");
        assert_eq!(
            told("notify", &Control::Switch, Value::Boolean(false)),
            "off"
        );
        assert_eq!(bytes(1_100), "1 KiB");
        assert_eq!(bytes(1_600), "1.5 KiB");
        assert_eq!(bytes(12), "12 bytes");
    }
}
