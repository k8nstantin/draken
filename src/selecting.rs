//! Changes what is selected on a screen of the engine.

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::viewport_to_point;

use crate::outside::{Grain, Select, Spot};

/// Changes what is selected.
pub fn select<T: EventListener>(term: &mut Term<T>, change: Select) {
    match change {
        Select::Nothing => term.selection = None,
        Select::From(spot, grain) => {
            let (point, side) = place(term, spot);
            let kind = match grain {
                Grain::Letters => SelectionType::Simple,
                Grain::Words => SelectionType::Semantic,
                Grain::Rows => SelectionType::Lines,
            };
            term.selection = Some(Selection::new(kind, point, side));
        }
        Select::To(spot) => {
            let (point, side) = place(term, spot);
            if let Some(selection) = &mut term.selection {
                selection.update(point, side);
            }
        }
    }
}

/// The text that is selected, if there is any.
pub fn selected<T: EventListener>(term: &Term<T>) -> Option<String> {
    term.selection_to_string().filter(|text| !text.is_empty())
}

fn place<T: EventListener>(term: &Term<T>, spot: Spot) -> (Point, Side) {
    let column = Column(spot.column.min(term.columns().saturating_sub(1)));
    let point = viewport_to_point(term.grid().display_offset(), Point::new(spot.row, column));
    let side = if spot.right_half {
        Side::Right
    } else {
        Side::Left
    };
    (point, side)
}
