//! The curved glass: which point of the flat picture is seen at a point of the window.

/// How much the glass bulges. constant: the look of the glass; `shaders/finish.wgsl` is given the same number.
pub const BULGE: f32 = 0.035;

/// The point of the flat picture seen at a point of the window, both from 0 to 1; outside of that is dark glass.
#[must_use]
pub fn seen_at(point: [f32; 2], bulge: f32) -> [f32; 2] {
    let [x, y] = point.map(|value| value * 2.0 - 1.0);
    // The corners bend away; the middle of each side stays where it is.
    let bent = [x * (1.0 + bulge * y * y), y * (1.0 + bulge * x * x)];
    bent.map(|value| value * 0.5 + 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(one: [f32; 2], other: [f32; 2]) {
        assert!(
            (one[0] - other[0]).abs() < 1e-6 && (one[1] - other[1]).abs() < 1e-6,
            "{one:?} {other:?}"
        );
    }

    #[test]
    fn the_middle_stays_and_the_corners_bend() {
        near(seen_at([0.5, 0.5], BULGE), [0.5, 0.5]);
        near(seen_at([0.0, 0.5], BULGE), [0.0, 0.5]);
        near(seen_at([0.0, 0.0], BULGE), [-0.0175, -0.0175]);
        near(seen_at([1.0, 0.0], BULGE), [1.0175, -0.0175]);
    }

    #[test]
    fn flat_glass_changes_nothing() {
        near(seen_at([0.13, 0.87], 0.0), [0.13, 0.87]);
    }
}
