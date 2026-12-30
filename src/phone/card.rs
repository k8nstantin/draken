//! What a card of the drum on a phone says of a terminal: its name, its state, and the last lines of its screen.

use serde::Serialize;

use crate::phone::ask::Ask;
use crate::screen::{Screen, Style};
use crate::stack::Number;

/// The most letters of a name. constant: more has no room beside the state.
const NAME: usize = 40;
/// The most letters of a line on a card. constant: three rows of a phone.
const LINE: usize = 120;
/// So many lines of the screen stand on a card. constant: as in the sample.
const LINES: usize = 8;
/// So many frame signs in a row are a rule, which ends the box that an agent types into. constant: no word has them.
const RULE: usize = 20;

/// How a terminal stands, in the order in which one split speaks for all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Its agent needs the operator.
    Asks,
    /// Something failed in it.
    Failed,
    /// It works.
    Working,
    /// Its program ended.
    Ended,
    /// Its agent finished its turn.
    Done,
    /// It waits for a command.
    Quiet,
}

/// What stands in a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// A shell at its prompt.
    Shell,
    /// An agent.
    Agent,
    /// Another program.
    Program,
}

/// One split of a terminal, or the terminal itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    /// Its number.
    pub id: Number,
    /// Its name.
    pub name: String,
    /// How it stands.
    pub state: State,
    /// Since when, in milliseconds since Draken began.
    pub since_ms: u64,
    /// Whether it is out of sight on the Mac.
    #[serde(rename = "virtual")]
    pub is_virtual: bool,
    /// What stands in it.
    pub what: What,
    /// Whether that has the other screen, as a pager has it.
    #[serde(rename = "whole")]
    pub is_whole: bool,
    /// What it asks, when that has choices.
    pub ask: Option<Ask>,
}

/// One terminal with its splits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    /// The number of its main terminal.
    pub id: Number,
    /// Its name.
    pub name: String,
    /// The main terminal and its splits.
    pub parts: Vec<Part>,
    /// The last thing that was said in the one that speaks for all.
    pub said: String,
    /// The last lines of its screen.
    pub last: Vec<String>,
}

/// The split that speaks for all: the first by its state, and of two alike the one that has been so for longer.
#[must_use]
pub fn speaks(parts: &[Part]) -> Option<&Part> {
    parts.iter().min_by_key(|part| (part.state, part.since_ms))
}

/// The name of a terminal: its title without the signs an agent puts before it, or the last part of its folder, or
/// its number.
#[must_use]
pub fn name(title: Option<&str>, folder: Option<&str>, number: Number) -> String {
    let title = title.map(|title| title.trim_start_matches(|sign: char| !sign.is_alphanumeric()));
    let folder = folder.and_then(|folder| folder.rsplit('/').find(|part| !part.is_empty()));
    let named = title.map(str::trim).filter(|title| !title.is_empty());
    named
        .or(folder)
        .map_or_else(|| format!("terminal {number}"), |name| cut(name, NAME))
}

/// So many letters of a text at most. A longer one ends with a sign that it goes on.
pub(super) fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    text.chars()
        .take(most.saturating_sub(1))
        .chain(['…'])
        .collect()
}

/// The rows of a screen as plain text, without the blanks at their ends.
#[must_use]
pub fn rows(screen: &Screen) -> Vec<String> {
    let row = |cells: &[crate::screen::Cell]| {
        let seen = cells.iter().filter(|cell| !cell.style.has(Style::SPACER));
        let letters = seen.map(|cell| {
            if cell.style.has(Style::HIDDEN) || cell.char.is_control() {
                ' '
            } else {
                cell.char
            }
        });
        letters.collect::<String>().trim_end().to_owned()
    };
    screen.lines().map(row).collect()
}

/// Whether a letter belongs to a frame.
pub(super) const fn is_frame(letter: char) -> bool {
    matches!(letter, '\u{2500}'..='\u{259f}')
}

/// Whether a row is a rule: a long run of frame signs, and hardly anything else.
pub(super) fn is_rule(row: &str) -> bool {
    row.chars().filter(|letter| is_frame(*letter)).count() >= RULE
        && row
            .chars()
            .filter(|letter| letter.is_alphanumeric())
            .count()
            <= RULE
}

/// The rows above the box that an agent types into. The box begins with the last but one rule, when the cursor stands
/// under that; without one it is all of them.
#[must_use]
pub fn above_box(rows: &[String], cursor: Option<usize>) -> &[String] {
    let mut rules = rows
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, row)| is_rule(row));
    let top = rules.nth(1).map(|(place, _)| place);
    let is_in = |top: &usize| cursor.is_some_and(|cursor| cursor > *top);
    top.filter(is_in)
        .and_then(|top| rows.get(..top))
        .unwrap_or(rows)
}

