//! What a phone does in the terminals: typing, answers, the size it holds one at, a new terminal, and its screen.

use std::time::Duration;

use draken::frame::{Paint, Quad};
use draken::keys::{Key, Mods};
use draken::mouse::Asked;
use draken::outside::{AirNews, Scroll, ShellEvent};
use draken::phone::ask::Question;
use draken::phone::card::{Part, State, What};
use draken::phone::does::{Does, PhoneKey, Said, With};
use draken::phone::rows::Shown;
use draken::phone::told::Told;

use super::support::several::Several;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
const MOMENT: Duration = Duration::from_millis(10); // constant: less than any pause of the phone
/// A question as an agent asks it, with the mark at the first choice.
const ASKS: [&str; 5] = [
    "● I read the file.",
    "",
    "Keep the change?",
    "❯ 1. Yes",
    "  2. No",
];

/// Draken with a phone that is in.
fn with_phone(settings: &str) -> Several {
    let mut several = Several::new(settings);
    let news = [
        AirNews::Kept {
            phones: vec![(1, "My phone".to_owned()), (2, "My tablet".to_owned())],
            is_on: true,
        },
        AirNews::In(1),
    ];
    several.world.state.lock().unwrap().kept.extend(news);
    // The talk that has nothing kept has ended: the next order starts one that is there.
    several.right_click([100.0, 30.0]);
    several.choose(&draken::sheet::Act::Command(
        draken::commands::Command::ControlRemotely,
    ));
    several.press(Key::Escape, "\u{1b}", Mods::NONE);
    several.pass(SECOND);
    several.sent();
    several
}

/// The phone wants something, and a moment passes.
fn does(several: &mut Several, does: Does) {
    one_does(several, 1, does);
}

/// The phone or the tablet wants something, and a moment passes.
fn one_does(several: &mut Several, who: u32, does: Does) {
    let news = AirNews::Does(who, does);
    several.world.air().lock().unwrap().news.push_back(news);
    several.pass(MOMENT);
}

fn types(id: u8, text: &str) -> Does {
    Does::Type {
        id,
        text: Told(text.to_owned()),
    }
}

fn answers(id: u8, text: &str, with: With) -> Does {
    let asked = Question {
        text: text.to_owned(),
        choices: vec!["Yes".to_owned(), "No".to_owned()],
    };
    Does::Answer { id, asked, with }
}

fn words(text: &str) -> With {
    With::Words(Told(text.to_owned()))
}

/// What the phone was told since this was last asked.
fn said(several: &Several) -> Vec<Said> {
    let said = all_said(several).into_iter();
    said.filter_map(|(who, said)| (who == 1).then_some(said))
        .collect()
}

/// What each of them was told since this was last asked.
fn all_said(several: &Several) -> Vec<(u32, Said)> {
    std::mem::take(&mut several.world.air().lock().unwrap().said)
}

/// The tablet comes in, too.
fn tablet_comes(several: &mut Several) {
    let news = AirNews::In(2);
    several.world.air().lock().unwrap().news.push_back(news);
    several.pass(MOMENT);
}

/// The screen that one of them was shown last.
fn last_screen(several: &Several, who: u32) -> Option<Shown> {
    let air = several.world.air();
    let air = air.lock().unwrap();
    let mut of_one = air.screens.iter().rev().filter(|(whose, _)| *whose == who);
    of_one.next().and_then(|(_, screen)| screen.clone())
}

/// An agent in a terminal gives a mark.
fn marks(several: &mut Several, id: u8, word: &str) {
    let front = several.front();
    let token = several.desk(front).terminal(id).unwrap().token.clone();
    let title = ShellEvent::Title(format!("draken:{token}:{word}"));
    let shell = several.shell(usize::from(id) - 1);
    shell.lock().unwrap().events.push_back(title);
    several.pass(MOMENT);
}

/// The first terminal asks, with the mark at this choice.
fn asks(several: &mut Several, at: usize) {
    let mut lines = ASKS;
    if at == 2 {
        (lines[3], lines[4]) = ("  1. Yes", "❯ 2. No");
    }
    several.show(0, &lines);
}

fn size(several: &Several, index: usize) -> [usize; 2] {
    let size = several.shell(index).lock().unwrap().size.unwrap();
    [size.columns, size.rows]
}

