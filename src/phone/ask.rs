//! The question that an agent asks on its screen, read from the rows: its words, its choices, and which one is chosen.

use serde::{Deserialize, Serialize};

use crate::phone::plain::{cut, is_frame, is_rule};

/// The most choices that are read. constant: a choice is answered with one figure.
const CHOICES: usize = 9;
/// The most letters of a choice. constant: three rows of a phone.
const CHOICE: usize = 120;
/// The most letters of a question. constant: the spec of issue 41.
const QUESTION: usize = 300;
/// So many rows above the choices are the question at most. constant: more is what was said before it.
const ROWS: usize = 3;

/// What is asked. Two are the same when their words and their choices are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// Its words.
    pub text: String,
    /// Its choices, the first one is number 1.
    pub choices: Vec<String>,
}

/// A question as it stands on a screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ask {
    /// What is asked.
    #[serde(flatten)]
    pub question: Question,
    /// The number of the choice that the mark stands at.
    pub at: usize,
    /// The row it begins with.
    #[serde(skip)]
    pub row: usize,
}

/// A row that begins a choice.
struct Item<'a> {
    /// The column its number stands in.
    column: usize,
    number: usize,
    text: &'a str,
    is_marked: bool,
}

/// A row without the blanks and the frame around it, and the column in which it begins.
fn inside(row: &str) -> (usize, &str) {
    let is_around = |letter: char| letter.is_whitespace() || is_frame(letter) || letter == '|';
    let text = row.trim_start_matches(is_around);
    let column = row.chars().count() - text.chars().count();
    (column, text.trim_end_matches(is_around))
}

/// Reads "❯ 2. Yes, and do not ask again" and its like.
fn item(row: &str) -> Option<Item<'_>> {
    let (mut column, mut text) = inside(row);
    let unmarked = text.strip_prefix(['❯', '›', '>', '*']);
    if let Some(rest) = unmarked {
        text = rest.trim_start();
        column += 1 + rest.chars().count() - text.chars().count();
    }
    let digits = text.find(|letter: char| !letter.is_ascii_digit())?;
    let (number, rest) = text.split_at(digits);
    let text = rest.strip_prefix(['.', ')'])?;
    let is_apart = text.starts_with(char::is_whitespace);
    Some(Item {
        column,
        number: number.parse().ok()?, // safe-because: what is no number begins no choice
        text: Some(text.trim()).filter(|text| is_apart && !text.is_empty())?,
        is_marked: unmarked.is_some(),
    })
}

/// The last question of a screen: the last rows that count 1, 2, 3 without a gap, one of them marked, and the words
/// right above them.
#[must_use]
pub fn read(rows: &[String]) -> Option<Ask> {
    let last = rows.iter().rposition(|row| item(row).is_some())?;
    let count = item(rows.get(last)?)?.number;
    if !(2..=CHOICES).contains(&count) {
        return None;
    }
    let mut choices = Vec::new();
    let (mut at, mut first) = (None, last);
    // What stands further in, below a choice, goes on with it.
    let mut more = below(rows, last);
    for (place, row) in rows.iter().enumerate().take(last + 1).rev() {
        let wanted = count - choices.len();
        match item(row) {
            Some(item) if item.number == wanted => {
                let words = std::iter::once(item.text).chain(more.drain(..).rev());
                let words: Vec<&str> = words.collect();
                choices.push(cut(&words.join(" "), CHOICE));
                if item.is_marked {
                    at = Some(wanted);
                }
                first = place;
            }
            _ if inside(row).1.is_empty() => {}
            _ if inside(row).0 > item(rows.get(first)?)?.column => more.push(inside(row).1),
            _ => return None,
        }
        if choices.len() == count {
            break;
        }
    }
    choices.reverse();
    let (row, text) = question(rows.get(..first)?);
    let is_whole = choices.len() == count && !text.is_empty();
    let question = Question { text, choices };
    at.filter(|_| is_whole).map(|at| Ask { question, at, row })
}

/// The rows right below the last choice that go on with it, the last one first.
fn below(rows: &[String], last: usize) -> Vec<&str> {
    let column = rows.get(last).and_then(|row| item(row));
    let column = column.map_or(0, |item| item.column);
    let after = rows.iter().skip(last + 1).map(|row| inside(row));
    let goes_on = after.take_while(|(at, text)| !text.is_empty() && *at > column);
    let mut words: Vec<&str> = goes_on.map(|(_, text)| text).collect();
    words.reverse();
    words
}

