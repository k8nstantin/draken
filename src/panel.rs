//! The settings panel at the right side of the window: every parameter in its tab, with what it does and something to
//! change it with. It is a list of low strips, so that all of it can be scrolled to in the smallest window.

use crate::commands::Command;
use crate::config::{About, Config, Entry, Kind, Tab};
use crate::control::{Slide, field, read, slider, step, told};
use crate::keys::Key;
use crate::menu::Ground;
use crate::shape::{Control, Live, OneOf};
use crate::sheet::{Act, Sheet, Shows, shortened};
use crate::strips::{Look, Strip, Strips, height, place};
use crate::theme::Colour;
use crate::units::{measure, narrow};

/// The width of the panel in points. constant: the look of the panel, as of all measures below.
const WIDE: f32 = 612.0;
/// The room left and right of everything in it, in points.
const SIDE: f32 = 16.0; // constant: see `WIDE`
/// The width of the scroll bar in points.
const BAR: f32 = 4.0; // constant: see `WIDE`
/// The most letters a field takes. constant: more than the longest text a parameter may have.
const TYPED: usize = 1_100;
/// The colour of what is wrong.
const WRONG: Colour = Colour::hex(0xff_6a_5a); // constant: it must not be taken for the letters

/// What is typed at this moment, and for which parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typing {
    /// The parameter.
    pub name: &'static str,
    /// The text so far.
    pub text: String,
}

/// The panel while it is open.
#[derive(Debug, Clone)]
pub struct Panel {
    about: Vec<About>,
    /// The tab that is shown.
    pub tab: Tab,
    /// The first strip that is shown.
    first: usize,
    /// The field that is typed in.
    pub typing: Option<Typing>,
    /// The slider the mouse has hold of.
    pub held: Option<Slide>,
    /// The parameter whose new value was not taken, and what is allowed.
    pub refused: Option<(&'static str, String)>,
}

/// What the panel shows besides its own state.
pub struct Facts<'a> {
    /// What it stands in and is drawn with.
    pub ground: Ground,
    /// The parameters as they are now: those of the look are the selected terminal's.
    pub now: &'a Config,
    /// The parameters as they are without what was changed in Draken.
    pub start: &'a Config,
}

impl Panel {
    /// The panel as it opens.
    #[must_use]
    pub fn new() -> Self {
        Self {
            about: Config::about(),
            tab: Tab::Look,
            first: 0,
            typing: None,
            held: None,
            refused: None,
        }
    }

    /// What is known of a parameter.
    #[must_use]
    pub fn about(&self, name: &str) -> Option<&About> {
        self.about.iter().find(|one| one.name == name)
    }

    /// Goes to another tab.
    pub fn show(&mut self, tab: Tab) {
        self.tab = tab;
        (self.first, self.refused, self.typing) = (0, None, None);
    }

    /// Scrolls by so many strips; below zero is up.
    pub fn scroll(&mut self, by: isize, facts: &Facts<'_>) {
        let last = self.page(facts).last;
        self.first = self.first.min(last).saturating_add_signed(by).min(last);
    }

    /// Takes a key that scrolls or changes the tab.
    pub fn key(&mut self, key: &Key, facts: &Facts<'_>) {
        // constant: a key goes on by about one parameter, a page by four
        let (one, page) = (3, 12);
        match key {
            Key::Tab | Key::Right => self.show(self.tab.next()),
            Key::Left => {
                let before = Tab::ALL.iter().map(|(_, tab)| *tab);
                let before = before.take_while(|tab| *tab != self.tab).last();
                self.show(before.unwrap_or(Tab::Limits));
            }
            Key::Up => self.scroll(-one, facts),
            Key::Down => self.scroll(one, facts),
            Key::PageUp => self.scroll(-page, facts),
            Key::PageDown => self.scroll(page, facts),
            Key::Home => self.scroll(isize::MIN, facts),
            Key::End => self.scroll(isize::MAX, facts),
            Key::Char(_)
            | Key::Return
            | Key::Backspace
            | Key::Escape
            | Key::Insert
            | Key::Delete
            | Key::Function(_) => {}
        }
    }

    /// Adds typed text to the field; what is no letter is left out.
    pub fn type_text(&mut self, text: &str) {
        if let Some(typing) = &mut self.typing {
            let room = TYPED.saturating_sub(typing.text.len());
            let letters = text.chars().filter(|char| !char.is_control());
            // A letter has at most four bytes.
            typing.text.extend(letters.take(room / 4));
        }
    }

    /// The panel as a list of pieces.
    #[must_use]
    pub fn sheet(&self, facts: &Facts<'_>) -> Sheet {
        let page = self.page(facts);
        let mut sheet = Sheet::new(page.place, facts.ground.ink);
        let [left, top, wide, high] = page.place;
        let side = SIDE * facts.ground.scale;
        let mut y = top;
        for strip in &page.head {
            place(strip, [left + side, y], &mut sheet);
            y += strip.high;
        }
        let from = y;
        let first = self.first.min(page.last);
        let mut shown = 0;
        for strip in page.list.iter().skip(first) {
            if y + strip.high > top + high && shown > 0 {
                break;
            }
            place(strip, [left + side, y], &mut sheet);
            y += strip.high;
            shown += 1;
        }
        if page.last > 0 {
            let room = top + high - from;
            let all = measure(page.list.len());
            let bar = BAR * facts.ground.scale;
            let long = (room * measure(shown) / all).max(bar);
            let down = (room - long) * measure(first) / measure(page.last);
            let at = [left + wide - 2.0 * bar, from + down, bar, long];
            sheet.put(at, Shows::Fill(facts.ground.ink, 150));
        }
        sheet
    }