#[test]
fn a_line_is_typed_as_a_whole_and_return_follows_as_a_message_of_its_own() {
    let mut several = with_phone("");
    several.shell(0).lock().unwrap().screen.scrolled_back = 3;
    several.shell(0).lock().unwrap().output = true;
    several.pass(SECOND);
    does(&mut several, types(1, "cargo test"));
    assert_eq!(several.sent(), ["cargo test"]);
    assert_eq!(several.shell(0).lock().unwrap().scrolled, [Scroll::Bottom]);
    several.pass(Duration::from_millis(60));
    assert_eq!(several.sent(), ["\r"]);
    let front = several.front();
    assert!(several.desk(front).terminal(1).unwrap().used);
    // An empty line is Return alone, and what follows a line waits for its Return.
    does(&mut several, types(1, ""));
    assert_eq!(several.sent(), ["\r"]);
    does(&mut several, types(1, "one"));
    does(&mut several, types(1, "two"));
    assert_eq!(several.sent(), ["one"]);
    several.pass(SECOND);
    assert_eq!(several.sent(), ["\rtwo\r"]);
    assert_eq!(said(&several), []);
}

#[test]
fn long_lines_go_as_a_paste_to_who_asked_for_that() {
    let mut several = with_phone("");
    let long = "a".repeat(201);
    does(&mut several, types(1, &long));
    assert_eq!(several.sent(), [long.as_str()]);
    several.shell(0).lock().unwrap().screen.modes.wrapped_paste = true;
    several.shell(0).lock().unwrap().output = true;
    several.pass(SECOND);
    several.sent();
    does(&mut several, types(1, &long));
    assert_eq!(several.sent(), [format!("\x1b[200~{long}\x1b[201~")]);
    several.pass(SECOND);
    several.sent();
    does(&mut several, types(1, "short"));
    assert_eq!(several.sent(), ["short"]);
}

#[test]
fn keys_follow_what_the_program_asked_of_the_keyboard() {
    let mut several = with_phone("");
    let up = Does::Key {
        id: 1,
        key: PhoneKey::Up,
    };
    does(&mut several, up.clone());
    assert_eq!(several.sent(), ["\x1b[A"]);
    let shell = several.shell(0);
    let mut puppet = shell.lock().unwrap();
    puppet.screen.modes.keys.application_cursor = true;
    puppet.output = true;
    drop(puppet);
    several.pass(SECOND);
    does(&mut several, up);
    assert_eq!(several.sent(), ["\x1bOA"]);
}

#[test]
fn a_card_that_asks_has_its_question_and_choices() {
    let mut several = with_phone("");
    marks(&mut several, 1, "needs-you");
    asks(&mut several, 1);
    let air = several.world.air();
    let card = air.lock().unwrap().shown.last().unwrap().cards[0].clone();
    assert_eq!(card.said, "Keep the change?");
    assert_eq!(card.last, ["● I read the file."]);
    let part = &card.parts[0];
    assert_eq!((part.state, part.what), (State::Asks, What::Agent));
    let ask = part.ask.clone().unwrap();
    assert_eq!((ask.question.choices.len(), ask.at), (2, 1));
    // An agent works on beside its question: that stands until it is gone from the screen.
    marks(&mut several, 1, "working");
    several.pass(SECOND);
    assert_eq!(asked(&several), Some(2));
    several.show(0, &["● I keep it."]);
    several.pass(2 * SECOND);
    assert_eq!(asked(&several), None);
}

/// The card of the first terminal as the phone was shown it last.
fn first_part(several: &Several) -> Part {
    let air = several.world.air();
    let air = air.lock().unwrap();
    air.shown.last().unwrap().cards[0].parts[0].clone()
}

/// How many choices the phone was last shown there, when the card says that it asks.
fn asked(several: &Several) -> Option<usize> {
    let part = first_part(several);
    let ask = part.ask.filter(|_| part.state == State::Asks)?;
    Some(ask.question.choices.len())
}

/// The first terminal runs a program that gives no mark of its own, and the program asks.
fn asks_without_marks(several: &mut Several) {
    marks(several, 1, "run");
    asks(several, 1);
    several.pass(2 * SECOND);
}