/// The words at the end of these rows, and the row in which they begin.
fn question(above: &[String]) -> (usize, String) {
    let is_blank = |row: &String| inside(row).1.is_empty();
    let end = above.iter().rposition(|row| !is_blank(row));
    let end = end.map_or(0, |last| last + 1);
    let has_words = |row: &&String| !is_blank(row) && !is_rule(row);
    let rows = above.iter().take(end).rev().take_while(has_words);
    let mut words: Vec<&str> = rows.take(ROWS).map(|row| inside(row).1).collect();
    words.reverse();
    (end - words.len(), cut(&words.join(" "), QUESTION))
}

#[cfg(test)]
mod tests {
    use super::{Ask, read};

    fn rows(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    fn asks(text: &str) -> Option<(String, Vec<String>, usize)> {
        let Ask { question, at, .. } = read(&rows(text))?;
        Some((question.text, question.choices, at))
    }

    #[test]
    fn two_choices_in_a_frame() {
        let screen = "● Update(src/a.rs)\n\n╭──────────────────────────╮\n│ Shall I keep it?         │\n│                          │\n│ ❯ 1. Yes                 │\n│   2. No, make it smaller │\n╰──────────────────────────╯\n  Esc to cancel";
        let (text, choices, at) = asks(screen).unwrap();
        assert_eq!((text.as_str(), at), ("Shall I keep it?", 1));
        assert_eq!(choices, ["Yes", "No, make it smaller"]);
        assert_eq!(read(&rows(screen)).unwrap().row, 3);
    }

    #[test]
    fn three_choices_with_the_mark_at_the_third() {
        let screen =
            "Allow this command?\n  cargo test\n\n  1) Yes\n  2) Yes, always\n› 3) No (esc)\n";
        let (text, choices, at) = asks(screen).unwrap();
        assert_eq!((text.as_str(), at), ("Allow this command? cargo test", 3));
        assert_eq!(choices, ["Yes", "Yes, always", "No (esc)"]);
    }

    #[test]
    fn four_choices_and_some_go_on_in_the_next_row() {
        let screen = "Which one?\n> 1. The new price,\n     and say so\n  2. The old price\n     as it was\n     on the day\n\n  3. Both\n  4. None of\n     them\n\nEnter to choose";
        let (_, choices, at) = asks(screen).unwrap();
        let wanted = [
            "The new price, and say so",
            "The old price as it was on the day",
            "Both",
            "None of them",
        ];
        assert_eq!(
            (choices.as_slice(), at),
            (&wanted.map(str::to_owned)[..], 1)
        );
    }

    #[test]
    fn nine_choices_are_read_and_ten_are_too_many() {
        let list = |count: usize| {
            let rows =
                (1..=count).map(|n| format!("{} {n}. choice {n}", if n == 2 { '*' } else { ' ' }));
            format!("Which?\n{}", rows.collect::<Vec<_>>().join("\n"))
        };
        let (_, choices, at) = asks(&list(9)).unwrap();
        assert_eq!((choices.len(), at), (9, 2));
        assert_eq!(asks(&list(10)), None);
    }

    #[test]
    fn the_last_list_counts_and_not_the_one_in_the_text_above() {
        let screen = "● I did this:\n  1. read it\n  2. ran it\n  3. fixed it\n\nMay I commit?\n❯ 1. Yes\n  2. No";
        let (text, choices, _) = asks(screen).unwrap();
        assert_eq!((text.as_str(), choices.len()), ("May I commit?", 2));
    }

    #[test]
    fn what_is_no_question_is_none() {
        for screen in [
            "",
            "● I did this:\n  1. read it\n  2. ran it\n\nWhat next?\n> ",
            "Which?\n❯ 2. two\n  3. three",
            "Which?\n❯ 1. one",
            "Which?\n❯ 1. one\n  3. three",
            "❯ 1. one\n  2. two",
            "Which?\n❯ 1. one\nand then\n  2. two",
            "It is version ❯ 1.2 now\nand 2.0 soon",
        ] {
            assert_eq!(asks(screen), None, "{screen}");
        }
    }

    #[test]
    fn a_narrow_screen_with_wrapped_words() {
        let screen = "May I delete\ndocs/old_start.md\nand its links?\n❯ 1. Yes, and all\n     of its links\n  2. No";
        let (text, choices, _) = asks(screen).unwrap();
        assert_eq!(text, "May I delete docs/old_start.md and its links?");
        assert_eq!(choices, ["Yes, and all of its links", "No"]);
    }

    #[test]
    fn long_words_are_cut_and_the_mark_makes_no_other_question() {
        let long = format!("{}\n❯ 1. {}\n  2. No", "q".repeat(400), "c".repeat(200));
        let first = read(&rows(&long)).unwrap();
        assert_eq!(first.question.text.chars().count(), 300);
        assert_eq!(first.question.choices[0].chars().count(), 120);
        let moved = long.replace("❯ 1", "  1").replace("  2", "❯ 2");
        let second = read(&rows(&moved)).unwrap();
        assert_eq!((second.at, second.question), (2, first.question));
    }
}