    /// Lays all of it out.
    fn page(&self, facts: &Facts<'_>) -> Page {
        let Ground {
            inside: [left, above, most_wide, most_high],
            strip: top,
            scale,
            ..
        } = facts.ground;
        let wide = (WIDE * scale).min(most_wide);
        let high = (above + most_high - top).max(1.0);
        let mut tabs = Strips::new(facts.ground, wide - 2.0 * SIDE * scale);
        self.tabs(&mut tabs);
        let mut head = tabs.done();
        let mut list = Strips::new(facts.ground, wide - 2.0 * SIDE * scale);
        let (now, start) = (facts.now.entries(), facts.start.entries());
        for (at, about) in self.about.iter().enumerate() {
            let (Some(now), Some(start)) = (now.get(at), start.get(at)) else {
                continue;
            };
            if about.tab == self.tab {
                self.parameter(&mut list, about, [now, start], facts.now);
            }
        }
        list.gap();
        list.button(
            "Open the settings file",
            Act::Command(Command::OpenSettings),
            Look::Plain,
        );
        let mut list = list.done();
        // In a low window the tabs scroll with the rest.
        if height(&head) > high / 3.0 {
            head.append(&mut list);
            list = std::mem::take(&mut head);
        }
        let room = high - height(&head);
        let mut last = list.len().saturating_sub(1);
        let mut below = list.last().map_or(0.0, |strip| strip.high);
        while let Some(before) = last.checked_sub(1).and_then(|before| list.get(before)) {
            below += before.high;
            if below > room {
                break;
            }
            last -= 1;
        }
        Page {
            place: [left + most_wide - wide, top, wide, high],
            head,
            list,
            last,
        }
    }

    fn tabs(&self, strips: &mut Strips) {
        for (name, tab) in Tab::ALL {
            let look = if *tab == self.tab {
                Look::Chosen
            } else {
                Look::Plain
            };
            strips.button(name, Act::Tab(*tab), look);
        }
        strips.button("Esc", Act::ClosePanel, Look::Plain);
    }

    /// One parameter: its name, what it does, what it is changed with, and what is wrong with a value.
    fn parameter(
        &self,
        strips: &mut Strips,
        about: &About,
        [now, start]: [&Entry; 2],
        config: &Config,
    ) {
        let ink = strips.ground.ink;
        let when = match about.live {
            Live::Yes => "",
            Live::NewTerminals => "  (for new terminals)",
            Live::No => "  (after a restart)",
        };
        strips.text(
            &format!("{}{when}", about.name.replace('_', " ")),
            Colour::WHITE,
        );
        strips.text(about.does, ink.toward(Colour::BLACK, 0.25));
        let Some(value) = read(&now.value) else {
            return;
        };
        strips.next();
        self.changes(strips, about, &value, config);
        if now.value != start.value {
            strips.button("reset", Act::Reset(about.name), Look::Plain);
        }
        if let Some((_, wants)) = self
            .refused
            .as_ref()
            .filter(|(name, _)| *name == about.name)
        {
            strips.text(&format!("Not taken. It must be {wants}"), WRONG);
        }
        strips.gap();
    }

    /// What a parameter is changed with.
    fn changes(&self, strips: &mut Strips, about: &About, value: &toml::Value, config: &Config) {
        let (name, control) = (about.name, &about.control);
        let pick = |is_now: bool| if is_now { Look::Chosen } else { Look::Plain };
        let set = |value: toml::Value| Act::Set(name, value);
        match control {
            Control::Switch => {
                let on = value.as_bool() == Some(true);
                strips.button(&told(name, control, value), set((!on).into()), pick(on));
            }
            Control::OneOf(_) if name == "monster" => {
                for (own, kind) in Kind::ALL {
                    let act = set((*own).into());
                    strips.face(*kind, Some(act), value.as_str() == Some(own));
                }
            }
            Control::OneOf(names) => {
                for own in names {
                    strips.button(own, set((*own).into()), pick(value.as_str() == Some(own)));
                }
            }
            Control::Several(_) => {
                for kind in &config.stack_monsters {
                    strips.face(*kind, None, false);
                }
                self.field(strips, about, value);
            }
            Control::Colour => {
                let colours = if name == "letters" {
                    &config.letter_colours
                } else {
                    &config.background_colours
                };
                for colour in colours {
                    let code = colour.code();
                    let chosen = value.as_str() == Some(&code);
                    strips.patch(*colour, Some(set(code.into())), chosen);
                }
                self.field(strips, about, value);
            }
            Control::Colours => {
                let colours = value.as_array().into_iter().flatten();
                for colour in colours.filter_map(|one| Colour::parse(one.as_str()?)) {
                    strips.patch(colour, None, false);
                }
                self.field(strips, about, value);
            }
            Control::Number { .. } | Control::Kept => {
                self.number(strips, about, value);
            }
            Control::Text => self.field(strips, about, value),
        }
    }