#[test]
fn an_agent_without_hooks_asks_by_its_screen_alone() {
    let mut several = with_phone("");
    asks(&mut several, 1);
    several.pass(2 * SECOND);
    assert_eq!(asked(&several), None, "a shell at its prompt");
    asks_without_marks(&mut several);
    let part = first_part(&several);
    assert_eq!((part.state, part.what), (State::Asks, What::Agent));
    assert_eq!(part.ask.unwrap().lines, [[3, 3], [4, 4]]);
    // Above the line to type in it is a text.
    let mut lines = ASKS.to_vec();
    lines.extend(["", "❯ "]);
    several.show(0, &lines);
    several.pass(2 * SECOND);
    assert_eq!(asked(&several), None);
    let part = first_part(&several);
    assert_eq!((part.state, part.what), (State::Working, What::Program));
}

#[test]
fn a_list_with_a_mark_that_others_draw_is_a_question_only_when_the_agent_told_so() {
    let mut several = with_phone("");
    marks(&mut several, 1, "run");
    several.show(0, &["Which?", "* 1. Yes", "  2. No"]);
    several.pass(2 * SECOND);
    assert_eq!(asked(&several), None);
    marks(&mut several, 1, "needs-you");
    several.pass(2 * SECOND);
    assert_eq!(asked(&several), Some(2));
}

#[test]
fn a_question_stays_while_its_view_is_scrolled_back_and_is_answered_at_the_newest_line() {
    let mut several = with_phone("");
    asks_without_marks(&mut several);
    let scrolled_to =
        |several: &Several| std::mem::take(&mut several.shell(0).lock().unwrap().scrolled);
    // Older rows, and nothing of the question.
    let shell = several.shell(0);
    let mut older = shell.lock().unwrap().screen.clone();
    let blank = *older.cells.last().unwrap();
    older.cells.fill(blank);
    older.scrolled_back = 7;
    (shell.lock().unwrap().screen, shell.lock().unwrap().output) = (older, true);
    several.pass(2 * SECOND);
    assert_eq!(asked(&several), Some(2));
    assert_eq!(scrolled_to(&several), []);
    does(
        &mut several,
        answers(1, "Keep the change?", With::Choice(1)),
    );
    assert_eq!(scrolled_to(&several), [Scroll::Bottom]);
}

#[test]
fn an_answer_ends_the_question_at_once_and_one_that_did_not_work_brings_it_back() {
    let mut several = with_phone("");
    asks_without_marks(&mut several);
    does(
        &mut several,
        answers(1, "Keep the change?", With::Choice(2)),
    );
    several.pass(Duration::from_millis(600));
    assert_eq!(asked(&several), None);
    several.pass(SECOND);
    assert_eq!(said(&several), [Said::NotAnswered(1)]);
    assert_eq!(asked(&several), Some(2));
}

#[test]
fn no_line_is_typed_at_a_question() {
    let mut several = with_phone("");
    asks_without_marks(&mut several);
    several.sent();
    does(&mut several, types(1, "go on"));
    several.pass(SECOND);
    assert_eq!(several.sent(), [""]);
    assert_eq!(said(&several), [Said::NotSent(1)]);
    // Return alone is a key of the operator.
    does(&mut several, types(1, ""));
    assert_eq!(several.sent(), ["\r"]);
}

#[test]
fn a_question_that_comes_before_the_return_of_a_line_keeps_it_back() {
    let mut several = with_phone("");
    marks(&mut several, 1, "working");
    does(&mut several, types(1, "go on"));
    assert_eq!(several.sent(), ["go on"]);
    asks(&mut several, 1);
    several.pass(SECOND);
    assert_eq!(several.sent(), [""]);
    assert_eq!(said(&several), [Said::NotSent(1)]);
    // A list of several rows is typed into the line of the agent, and looks like one itself.
    several.show(0, &["● What now?"]);
    does(&mut several, types(1, "Do\n1. this\n2. that"));
    several.sent();
    asks(&mut several, 1);
    several.pass(SECOND);
    assert_eq!(several.sent(), ["\r"]);
}

