//! A direction, and where a place of a cluster lies, counted from its main terminal.

/// A direction in which a terminal is split or the next one is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toward {
    /// To the one above.
    Up,
    /// To the one below.
    Down,
    /// To the one on the left.
    Left,
    /// To the one on the right.
    Right,
}

impl Toward {
    /// Every direction, in the order of the menu.
    pub const ALL: [Self; 4] = [Self::Up, Self::Down, Self::Left, Self::Right];

    /// The direction that leads back.
    #[must_use]
    pub const fn back(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Where a place lies, counted from the root: above zero is to the right and further down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct At {
    /// So many places across.
    pub across: i32,
    /// So many places down.
    pub down: i32,
}

impl At {
    /// Where the root stands.
    pub const ROOT: Self = Self { across: 0, down: 0 };

    /// As much further as another place is from the root.
    #[must_use]
    pub const fn moved(self, Self { across, down }: Self) -> Self {
        Self {
            across: self.across + across,
            down: self.down + down,
        }
    }

    /// The place next to it.
    #[must_use]
    pub const fn next(self, toward: Toward) -> Self {
        let (across, down) = match toward {
            Toward::Up => (0, -1),
            Toward::Down => (0, 1),
            Toward::Left => (-1, 0),
            Toward::Right => (1, 0),
        };
        self.moved(Self { across, down })
    }

    /// How far another place lies in a direction, when it lies straight that way.
    #[must_use]
    pub fn steps(self, toward: Toward, other: Self) -> Option<i32> {
        let (across, down) = (other.across - self.across, other.down - self.down);
        let (steps, aside) = match toward {
            Toward::Up => (-down, across),
            Toward::Down => (down, across),
            Toward::Left => (-across, down),
            Toward::Right => (across, down),
        };
        (steps > 0 && aside == 0).then_some(steps)
    }
}
