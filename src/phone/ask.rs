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
    /// The first and the last row of each choice.
    pub lines: Vec<[usize; 2]>,
    /// The row it begins with.
    #[serde(skip)]
    pub row: usize,
    /// Whether its mark is one that only agents draw.
    #[serde(skip)]
    pub has_own_mark: bool,
}

/// A row that begins a choice.
struct Item<'a> {
    /// The column its number stands in.
    column: usize,
    number: usize,
    text: &'a str,
    /// The mark before it, when it has one.
    mark: Option<char>,
}

/// The marks that only agents draw. The others stand in many a text.
const OWN: [char; 2] = ['❯', '›'];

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
    let mark = text.chars().next();
    let mark = mark.filter(|sign| OWN.contains(sign) || matches!(sign, '>' | '*'));
    if let Some(rest) = mark.and_then(|sign| text.strip_prefix(sign)) {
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
        mark,
    })
}

/// A choice as it was read: its words, its rows, and its mark.
struct Choice {
    words: String,
    lines: [usize; 2],
    mark: Option<char>,
}

/// The last question of a screen: the last rows that count 1, 2, 3 without a gap, one of them marked, and the words
/// right above them. Above the line that the operator types into there is none.
#[must_use]
pub fn read(rows: &[String]) -> Option<Ask> {
    let choices = choices(rows)?;
    let (at, mark) = choices
        .iter()
        .enumerate()
        .find_map(|(place, choice)| Some((place + 1, choice.mark?)))?;
    let (first, last) = (choices.first()?.lines[0], choices.last()?.lines[1]);
    let is_typed = |row: &String| inside(row).1.starts_with(['❯', '›', '>']);
    if rows.iter().skip(last + 1).any(is_typed) {
        return None;
    }
    let (row, text) = question(rows.get(..first)?);
    if text.is_empty() {
        return None;
    }
    let lines = choices.iter().map(|choice| choice.lines).collect();
    let choices = choices.into_iter().map(|choice| choice.words).collect();
    Some(Ask {
        question: Question { text, choices },
        at,
        lines,
        row,
        has_own_mark: OWN.contains(&mark),
    })
}

/// The last rows that count down to 1 without a gap, the first choice first.
fn choices(rows: &[String]) -> Option<Vec<Choice>> {
    let last = rows.iter().rposition(|row| item(row).is_some())?;
    let count = item(rows.get(last)?)?.number;
    if !(2..=CHOICES).contains(&count) {
        return None;
    }
    let mut choices: Vec<Choice> = Vec::with_capacity(count);
    let mut first = last;
    // What stands further in, below a choice, goes on with it.
    let mut more = below(rows, last);
    for (place, row) in rows.iter().enumerate().take(last + 1).rev() {
        let wanted = count - choices.len();
        match item(row) {
            Some(item) if item.number == wanted => {
                let end = more.first().map_or(place, |(end, _)| *end);
                let after = more.drain(..).rev().map(|(_, words)| words);
                let words: Vec<&str> = std::iter::once(item.text).chain(after).collect();
                choices.push(Choice {
                    words: cut(&words.join(" "), CHOICE),
                    lines: [place, end],
                    mark: item.mark,
                });
                first = place;
            }
            _ if inside(row).1.is_empty() => {}
            _ if inside(row).0 > item(rows.get(first)?)?.column => {
                more.push((place, inside(row).1));
            }
            _ => return None,
        }
        if choices.len() == count {
            break;
        }
    }
    choices.reverse();
    Some(choices).filter(|choices| choices.len() == count)
}

/// The rows right below the last choice that go on with it, the last one first.
fn below(rows: &[String], last: usize) -> Vec<(usize, &str)> {
    let column = rows.get(last).and_then(|row| item(row));
    let column = column.map_or(0, |item| item.column);
    let after = rows.iter().enumerate().skip(last + 1);
    let after = after.map(|(place, row)| (place, inside(row)));
    let goes_on = after.take_while(|(_, (at, text))| !text.is_empty() && *at > column);
    let mut words: Vec<(usize, &str)> = goes_on.map(|(place, (_, text))| (place, text)).collect();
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

    /// As it stood on the phone on 2027-01-02, with other names.
    const PERMISSION: &str = "● Bash(cargo test)\n  ⎿  Running…\n\n────────────────────────\n Bash command\n\n   cargo test --all\n   Run the tests\n\n Do you want to proceed?\n ❯ 1. Yes\n   2. Yes, and don't ask again for:\n      cargo test\n   3. Yes, and switch to auto mode\n   4. No\n\n Esc to cancel · Tab to amend";

    #[test]
    fn a_permission_with_four_choices_has_the_rows_of_each() {
        let ask = read(&rows(PERMISSION)).unwrap();
        assert_eq!(ask.question.text, "Do you want to proceed?");
        let wanted = [
            "Yes",
            "Yes, and don't ask again for: cargo test",
            "Yes, and switch to auto mode",
            "No",
        ];
        assert_eq!(ask.question.choices, wanted);
        assert_eq!(ask.lines, [[10, 10], [11, 12], [13, 13], [14, 14]]);
        assert_eq!((ask.at, ask.has_own_mark), (1, true));
    }

    #[test]
    fn rows_that_go_on_below_the_last_choice_are_its_own() {
        let ask = read(&rows(
            "Which?\n> 1. one\n\n  2. two\n     and more\n\nEnter",
        ))
        .unwrap();
        assert_eq!(ask.lines, [[1, 1], [3, 4]]);
        assert!(!ask.has_own_mark);
    }

    #[test]
    fn a_list_above_the_line_to_type_in_is_no_question() {
        for line in ["❯ ", "> and then", "│ › │"] {
            let screen = format!("Shall I?\n❯ 1. Yes\n  2. No\n\n{line}\n  ? for shortcuts");
            assert_eq!(asks(&screen), None, "{line}");
        }
    }

    #[test]
    fn the_phone_gets_it_as_its_page_reads_it() {
        let ask = read(&rows("Go?\n❯ 1. Yes\n  2. No,\n     later")).unwrap();
        let wanted = r#"{"text":"Go?","choices":["Yes","No, later"],"at":1,"lines":[[1,1],[2,3]]}"#;
        assert_eq!(serde_json::to_string(&ask).unwrap(), wanted);
    }
}