#[test]
fn a_choice_is_typed_and_confirmed_once_where_the_mark_went_to_it() {
    let mut several = with_phone("");
    marks(&mut several, 1, "needs-you");
    asks(&mut several, 1);
    does(
        &mut several,
        answers(1, "Keep the change?", With::Choice(2)),
    );
    assert_eq!(several.sent(), ["2"]);
    let mut lines = ASKS;
    (lines[3], lines[4]) = ("  1. Yes", "❯ 2. No");
    several.show(0, &lines);
    assert_eq!(several.sent(), ["\r"]);
    several.pass(3 * SECOND);
    assert_eq!(
        (several.sent(), said(&several)),
        (vec![String::new()], vec![])
    );
}

#[test]
fn a_choice_that_was_taken_at_once_gets_no_return() {
    let mut several = with_phone("");
    asks(&mut several, 1);
    does(
        &mut several,
        answers(1, "Keep the change?", With::Choice(1)),
    );
    assert_eq!(several.sent(), ["1"]);
    several.show(0, &["● I keep it."]);
    several.pass(SECOND);
    assert_eq!(
        (several.sent(), said(&several)),
        (vec![String::new()], vec![])
    );
}

#[test]
fn a_choice_that_the_mark_does_not_stand_at_is_not_confirmed_and_the_terminal_asks_again() {
    let mut several = with_phone("");
    marks(&mut several, 1, "needs-you");
    asks(&mut several, 1);
    does(
        &mut several,
        answers(1, "Keep the change?", With::Choice(2)),
    );
    let front = several.front();
    let state = |several: &mut Several| several.desk(front).terminal(1).unwrap().moods.state();
    assert_ne!(state(&mut several), State::Asks);
    several.pass(SECOND);
    assert_eq!(several.sent(), ["2"]);
    assert_eq!(said(&several), [Said::NotAnswered(1)]);
    assert_eq!(state(&mut several), State::Asks);
}

#[test]
fn an_answer_to_another_question_types_nothing() {
    let mut several = with_phone("");
    asks(&mut several, 1);
    for (id, with, wanted) in [
        (1, With::Choice(1), Said::NotAnswered(1)),
        (1, words("later"), Said::NotSent(1)),
        (9, With::Choice(1), Said::NotAnswered(9)),
    ] {
        does(&mut several, answers(id, "Delete all of it?", with));
        several.pass(SECOND);
        assert_eq!(several.sent(), [""]);
        assert_eq!(said(&several), [wanted]);
    }
    several.show(0, &["● Nothing is asked."]);
    does(
        &mut several,
        answers(1, "Keep the change?", With::Choice(1)),
    );
    assert_eq!(said(&several), [Said::NotAnswered(1)]);
}

#[test]
fn words_end_the_question_first_and_are_typed_when_it_is_gone() {
    let mut several = with_phone("");
    asks(&mut several, 1);
    does(
        &mut several,
        answers(1, "Keep the change?", words("make it smaller")),
    );
    assert_eq!(several.sent(), ["\x1b"]);
    several.show(0, &["● What then?", "> "]);
    assert_eq!(several.sent(), ["make it smaller\r"]);
    assert_eq!(said(&several), []);
    // A question that stands after Escape gets no word.
    asks(&mut several, 1);
    does(
        &mut several,
        answers(1, "Keep the change?", words("make it smaller")),
    );
    several.pass(2 * SECOND);
    assert_eq!(several.sent(), ["\x1b"]);
    assert_eq!(said(&several), [Said::NotSent(1)]);
}

#[test]
fn the_terminal_that_is_open_has_the_size_of_the_phone_and_only_that_one() {
    let mut several = with_phone("");
    several.cmd('d');
    let both = [size(&several, 0), size(&several, 1)];
    let open = Does::Open {
        id: 1,
        size: [39, 60],
    };
    does(&mut several, open.clone());
    assert_eq!([size(&several, 0), size(&several, 1)], [[39, 60], both[1]]);
    // What is done on the Mac meanwhile leaves it as it is.
    several.cmd('t');
    assert_eq!(size(&several, 0), [39, 60]);
    does(&mut several, Does::Size([67, 12]));
    assert_eq!(size(&several, 0), [67, 12]);
    does(&mut several, Does::Leave);
    assert_eq!([size(&several, 0), size(&several, 1)], both);
    // A lost phone holds it for a while.
    does(&mut several, open);
    let out = AirNews::Out(1);
    several.world.air().lock().unwrap().news.push_back(out);
    several.pass(29 * SECOND);
    assert_eq!(size(&several, 0), [39, 60]);
    several.pass(2 * SECOND);
    assert_eq!(size(&several, 0), both[0]);
}

