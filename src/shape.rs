//! The shapes a parameter can have: how each is checked when it is read, and how it is written back.

use std::time::Duration;

use crate::theme::Colour;

/// When a change in the settings file takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Live {
    /// At the next frame.
    Yes,
    /// For terminals opened from then on.
    NewTerminals,
    /// After a restart.
    No,
}

/// A value of the settings file that was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The name it was given for.
    pub name: String,
    /// What it should have been.
    pub wants: String,
}

/// A value a parameter can hold.
pub trait Shape: Clone + PartialEq {
    /// The value as it stands in the settings file under this name.
    fn written(&self, name: &str) -> String;
}

/// What a value must be to be taken.
pub trait Check<T> {
    /// The value, if it has the right shape.
    fn check(&self, value: &toml::Value) -> Option<T>;
    /// The right shape, in words.
    fn wants(&self) -> String;
    /// What the settings panel changes it with.
    fn control(&self) -> Control;
}

/// What a value is changed with in the settings panel.
#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    /// One of the colours at hand.
    Colour,
    /// The colours of a list.
    Colours,
    /// On and off.
    Switch,
    /// A number from the lowest to the highest.
    Number {
        /// The lowest.
        low: f64,
        /// The highest.
        high: f64,
        /// Whether it has no part behind the point.
        whole: bool,
    },
    /// One of these names.
    OneOf(Vec<&'static str>),
    /// Some of these names.
    Several(Vec<&'static str>),
    /// A field to type in.
    Text,
    /// An amount of old text.
    Kept,
}

/// A number without a part behind the point.
fn counted(low: u32, high: u32) -> Control {
    Control::Number {
        low: low.into(),
        high: high.into(),
        whole: true,
    }
}

/// A choice from a list of names.
pub trait OneOf: Copy + PartialEq + 'static {
    /// Every choice with its name.
    const ALL: &'static [(&'static str, Self)];

    /// The name of this choice.
    #[must_use]
    fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, choice)| *choice == self)
            .map_or("", |(name, _)| name)
    }

    /// The choice after this one, and the first after the last.
    #[must_use]
    fn next(self) -> Self {
        let after = Self::ALL
            .iter()
            .skip_while(|(_, choice)| *choice != self)
            .nth(1);
        after
            .or(Self::ALL.first())
            .map_or(self, |(_, choice)| *choice)
    }
}

/// A measure from the first to the second.
#[derive(Debug)]
pub struct Between(pub f32, pub f32);
/// A whole number from the first to the second.
#[derive(Debug)]
pub struct Whole(pub u32, pub u32);
/// A whole number from the first to the second, either of which may lie below zero.
#[derive(Debug)]
pub struct Signed(pub i32, pub i32);
/// Milliseconds from the first to the second.
#[derive(Debug)]
pub struct Millis(pub u32, pub u32);
/// Seconds from the first to the second.
#[derive(Debug)]
pub struct Secs(pub u32, pub u32);
/// True or false.
#[derive(Debug)]
pub struct Flag;
/// One name of a list of names.
#[derive(Debug)]
pub struct Choice;
/// A list of names, at least one.
#[derive(Debug)]
pub struct Choices;
/// Text of so many bytes, from the first to the second.
#[derive(Debug)]
pub struct Text(pub usize, pub usize);
/// Colours written as `#rrggbb`.
#[derive(Debug)]
pub struct Colours;

/// The most colours or names in a list. constant: keeps a key that goes through it usable.
const LIST_MOST: usize = 32;

impl Colours {
    /// A single colour.
    pub const ONE: Self = Self;
    /// A list of colours, at least one.
    pub const LIST: Self = Self;
}

fn whole(value: &toml::Value, low: u32, high: u32) -> Option<u32> {
    let number = u32::try_from(value.as_integer()?).ok()?;
    (low..=high).contains(&number).then_some(number)
}

fn list<T>(value: &toml::Value, one: impl Fn(&toml::Value) -> Option<T>) -> Option<Vec<T>> {
    let items = value.as_array()?;
    if items.is_empty() || items.len() > LIST_MOST {
        return None;
    }
    items.iter().map(one).collect()
}