/// What a card says of a screen: the last thing that was said, which is the last row that begins with a mark or else
/// the last row at all, and the last rows besides that one. Blank rows and frames are left out.
#[must_use]
pub fn says(rows: &[String]) -> (String, Vec<String>) {
    let has_words = |row: &&String| row.chars().any(char::is_alphanumeric);
    let told: Vec<&String> = rows.iter().filter(has_words).collect();
    let is_marked = |row: &&&String| {
        let first = row.trim_start().chars().next();
        first.is_some_and(|sign| matches!(sign, '●' | '⏺' | '•' | '*'))
    };
    let marked = told.iter().rposition(|row| is_marked(&row));
    let Some(place) = marked.or_else(|| told.len().checked_sub(1)) else {
        return (String::new(), Vec::new());
    };
    let said = told.get(place).map_or("", |row| row.as_str());
    let said = said.trim_start_matches(|sign: char| !sign.is_alphanumeric());
    let others = told.iter().enumerate().filter(|(at, _)| *at != place);
    let others: Vec<String> = others.map(|(_, row)| cut(row, LINE)).collect();
    let first = others.len().saturating_sub(LINES);
    let last = others.into_iter().skip(first).collect();
    (cut(said, LINE), last)
}

/// What a card says of a screen with a question: its words, and the last rows above it.
#[must_use]
pub fn says_of(ask: &Ask, rows: &[String]) -> (String, Vec<String>) {
    let above = rows.get(..ask.row).unwrap_or(rows);
    let has_words = |row: &&String| row.chars().any(char::is_alphanumeric);
    let told: Vec<&String> = above.iter().filter(has_words).collect();
    let first = told.len().saturating_sub(LINES);
    let last = told.into_iter().skip(first).map(|row| cut(row, LINE));
    (ask.question.text.clone(), last.collect())
}

#[cfg(test)]
mod tests {
    use super::{Part, State, What, above_box, cut, name, says, says_of, speaks};
    use crate::phone::ask::read;

    fn rows(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn a_name_is_the_title_or_the_folder_or_the_number() {
        assert_eq!(name(Some("✳ Fix the search"), None, 3), "Fix the search");
        assert_eq!(name(Some("⠂ "), Some("/a/shop/"), 3), "shop");
        assert_eq!(name(None, Some("/"), 3), "terminal 3");
        assert_eq!(name(None, None, 12), "terminal 12");
        assert_eq!(name(Some(&"x".repeat(41)), None, 1), "x".repeat(39) + "…");
        assert_eq!(cut("four", 4), "four");
    }

    #[test]
    fn the_split_that_asks_speaks_for_all_and_the_longest_waiting_first() {
        let part = |id, state, since_ms| Part {
            id,
            name: String::new(),
            state,
            since_ms,
            is_virtual: false,
            what: What::Agent,
            is_whole: false,
            ask: None,
        };
        let id = |parts: &[Part]| speaks(parts).map(|part| part.id);
        assert_eq!(id(&[]), None);
        assert_eq!(
            id(&[part(1, State::Working, 0), part(2, State::Asks, 9)]),
            Some(2)
        );
        assert_eq!(
            id(&[part(1, State::Asks, 9), part(2, State::Asks, 4)]),
            Some(2)
        );
        let order = [
            State::Asks,
            State::Failed,
            State::Working,
            State::Ended,
            State::Done,
            State::Quiet,
        ];
        assert!(order.is_sorted());
    }

    #[test]
    fn a_card_says_the_last_marked_row_and_the_rows_around_it() {
        let screen =
            rows("$ go\n● I read it.\n\n  edit a.rs\n● All good now.\n  22 passed\n────\n");
        let (said, last) = says(&screen);
        assert_eq!(said, "All good now.");
        assert_eq!(last, ["$ go", "● I read it.", "  edit a.rs", "  22 passed"]);
        let many: Vec<String> = (0..20).map(|line| format!("line {line}")).collect();
        let (said, last) = says(&many);
        assert_eq!((said.as_str(), last.len()), ("line 19", 8));
        assert_eq!(last.first().map(String::as_str), Some("line 11"));
        assert_eq!(says(&rows("\n  \n")), (String::new(), Vec::new()));
    }

    #[test]
    fn a_card_that_asks_says_the_question_and_what_stands_above_it() {
        let screen = rows("● I read it.\n\n  edit a.rs\n\nKeep it?\n❯ 1. Yes\n  2. No");
        let (said, last) = says_of(&read(&screen).unwrap(), &screen);
        assert_eq!(said, "Keep it?");
        assert_eq!(last, ["● I read it.", "  edit a.rs"]);
    }

    #[test]
    fn the_box_an_agent_types_into_is_left_out_when_the_cursor_is_in_it() {
        let rule = "─".repeat(30);
        let screen = rows(&format!(
            "● Done.\n{rule}\n> type here\n{rule}\n  a line of help"
        ));
        assert_eq!(above_box(&screen, Some(2)).len(), 1);
        assert_eq!(above_box(&screen, Some(0)).len(), 5);
        assert_eq!(above_box(&screen, None).len(), 5);
        let framed = rows(&format!("● Done.\n╭{rule}╮\n│ > type here │\n╰{rule}╯"));
        assert_eq!(above_box(&framed, Some(2)).len(), 1);
        let one = rows(&format!("above\n{rule}\nbelow"));
        assert_eq!(above_box(&one, Some(2)).len(), 3);
    }
}