#[test]
fn a_held_terminal_is_drawn_within_its_place() {
    let mut several = with_phone("");
    let front = several.front();
    let letters = |several: &Several| {
        let frame = several.shown[&front].lock().unwrap().last.clone();
        let is_letter = |quad: &&Quad| quad.paint == Paint::Letter as u32;
        frame.quads.iter().filter(is_letter).count()
    };
    several.show(0, &["ab"]);
    let before = letters(&several);
    let open = Does::Open {
        id: 1,
        size: [200, 60],
    };
    does(&mut several, open);
    let wide = format!("ab{}", " ".repeat(150) + "beyond");
    several.show(0, &[&wide]);
    several.pass(3 * SECOND);
    assert_eq!(letters(&several), before);
}

#[test]
fn a_new_terminal_is_on_the_drum_and_in_no_window() {
    let mut several = with_phone("");
    several.sent();
    does(&mut several, Does::New([39, 40]));
    several.pass(SECOND);
    assert_eq!(said(&several), [Said::New(2)]);
    assert_eq!(size(&several, 1), [39, 40]);
    let front = several.front();
    assert_eq!(several.windows.order().len(), 1);
    assert_eq!(several.desk(front).current(), Some(1));
    several.press(Key::Char('x'), "x", Mods::NONE);
    assert_eq!(several.sent(), ["x", ""]);
    let air = several.world.air();
    let shown = air.lock().unwrap().shown.last().cloned().unwrap();
    let of = |at: usize| (shown.cards[at].id, shown.cards[at].parts[0].is_virtual);
    assert_eq!([of(0), of(1)], [(1, false), (2, true)]);
    let screen = last_screen(&several, 1);
    assert_eq!(screen.map(|screen| screen.id), Some(2));
}

#[test]
fn without_a_number_left_no_terminal_is_made() {
    let mut several = with_phone("");
    for _ in 1..255 {
        does(&mut several, Does::New([39, 40]));
    }
    said(&several);
    does(&mut several, Does::New([39, 40]));
    let why = "255 terminals are the most".to_owned();
    assert_eq!(said(&several), [Said::NotNew(why)]);
}

#[test]
fn a_finger_scrolls_as_the_wheel_does() {
    let mut several = with_phone("");
    let scroll = |rows| Does::Scroll { id: 1, rows };
    does(&mut several, scroll(4));
    assert_eq!(
        several.shell(0).lock().unwrap().scrolled,
        [Scroll::Lines(4)]
    );
    let set = |several: &mut Several, full_screen, mouse| {
        let shell = several.shell(0);
        let mut puppet = shell.lock().unwrap();
        puppet.screen.modes.full_screen = full_screen;
        puppet.screen.modes.mouse = mouse;
        puppet.output = true;
        drop(puppet);
        several.pass(SECOND);
    };
    set(&mut several, true, Asked::Nothing);
    does(&mut several, scroll(-2));
    assert_eq!(several.sent(), ["\x1b[B\x1b[B"]);
    set(&mut several, true, Asked::Clicks);
    does(&mut several, scroll(1));
    let sent = several.sent();
    assert!(
        sent[0].starts_with("\x1b[M"),
        "the wheel of the mouse: {sent:?}"
    );
}

