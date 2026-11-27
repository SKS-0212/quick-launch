//! The program icon, drawn in code: a magnifying glass on a blue tile.

pub const SIZE: usize = 32;

const TILE: [u8; 4] = [0x1f, 0x6f, 0xeb, 0xff];
const GLASS: [u8; 4] = [0xff, 0xff, 0xff, 0xff];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn pixel(x: usize, y: usize) -> [u8; 4] {
    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);

    // Round the corners of the tile.
    let radius = 7.0;
    let nearest_x = x.clamp(radius, SIZE as f32 - radius);
    let nearest_y = y.clamp(radius, SIZE as f32 - radius);
    if (x - nearest_x).hypot(y - nearest_y) > radius {
        return CLEAR;
    }

    // The ring of the glass.
    let ring = (x - 13.5).hypot(y - 13.5);
    if (5.5..=8.5).contains(&ring) {
        return GLASS;
    }
    // The handle: close to the diagonal, below and right of the ring.
    if (x - y).abs() <= 2.0 && (18.5..=26.0).contains(&x) {
        return GLASS;
    }
    TILE
}

/// The icon as rows of red, green, blue and alpha bytes.
pub fn rgba() -> Vec<u8> {
    (0..SIZE * SIZE)
        .flat_map(|index| pixel(index % SIZE, index / SIZE))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_four_bytes_for_every_pixel() {
        assert_eq!(rgba().len(), SIZE * SIZE * 4);
    }

    #[test]
    fn corners_are_clear_and_the_middle_is_not() {
        assert_eq!(pixel(0, 0), CLEAR);
        assert_eq!(pixel(SIZE / 2, 2), TILE);
    }

    #[test]
    fn draws_the_glass() {
        assert_eq!(pixel(13, 6), GLASS);
        assert_eq!(pixel(22, 22), GLASS);
    }
}
