//! Whether a question stands on the screen of a terminal, from one look at it to the next.

use std::time::Instant;

use crate::phone::ask::Ask;

/// What the last looks at a screen found.
#[derive(Debug, Default)]
pub struct Standing {
    seen: Option<Seen>,
    /// Until when nothing is said of it, since it was answered.
    quiet: Option<Instant>,
}

#[derive(Debug)]
struct Seen {
    ask: Ask,
    since: Instant,
    looks: Looks,
}

/// How the looks went. One alone may have met a screen that was half drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Looks {
    /// One has found it.
    FoundOnce,
    /// The last two have.
    Stands,
    /// The last one has missed it.
    MissedOnce,
}

impl Standing {
    /// Hears what one more look has found.
    pub fn look(&mut self, found: Option<Ask>, now: Instant) {
        let was_answered = self.quiet.is_some();
        self.seen = match (self.seen.take(), found) {
            (Some(seen), Some(ask)) if seen.is_same(&ask, was_answered) => Some(Seen {
                ask,
                looks: Looks::Stands,
                ..seen
            }),
            (_, Some(ask)) => {
                self.quiet = None;
                Some(Seen {
                    ask,
                    since: now,
                    looks: Looks::FoundOnce,
                })
            }
            (Some(seen), None) if seen.looks == Looks::Stands && !was_answered => Some(Seen {
                looks: Looks::MissedOnce,
                ..seen
            }),
            (_, None) => {
                self.quiet = None;
                None
            }
        };
    }

    /// The question that stands there, and since when.
    #[must_use]
    pub fn asks(&self, now: Instant) -> Option<(&Ask, Instant)> {
        let is_quiet = self.quiet.is_some_and(|until| now < until);
        let seen = self.seen.as_ref().filter(|_| !is_quiet)?;
        match seen.looks {
            Looks::FoundOnce => None,
            Looks::Stands | Looks::MissedOnce => Some((&seen.ask, seen.since)),
        }
    }

    /// An answer is on its way: until then the question counts no more, unless another one comes.
    pub const fn answered(&mut self, until: Instant) {
        self.quiet = Some(until);
    }

    /// The answer did not reach who asked.
    pub const fn not_answered(&mut self) {
        self.quiet = None;
    }
}

impl Seen {
    /// Whether that is the same question. Its words wrap in another way on a narrower screen, and its choices do not.
    /// After an answer the next one often has the same choices: then the words say it.
    fn is_same(&self, ask: &Ask, was_answered: bool) -> bool {
        self.ask.question.choices == ask.question.choices
            && (!was_answered || self.ask.question.text == ask.question.text)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::Standing;
    use crate::phone::ask::{Ask, Question};

    const LOOK: Duration = Duration::from_millis(500);

    fn ask(text: &str, last: &str) -> Option<Ask> {
        Some(Ask {
            question: Question {
                text: text.to_owned(),
                choices: vec!["Yes".to_owned(), last.to_owned()],
            },
            at: 1,
            lines: vec![[1, 1], [2, 2]],
            row: 0,
            has_own_mark: true,
        })
    }

    /// The words of the question that stands there, and since how many looks.
    fn told(standing: &Standing, began: Instant, now: Instant) -> Option<(String, u128)> {
        let (ask, since) = standing.asks(now)?;
        let since = since.duration_since(began).as_millis() / LOOK.as_millis();
        Some((ask.question.text.clone(), since))
    }

    /// What is told after each of these looks.
    fn after(looks: Vec<Option<Ask>>) -> Vec<Option<(String, u128)>> {
        let (began, mut standing) = (Instant::now(), Standing::default());
        let looks = (0_u32..).zip(looks).map(|(count, found)| {
            let now = began + LOOK * count;
            standing.look(found, now);
            told(&standing, began, now)
        });
        looks.collect()
    }

    fn go(since: u128) -> Option<(String, u128)> {
        Some(("Go?".to_owned(), since))
    }

    #[test]
    fn it_counts_from_the_second_look_and_goes_with_the_second_that_misses_it() {
        let one = || ask("Go?", "No");
        let looks = vec![None, one(), one(), None, one(), None, None, one()];
        let wanted = [None, None, go(1), go(1), go(1), go(1), None, None];
        assert_eq!(after(looks), wanted);
    }

    #[test]
    fn a_question_that_was_seen_once_alone_is_none() {
        assert_eq!(after(vec![ask("Go?", "No"), None]), [None, None]);
    }

    #[test]
    fn other_choices_are_another_question_and_other_words_alone_are_not() {
        let looks = vec![
            ask("Go", "No"),
            ask("Go?", "No"),
            ask("Go?", "Later"),
            ask("Go?", "Later"),
        ];
        assert_eq!(after(looks), [None, go(0), None, go(2)]);
    }

    /// A question that stands, answered with the time of two looks to be quiet.
    fn answered() -> (Standing, Instant) {
        let (began, mut standing) = (Instant::now(), Standing::default());
        standing.look(ask("Go?", "No"), began);
        standing.look(ask("Go?", "No"), began);
        standing.answered(began + LOOK * 2);
        (standing, began)
    }

    #[test]
    fn after_an_answer_it_is_quiet_until_the_time_is_over_or_it_did_not_work() {
        let (mut standing, began) = answered();
        standing.look(ask("Go?", "No"), began + LOOK);
        assert_eq!(told(&standing, began, began + LOOK), None);
        assert_eq!(told(&standing, began, began + LOOK * 2), go(0));
        let (mut standing, began) = answered();
        standing.not_answered();
        assert_eq!(told(&standing, began, began), go(0));
    }

    #[test]
    fn after_an_answer_it_is_gone_at_once_and_the_next_one_counts_by_itself() {
        let (mut standing, began) = answered();
        standing.look(None, began);
        standing.look(ask("Go?", "No"), began);
        assert_eq!(told(&standing, began, began), None);
        let (mut standing, began) = answered();
        standing.look(ask("And that?", "No"), began + LOOK);
        assert_eq!(told(&standing, began, began + LOOK), None);
        standing.look(ask("And that?", "No"), began + LOOK);
        let wanted = Some(("And that?".to_owned(), 1));
        assert_eq!(told(&standing, began, began + LOOK), wanted);
    }
}