impl Check<f32> for Between {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "checked to lie in a small range right after"
    )]
    fn check(&self, value: &toml::Value) -> Option<f32> {
        let number = match value.as_float() {
            Some(number) => number as f32,
            None => value.as_integer()? as f32,
        };
        (self.0..=self.1).contains(&number).then_some(number)
    }
    fn wants(&self) -> String {
        format!("a number from {} to {}", self.0, self.1)
    }
    fn control(&self) -> Control {
        Control::Number {
            low: self.0.into(),
            high: self.1.into(),
            whole: false,
        }
    }
}

impl Check<u32> for Whole {
    fn check(&self, value: &toml::Value) -> Option<u32> {
        whole(value, self.0, self.1)
    }
    fn wants(&self) -> String {
        format!("a whole number from {} to {}", self.0, self.1)
    }
    fn control(&self) -> Control {
        counted(self.0, self.1)
    }
}

impl Check<usize> for Whole {
    fn check(&self, value: &toml::Value) -> Option<usize> {
        usize::try_from(whole(value, self.0, self.1)?).ok()
    }
    fn wants(&self) -> String {
        <Self as Check<u32>>::wants(self)
    }
    fn control(&self) -> Control {
        counted(self.0, self.1)
    }
}

impl Check<i32> for Signed {
    fn check(&self, value: &toml::Value) -> Option<i32> {
        let number = i32::try_from(value.as_integer()?).ok()?;
        (self.0..=self.1).contains(&number).then_some(number)
    }
    fn wants(&self) -> String {
        format!("a whole number from {} to {}", self.0, self.1)
    }
    fn control(&self) -> Control {
        Control::Number {
            low: self.0.into(),
            high: self.1.into(),
            whole: true,
        }
    }
}

impl Check<Duration> for Millis {
    fn check(&self, value: &toml::Value) -> Option<Duration> {
        Some(Duration::from_millis(whole(value, self.0, self.1)?.into()))
    }
    fn wants(&self) -> String {
        format!("whole milliseconds from {} to {}", self.0, self.1)
    }
    fn control(&self) -> Control {
        counted(self.0, self.1)
    }
}

impl Check<Duration> for Secs {
    fn check(&self, value: &toml::Value) -> Option<Duration> {
        Some(Duration::from_secs(whole(value, self.0, self.1)?.into()))
    }
    fn wants(&self) -> String {
        format!("whole seconds from {} to {}", self.0, self.1)
    }
    fn control(&self) -> Control {
        counted(self.0, self.1)
    }
}

impl Check<bool> for Flag {
    fn check(&self, value: &toml::Value) -> Option<bool> {
        value.as_bool()
    }
    fn wants(&self) -> String {
        "true or false".to_owned()
    }
    fn control(&self) -> Control {
        Control::Switch
    }
}

impl Check<String> for Text {
    fn check(&self, value: &toml::Value) -> Option<String> {
        let text = value.as_str()?;
        ((self.0..=self.1).contains(&text.len()) && !text.contains('\0')).then(|| text.to_owned())
    }
    fn wants(&self) -> String {
        format!("text of {} to {} bytes", self.0, self.1)
    }
    fn control(&self) -> Control {
        Control::Text
    }
}

impl Check<Colour> for Colours {
    fn check(&self, value: &toml::Value) -> Option<Colour> {
        Colour::parse(value.as_str()?)
    }
    fn wants(&self) -> String {
        "a colour like \"#00ff41\"".to_owned()
    }
    fn control(&self) -> Control {
        Control::Colour
    }
}

impl Check<Vec<Colour>> for Colours {
    fn check(&self, value: &toml::Value) -> Option<Vec<Colour>> {
        list(value, |item| Check::<Colour>::check(self, item))
    }
    fn wants(&self) -> String {
        format!("a list of 1 to {LIST_MOST} colours like \"#00ff41\"")
    }
    fn control(&self) -> Control {
        Control::Colours
    }
}

fn chosen<T: OneOf>(value: &toml::Value) -> Option<T> {
    let wanted = value.as_str()?;
    T::ALL
        .iter()
        .find(|(name, _)| *name == wanted)
        .map(|(_, choice)| *choice)
}

/// The name of every choice. A second name of one, which a file of before may hold, is read and not offered.
fn names<T: OneOf>() -> impl Iterator<Item = &'static str> {
    let first = |(name, choice): &&(&'static str, T)| choice.name() == *name;
    T::ALL.iter().filter(first).map(|(name, _)| *name)
}

