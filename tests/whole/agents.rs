//! What shells and agents say, and what the operator sees of it.

use std::time::Duration;

use draken::desk::Order;
use draken::mood::Mood;
use draken::outside::ShellEvent;
use draken::pace::Seen;

use super::support::table::Table;
use super::support::world::Goes;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames

impl Table {
    pub(super) fn mood(&self, number: u8) -> Mood {
        self.desk
            .terminal(number)
            .unwrap()
            .mood(self.now, self.desk.config())
    }

    fn bounces(&self) -> usize {
        self.orders
            .iter()
            .filter(|order| **order == Order::Attention)
            .count()
    }

    fn notices(&self) -> usize {
        self.world.state.lock().unwrap().notices.len()
    }
}

#[test]
fn a_command_moves_the_monster_of_its_own_terminal() {
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    table.says(0, "run");
    assert_eq!((table.mood(1), table.mood(2)), (Mood::Working, Mood::Ready));
    table.says(0, "end:1");
    assert_eq!(table.mood(1), Mood::Failed);
    table.says(1, "run");
    table.says(1, "end:0");
    assert_eq!(table.mood(2), Mood::Done);
    table.pass(SECOND * 2);
    assert_eq!((table.mood(1), table.mood(2)), (Mood::Failed, Mood::Ready));
}

#[test]
fn a_mark_of_another_terminal_is_none_and_a_title_is_a_title() {
    let mut table = Table::new("");
    for title in ["draken:0000:run", "draken:", "vim - main.rs"] {
        table
            .shell(0)
            .lock()
            .unwrap()
            .events
            .push_back(ShellEvent::Title(title.to_owned()));
    }
    table.settle();
    assert_eq!(table.mood(1), Mood::Ready);
    assert_eq!(
        table.desk.terminal(1).unwrap().title.as_deref(),
        Some("vim - main.rs")
    );
}

#[test]
fn an_agent_calls_once_until_the_operator_looked() {
    let mut table = Table::new("");
    table.says(0, "needs-you");
    assert_eq!(
        (table.mood(1), table.notices(), table.bounces()),
        (Mood::NeedsYou, 0, 0),
        "the operator is there"
    );
    table.desk.seen(Seen::Behind, table.now);
    for _ in 0..3 {
        table.says(0, "working");
        table.says(0, "needs-you");
    }
    assert_eq!((table.notices(), table.bounces()), (1, 1));
    table.desk.seen(Seen::InFront, table.now);
    table.desk.seen(Seen::Behind, table.now);
    table.says(0, "needs-you");
    assert_eq!(
        (table.notices(), table.bounces()),
        (2, 2),
        "the operator had looked"
    );
}

#[test]
fn two_agents_call_and_nothing_comes_forward_by_itself() {
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    table.desk.seen(Seen::Behind, table.now);
    table.says(0, "needs-you");
    table.says(1, "needs-you");
    assert_eq!(
        table.world.state.lock().unwrap().notices,
        [
            "Draken: Terminal 1 needs you.",
            "Draken: Terminal 2 needs you."
        ]
    );
    assert_eq!(table.desk.order(), [2, 1]);
}

#[test]
fn without_notifications_the_dock_icon_bounces_all_the_same() {
    let mut table = Table::new("notify = false");
    table.desk.seen(Seen::Behind, table.now);
    table.says(0, "needs-you");
    assert_eq!((table.world.calls("show_notice"), table.bounces()), (0, 1));
    let mut table = Table::new("");
    table.world.goes("show_notice", Goes::Wrong);
    table.desk.seen(Seen::Behind, table.now);
    table.says(0, "needs-you");
    assert_eq!((table.world.calls("show_notice"), table.bounces()), (1, 1));
}

#[test]
fn the_monster_shape_shifts_with_every_command_if_it_is_told_to() {
    let mut table = Table::new("monster_changes = \"every command\"");
    let mut last = table.desk.terminal(1).unwrap().look.monster;
    let mut seen = vec![last];
    for _ in 0..40 {
        table.says(0, "run");
        let next = table.desk.terminal(1).unwrap().look.monster;
        assert_ne!(next, last);
        seen.push(next);
        last = next;
        table.says(0, "end:0");
    }
    seen.sort_by_key(|kind| format!("{kind:?}"));
    seen.dedup();
    assert_eq!(seen.len(), 6, "every one of them came");
    assert_eq!(
        table.world.calls("write_look"),
        0,
        "chance is not remembered"
    );
}
