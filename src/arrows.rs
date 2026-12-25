//! The pair of arrows that the pointer becomes on the edge of a window, as a picture.

use crate::grab::{End, Near, Run};
use crate::theme::Colour;
use crate::units::{measure, whole};

/// The width and the height of the picture in points. constant: about twice the arrow of the Mac, to be seen at once.
pub const SIDE: u16 = 32;
/// From the middle to a tip, from the middle to where the heads begin, and half the width of the shaft, in points.
const SHAPE: [f32; 3] = [13.5, 5.0, 2.0]; // constant: the look of the arrows
/// How wide the dark line around them is, in points. constant: they are seen on light ground too.
const RIM: f32 = 1.8;
/// Each point is looked at so many times across and down, for smooth sides.
const FINE: u8 = 4; // constant: more is not seen

/// A way to pull.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// To the left and to the right.
    Across,
    /// Up and down.
    UpDown,
    /// Along the line from the left top to the right bottom.
    Falling,
    /// Along the line from the left bottom to the right top.
    Rising,
}

impl Way {
    /// The way that something goes when it is pulled; none for a window as a whole, which goes every way.
    #[must_use]
    pub const fn of(near: Near) -> Option<Self> {
        let pull = match near {
            Near::Line(line) => {
                return Some(match line.run {
                    Run::Across => Self::Across,
                    Run::Down => Self::UpDown,
                });
            }
            Near::Side(pull) => pull,
        };
        match (pull.across, pull.down) {
            (End::Neither, End::Neither) => None,
            (End::First | End::Last, End::Neither) => Some(Self::Across),
            (End::Neither, End::First | End::Last) => Some(Self::UpDown),
            (End::First, End::First) | (End::Last, End::Last) => Some(Self::Falling),
            (End::First, End::Last) | (End::Last, End::First) => Some(Self::Rising),
        }
    }

    /// A place seen along this way: how far along it and how far beside it.
    fn along(self, [x, y]: [f32; 2]) -> [f32; 2] {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        match self {
            Self::Across => [x, y],
            Self::UpDown => [y, x],
            Self::Falling => [(x + y) * half, (y - x) * half],
            Self::Rising => [(x - y) * half, (x + y) * half],
        }
    }
}

/// Whether a place lies on the arrows when they are grown by so much.
fn is_on([along, beside]: [f32; 2], by: f32) -> bool {
    let [tip, neck, shaft] = SHAPE;
    let (along, beside) = (along.abs(), beside.abs());
    let on_shaft = beside <= shaft + by && along <= neck + by;
    // A slanted side goes out by more than a straight one for the same width of the rim.
    let on_head = along >= neck - by && along + beside <= tip + by * std::f32::consts::SQRT_2;
    on_shaft || on_head
}

/// The picture, from the left top row by row: red, green, blue and how solid, for each of `SIDE` times `SIDE` points.
#[must_use]
pub fn picture(way: Way, ink: Colour) -> Vec<u8> {
    let middle = f32::from(SIDE) / 2.0;
    let looks = f32::from(FINE) * f32::from(FINE);
    let mut bytes = Vec::with_capacity(usize::from(SIDE) * usize::from(SIDE) * 4);
    for row in 0..SIDE {
        for column in 0..SIDE {
            let (mut on, mut rim) = (0_usize, 0_usize);
            for look in 0..FINE * FINE {
                let part = |step: u8| (f32::from(step) + 0.5) / f32::from(FINE) - middle;
                let at = way.along([
                    f32::from(column) + part(look % FINE),
                    f32::from(row) + part(look / FINE),
                ]);
                on += usize::from(is_on(at, 0.0));
                rim += usize::from(is_on(at, RIM));
            }
            let solid = measure(rim) / looks;
            let lit = if rim == 0 {
                0.0
            } else {
                measure(on) / measure(rim)
            };
            let Colour { red, green, blue } = Colour::BLACK.toward(ink, lit);
            let alpha = u8::try_from(whole(solid * 255.0)).unwrap_or(u8::MAX);
            bytes.extend([red, green, blue, alpha]);
        }
    }
    bytes
}