fn listed<T: OneOf>() -> String {
    names::<T>().collect::<Vec<_>>().join(", ")
}

impl<T: OneOf> Check<T> for Choice {
    fn check(&self, value: &toml::Value) -> Option<T> {
        chosen(value)
    }
    fn wants(&self) -> String {
        format!("one of: {}", listed::<T>())
    }
    fn control(&self) -> Control {
        Control::OneOf(names::<T>().collect())
    }
}

impl<T: OneOf> Check<Vec<T>> for Choices {
    fn check(&self, value: &toml::Value) -> Option<Vec<T>> {
        list(value, chosen)
    }
    fn wants(&self) -> String {
        format!("a list of 1 to {LIST_MOST} of: {}", listed::<T>())
    }
    fn control(&self) -> Control {
        Control::Several(names::<T>().collect())
    }
}

fn quoted(text: &str) -> String {
    toml::Value::String(text.to_owned()).to_string()
}

fn bracketed(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(", "))
}

impl<T: OneOf> Shape for T {
    fn written(&self, _name: &str) -> String {
        quoted(self.name())
    }
}

impl<T: OneOf> Shape for Vec<T> {
    fn written(&self, _name: &str) -> String {
        bracketed(self.iter().map(|choice| quoted(choice.name())))
    }
}

impl Shape for Vec<Colour> {
    fn written(&self, _name: &str) -> String {
        bracketed(self.iter().map(|colour| quoted(&colour.code())))
    }
}

impl Shape for Colour {
    fn written(&self, _name: &str) -> String {
        quoted(&self.code())
    }
}

impl Shape for String {
    fn written(&self, _name: &str) -> String {
        quoted(self)
    }
}

impl Shape for f32 {
    fn written(&self, _name: &str) -> String {
        format!("{self:?}")
    }
}

impl Shape for u32 {
    fn written(&self, _name: &str) -> String {
        self.to_string()
    }
}

impl Shape for usize {
    fn written(&self, _name: &str) -> String {
        self.to_string()
    }
}

impl Shape for i32 {
    fn written(&self, _name: &str) -> String {
        self.to_string()
    }
}

impl Shape for bool {
    fn written(&self, _name: &str) -> String {
        self.to_string()
    }
}

impl Shape for Duration {
    /// In the unit the name ends in.
    fn written(&self, name: &str) -> String {
        if name.ends_with("_secs") {
            self.as_secs().to_string()
        } else {
            self.as_millis().to_string()
        }
    }
}

/// The table with the section `[look]` laid into it; a name given in both places keeps the one outside.
pub(crate) fn flat(table: &toml::Table) -> toml::Table {
    let mut flat = table.clone();
    if let Some(toml::Value::Table(look)) = flat.remove("look") {
        for (name, value) in look {
            flat.entry(name).or_insert(value);
        }
    }
    flat
}

/// Names what stands in the table and is no parameter.
pub(crate) fn unknown(table: &toml::Table, names: &[&str], refused: &mut Vec<Refusal>) {
    let strangers = table.keys().filter(|key| !names.contains(&key.as_str()));
    refused.extend(strangers.map(|key| Refusal {
        name: key.clone(),
        wants: "no parameter has this name".to_owned(),
    }));
}

/// Reads one parameter out of the table, or names it among the refused.
pub(crate) fn take<T: Shape>(
    table: &toml::Table,
    name: &'static str,
    check: &impl Check<T>,
    into: &mut T,
    refused: &mut Vec<Refusal>,
) {
    let Some(value) = table.get(name) else { return };
    match check.check(value) {
        Some(good) => *into = good,
        None => refused.push(Refusal {
            name: name.to_owned(),
            wants: check.wants(),
        }),
    }
}

/// Takes one new value, or names it among those that wait for a restart.
pub(crate) fn adopt<T: Shape>(
    old: &mut T,
    new: &T,
    (name, live): (&'static str, Live),
    waiting: &mut Vec<&'static str>,
) {
    if old == new {
        return;
    }
    match live {
        Live::Yes | Live::NewTerminals => *old = new.clone(),
        Live::No => waiting.push(name),
    }
}