    /// A slider, or less and more, and the number itself to type in.
    fn number(&self, strips: &mut Strips, about: &About, value: &toml::Value) {
        let (name, control) = (about.name, &about.control);
        if let Some((range, share)) = slider(name, control, value) {
            strips.track(narrow(share), |track| Slide { name, track, range });
            self.field(strips, about, value);
            return;
        }
        for (sign, up) in [("−", false), ("+", true)] {
            if up {
                self.field(strips, about, value);
            }
            if let Some(next) = step(name, control, value, up) {
                strips.button(sign, Act::Set(name, next), Look::Plain);
            }
        }
    }

    /// The value as text, which a click lets the operator type in.
    fn field(&self, strips: &mut Strips, about: &About, value: &toml::Value) {
        let typing = self.typing.as_ref().filter(|one| one.name == about.name);
        let most = strips.letters();
        let Some(typing) = typing else {
            let text = shortened(told(about.name, &about.control, value), most);
            strips.button(&text, Act::Edit(about.name), Look::Field);
            return;
        };
        // The end of it is where it is typed.
        let long = typing.text.chars().count() + 1;
        let shown = typing.text.chars().skip(long.saturating_sub(most));
        let text: String = shown.chain(['▏']).collect();
        strips.button(&text, Act::Edit(about.name), Look::Chosen);
    }

    /// What stands in the field of a parameter when it is clicked.
    #[must_use]
    pub fn begin_typing(&mut self, name: &'static str, now: &Config) -> Option<()> {
        let entry = now.entries().into_iter().find(|one| one.name == name)?;
        let text = field(&self.about(name)?.control, &read(&entry.value)?);
        self.typing = Some(Typing { name, text });
        Some(())
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

/// All of it, laid out.
struct Page {
    /// Left, top, width and height in pixels.
    place: [f32; 4],
    /// What stays on top.
    head: Vec<Strip>,
    /// What is scrolled.
    list: Vec<Strip>,
    /// The first strip when it is scrolled to the end.
    last: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(config: &Config, [width, height]: [f32; 2]) -> Facts<'_> {
        Facts {
            ground: Ground {
                inside: [0.0, 0.0, width, height],
                strip: 28.0,
                scale: 1.0,
                cell: [8.0, 16.0],
                ink: Colour::hex(0x4f_d8_ff),
            },
            now: config,
            start: config,
        }
    }

    /// Which parameter a click changes, if it changes one.
    fn changed(act: &Act) -> Option<&'static str> {
        if let Act::Slide(slide) = act {
            return Some(slide.name);
        }
        if let Act::Set(name, _) | Act::Edit(name) = act {
            return Some(name);
        }
        None
    }

    /// Everything that can be clicked in a tab, by scrolling through it strip by strip.
    fn clickable(panel: &mut Panel, facts: &Facts<'_>) -> Vec<Act> {
        let mut found: Vec<Act> = Vec::new();
        panel.scroll(isize::MIN, facts);
        for _ in 0..500 {
            let sheet = panel.sheet(facts);
            for (piece, act) in sheet
                .pieces
                .iter()
                .filter_map(|one| Some((one, one.act.as_ref()?)))
            {
                let [x, y, wide, high] = piece.place;
                let middle = [x + wide / 2.0, y + high / 2.0];
                assert_eq!(sheet.at(middle), Some(act));
                assert!(
                    middle[1] < facts.ground.inside[3],
                    "{act:?} is out of reach"
                );
                if !found.contains(act) {
                    found.push(act.clone());
                }
            }
            panel.scroll(1, facts);
        }
        found
    }

    #[test]
    fn every_parameter_stands_in_one_tab_with_something_to_change_it() {
        let config = Config::default();
        for window in [[240.0, 120.0], [1_000.0, 700.0]] {
            let facts = facts(&config, window);
            let mut panel = Panel::new();
            let mut names: Vec<&str> = Vec::new();
            for (_, tab) in Tab::ALL {
                panel.show(*tab);
                let acts = clickable(&mut panel, &facts);
                for (_, other) in Tab::ALL {
                    assert!(acts.contains(&Act::Tab(*other)), "{window:?} {other:?}");
                }
                assert!(acts.contains(&Act::ClosePanel));
                assert!(acts.contains(&Act::Command(Command::OpenSettings)));
                let mut own: Vec<&str> = acts.iter().filter_map(changed).collect();
                own.sort_unstable();
                own.dedup();
                names.extend(own);
            }
            names.sort_unstable();
            let mut all = Config::NAMES.to_vec();
            all.sort_unstable();
            assert_eq!(names, all, "{window:?}");
        }
    }

    #[test]
    fn every_parameter_is_explained() {
        for about in Config::about() {
            assert!(
                about.does.len() > 10 && about.does.ends_with('.'),
                "{}",
                about.name
            );
        }
    }
}