/// A picture of `SIDE` times `SIDE` points as a TIFF, the plainest there is: one strip, nothing packed.
#[must_use]
pub fn tiff(picture: &[u8]) -> Vec<u8> {
    const SHORT: u16 = 3;
    const LONG: u16 = 4;
    // The header has 8 bytes, the list 2 + 10 x 12 + 4, and the four depths, which stand after it, 8. constant: the
    // format says so.
    const DEPTHS_AT: u32 = 134;
    const PICTURE_AT: u32 = 142;
    let side = u32::from(SIDE);
    let entries: [(u16, u16, u32, u32); 10] = [
        (256, SHORT, 1, side),
        (257, SHORT, 1, side),
        (258, SHORT, 4, DEPTHS_AT),
        // Not packed, and its colours are red, green and blue.
        (259, SHORT, 1, 1),
        (262, SHORT, 1, 2),
        (273, LONG, 1, PICTURE_AT),
        (277, SHORT, 1, 4),
        (278, SHORT, 1, side),
        (279, LONG, 1, side * side * 4),
        // The fourth value of a point says how solid it is, and the others are not multiplied by it.
        (338, SHORT, 1, 2),
    ];
    let mut bytes = vec![b'I', b'I', 42, 0, 8, 0, 0, 0, 10, 0];
    for (what, kind, count, value) in entries {
        bytes.extend(what.to_le_bytes());
        bytes.extend(kind.to_le_bytes());
        bytes.extend(count.to_le_bytes());
        bytes.extend(value.to_le_bytes());
    }
    // No other list follows. Then the depths: 8 bits for each of the four values.
    bytes.extend([0, 0, 0, 0, 8, 0, 8, 0, 8, 0, 8, 0]);
    bytes.extend(picture);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grab::{Line, Pull};

    const ALL: [Way; 4] = [Way::Across, Way::UpDown, Way::Falling, Way::Rising];
    const INK: Colour = Colour::hex(0x4f_d8_ff);

    fn at(picture: &[u8], x: usize, y: usize) -> [u8; 4] {
        picture[(y * 32 + x) * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn a_side_goes_its_own_way_and_a_corner_aslant() {
        use End::{First, Last, Neither};
        for (across, down, wanted) in [
            (First, Neither, Some(Way::Across)),
            (Last, Neither, Some(Way::Across)),
            (Neither, First, Some(Way::UpDown)),
            (Neither, Last, Some(Way::UpDown)),
            (First, First, Some(Way::Falling)),
            (Last, Last, Some(Way::Falling)),
            (First, Last, Some(Way::Rising)),
            (Last, First, Some(Way::Rising)),
            (Neither, Neither, None),
        ] {
            assert_eq!(Way::of(Near::Side(Pull { across, down })), wanted);
        }
        let of = |run| Way::of(Near::Line(Line { place: 2, run }));
        assert_eq!(of(Run::Across), Some(Way::Across));
        assert_eq!(of(Run::Down), Some(Way::UpDown));
    }

    #[test]
    fn the_arrows_have_the_colour_a_dark_rim_and_nothing_around_them() {
        for way in ALL {
            let picture = picture(way, INK);
            assert_eq!(picture.len(), 4_096);
            assert_eq!(at(&picture, 16, 16), [0x4f, 0xd8, 0xff, 255], "{way:?}");
            let dark = picture.chunks(4).filter(|one| *one == [0, 0, 0, 255]);
            assert!(dark.count() > 40, "{way:?} has no rim");
        }
        let across = picture(Way::Across, INK);
        assert_eq!(at(&across, 0, 0)[3], 0);
        assert_eq!(at(&across, 16, 2)[3], 0, "nothing above the shaft");
        assert_eq!(at(&across, 5, 16), [0x4f, 0xd8, 0xff, 255], "a tip");
    }

    #[test]
    fn the_tiff_has_its_picture_where_its_list_says() {
        let picture = picture(Way::Rising, INK);
        let tiff = tiff(&picture);
        assert_eq!(tiff.len(), 142 + 4_096);
        assert_eq!(tiff[134..142], [8, 0, 8, 0, 8, 0, 8, 0], "the depths");
        assert_eq!(tiff[142..], picture);
        // The sixth entry says where the picture begins, the ninth how long it is.
        assert_eq!(tiff[70..82], [17, 1, 4, 0, 1, 0, 0, 0, 142, 0, 0, 0]);
        assert_eq!(tiff[106..118], [23, 1, 4, 0, 1, 0, 0, 0, 0, 16, 0, 0]);
    }

    #[test]
    fn they_point_both_ways_and_no_two_look_the_same() {
        for way in ALL {
            let picture = picture(way, INK);
            let turned: Vec<u8> = picture.chunks(4).rev().flatten().copied().collect();
            assert_eq!(picture, turned, "{way:?}");
        }
        for (place, way) in ALL.iter().enumerate() {
            for other in &ALL[place + 1..] {
                assert_ne!(
                    picture(*way, INK),
                    picture(*other, INK),
                    "{way:?} {other:?}"
                );
            }
        }
        // Falling goes from the left top to the right bottom, rising the other way.
        let solid = |way, x, y| at(&picture(way, INK), x, y)[3];
        assert_eq!(
            [solid(Way::Falling, 7, 7), solid(Way::Falling, 24, 7)],
            [255, 0]
        );
        assert_eq!(
            [solid(Way::Rising, 7, 7), solid(Way::Rising, 24, 7)],
            [0, 255]
        );
    }
}