#[test]
fn the_phone_sees_the_screen_that_is_open_and_no_faster_than_it_may() {
    let mut several = with_phone("");
    several.show(0, &["hello"]);
    let air = several.world.air();
    assert_eq!(last_screen(&several, 1), None);
    let open = Does::Open {
        id: 1,
        size: [39, 40],
    };
    does(&mut several, open);
    several.pass(SECOND);
    let screen = last_screen(&several, 1).unwrap();
    assert_eq!((screen.id, screen.rows[0][0].text.as_str()), (1, "hello"));
    air.lock().unwrap().screens.clear();
    for letter in ["a", "b", "c", "d"] {
        let shell = several.shell(0);
        let mut puppet = shell.lock().unwrap();
        puppet.screen.cells[0].char = letter.chars().next().unwrap();
        puppet.output = true;
        drop(puppet);
        several.pass(MOMENT);
    }
    assert!(air.lock().unwrap().screens.len() <= 1);
    several.pass(SECOND);
    assert_eq!(last_screen(&several, 1).unwrap().rows[0][0].text, "dello");
    // One that closes is open no more, also when its number is given to another one.
    several.cmd('d');
    let split = Does::Open {
        id: 2,
        size: [39, 40],
    };
    does(&mut several, split);
    several.pass(SECOND);
    assert_eq!(last_screen(&several, 1).map(|screen| screen.id), Some(2));
    several.cmd('w');
    several.pass(SECOND);
    assert_eq!(last_screen(&several, 1), None);
    several.cmd('d');
    several.pass(SECOND);
    let now = (size(&several, 2), last_screen(&several, 1));
    assert_eq!(now, (size(&several, 0), None));
}

#[test]
fn a_phone_and_a_tablet_have_a_terminal_each_and_share_the_smaller_size_of_one() {
    let mut several = with_phone("");
    tablet_comes(&mut several);
    several.cmd('t');
    let own = size(&several, 0);
    several.show(0, &["one"]);
    several.show(1, &["two"]);
    let open = |id, size| Does::Open { id, size };
    one_does(&mut several, 1, open(1, [39, 40]));
    one_does(&mut several, 2, open(2, [100, 30]));
    several.pass(SECOND);
    assert_eq!(
        [size(&several, 0), size(&several, 1)],
        [[39, 40], [100, 30]]
    );
    let shown = |several: &Several, who| last_screen(several, who).map(|screen| screen.id);
    assert_eq!([shown(&several, 1), shown(&several, 2)], [Some(1), Some(2)]);
    // Both on the same one: each sees all of it.
    one_does(&mut several, 2, open(1, [100, 30]));
    several.pass(SECOND);
    assert_eq!(size(&several, 0), [39, 30]);
    assert_eq!([shown(&several, 1), shown(&several, 2)], [Some(1), Some(1)]);
    // When the phone leaves, the tablet has all of its own, and at last the Mac.
    one_does(&mut several, 1, Does::Leave);
    several.pass(SECOND);
    assert_eq!(size(&several, 0), [100, 30]);
    assert_eq!([shown(&several, 1), shown(&several, 2)], [None, Some(1)]);
    one_does(&mut several, 2, Does::Leave);
    assert_eq!(size(&several, 0), own);
}

#[test]
fn what_a_phone_and_a_tablet_type_at_once_does_not_mix_and_one_answer_is_given() {
    let mut several = with_phone("");
    tablet_comes(&mut several);
    let news = [
        AirNews::Does(1, types(1, "one")),
        AirNews::Does(2, types(1, "two")),
    ];
    several.world.air().lock().unwrap().news.extend(news);
    several.pass(SECOND);
    assert_eq!(several.sent(), ["one\rtwo\r"]);
    // Both answer the same question: it is answered once, and the one that came late is told.
    asks(&mut several, 1);
    marks(&mut several, 1, "needs_you");
    several.sent();
    let news = [
        AirNews::Does(1, answers(1, "Keep the change?", With::Choice(1))),
        AirNews::Does(2, answers(1, "Keep the change?", With::Choice(2))),
    ];
    several.world.air().lock().unwrap().news.extend(news);
    several.pass(MOMENT);
    several.show(0, &["● Kept."]);
    several.pass(2 * SECOND);
    assert_eq!(several.sent(), ["1"]);
    assert_eq!(all_said(&several), [(2, Said::NotAnswered(1))]);
}

#[test]
fn a_new_terminal_is_open_on_the_one_that_wanted_it() {
    let mut several = with_phone("");
    tablet_comes(&mut several);
    one_does(&mut several, 2, Does::New([90, 40]));
    several.pass(SECOND);
    assert_eq!(all_said(&several), [(2, Said::New(2))]);
    assert_eq!(last_screen(&several, 2).map(|screen| screen.id), Some(2));
    assert_eq!(last_screen(&several, 1), None);
}
