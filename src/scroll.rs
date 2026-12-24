//! How far a screen moved between two pictures, found by its rows.

/// The rows the new screen moved up, or `None` when the two have no row with content in common.
///
/// Each row is a fingerprint; 0 stands for an empty row, which says nothing about a move.
#[must_use]
pub fn moved_up(old: &[u64], new: &[u64]) -> Option<usize> {
    let in_common = |by: usize| {
        let pairs = old.iter().skip(by).zip(new);
        pairs
            .filter(|(one, other)| one == other && **one != 0)
            .count()
    };
    let mut best = (0, 0);
    for by in 0..old.len().max(1) {
        let count = in_common(by);
        if count > best.0 {
            best = (count, by);
        }
    }
    (best.0 > 0).then_some(best.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_is_found_by_the_rows_in_common() {
        let old: Vec<u64> = (1..=45).collect();
        let after = |by: usize| -> Vec<u64> {
            old[by..]
                .iter()
                .copied()
                .chain((0..by).map(|n| 1000 + n as u64))
                .collect()
        };
        for by in [0, 1, 40] {
            assert_eq!(moved_up(&old, &after(by)), Some(by));
        }
        assert_eq!(moved_up(&old, &after(45)), None);
    }

    #[test]
    fn rows_that_are_all_the_same_did_not_move() {
        assert_eq!(moved_up(&[7; 20], &[7; 20]), Some(0));
        assert_eq!(moved_up(&[0; 20], &[0; 20]), None);
        assert_eq!(moved_up(&[], &[]), None);
    }

    #[test]
    fn a_new_last_row_does_not_look_like_a_move() {
        assert_eq!(moved_up(&[1, 2, 3, 0], &[1, 2, 3, 4]), Some(0));
        assert_eq!(moved_up(&[1, 2, 3, 4], &[2, 3, 4, 5]), Some(1));
    }
}
