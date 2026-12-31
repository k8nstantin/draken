//! The rows of a screen as plain text, and which of them are only the frames that a program draws.

use crate::screen::{Screen, Style};

/// So many frame signs in a row are a rule, which ends the box that an agent types into. constant: no word has them.
const RULE: usize = 20;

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

#[cfg(test)]
mod tests {
    use super::{above_box, cut};

    fn rows(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn a_text_of_just_so_many_letters_is_whole() {
        assert_eq!(cut("four", 4), "four");
        assert_eq!(cut("fours", 4), "fou…");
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
