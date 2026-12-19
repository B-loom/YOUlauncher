//! The mark as the game draws it before a player's name, 16×16 in half text pixels (8 text pixels
//! square). YOUlauncher: its own logo, read from its icon (assets/icons) cell by cell: the dark
//! rounded tile, the grass block, the white rocket and its flame, in place of Horizon's two white
//! bars over a violet line.

/// The mark's side, in its units (half text pixels).
pub const SIDE: u8 = 16;

/// The mark's rectangles in its 16×16 square, later ones over earlier: `(x, y, width, height,
/// ARGB)`.
pub const MARK: [(u8, u8, u8, u8, u32); 73] = [
    (2, 0, 12, 1, 0xFF14_1C29),
    (1, 1, 14, 1, 0xFF14_1C29),
    (0, 2, 6, 1, 0xFF14_1C29),
    (6, 2, 1, 1, 0xFF78_BE60),
    (7, 2, 2, 1, 0xFF47_984C),
    (9, 2, 1, 1, 0xFF78_BE60),
    (10, 2, 6, 1, 0xFF14_1C29),
    (0, 3, 4, 1, 0xFF14_1C29),
    (4, 3, 1, 1, 0xFF78_BE60),
    (5, 3, 7, 1, 0xFF47_984C),
    (12, 3, 4, 1, 0xFF14_1C29),
    (0, 4, 3, 8, 0xFF14_1C29),
    (3, 4, 2, 1, 0xFF78_BE60),
    (5, 4, 8, 1, 0xFF47_984C),
    (13, 4, 3, 8, 0xFF14_1C29),
    (3, 5, 4, 1, 0xFF47_984C),
    (7, 5, 1, 1, 0xFF14_1C29),
    (8, 5, 1, 1, 0xFF22_5E31),
    (9, 5, 2, 1, 0xFF47_984C),
    (11, 5, 2, 1, 0xFF22_5E31),
    (3, 6, 1, 1, 0xFF7F_C7BB),
    (4, 6, 1, 1, 0xFF14_1C29),
    (5, 6, 1, 1, 0xFF47_984C),
    (6, 6, 1, 1, 0xFF22_5E31),
    (7, 6, 1, 1, 0xFFF0_FBFE),
    (8, 6, 1, 1, 0xFF7E_CDEE),
    (9, 6, 1, 1, 0xFF47_984C),
    (10, 6, 1, 1, 0xFF22_5E31),
    (11, 6, 1, 1, 0xFF14_1C29),
    (12, 6, 1, 1, 0xFF20_6385),
    (3, 7, 2, 1, 0xFF7F_C7BB),
    (5, 7, 1, 4, 0xFF1B_455F),
    (6, 7, 1, 2, 0xFF14_1C29),
    (7, 7, 1, 1, 0xFF20_6385),
    (8, 7, 1, 1, 0xFF37_9FA3),
    (9, 7, 1, 2, 0xFF14_1C29),
    (10, 7, 1, 3, 0xFF1B_455F),
    (11, 7, 2, 3, 0xFF20_6385),
    (3, 8, 1, 3, 0xFF7F_C7BB),
    (4, 8, 1, 2, 0xFF37_9FA3),
    (7, 8, 1, 2, 0xFFF0_FBFE),
    (8, 8, 1, 1, 0xFF7E_CDEE),
    (6, 9, 1, 1, 0xFF7E_CDEE),
    (8, 9, 1, 1, 0xFF37_9FA3),
    (9, 9, 1, 1, 0xFF7E_CDEE),
    (4, 10, 1, 1, 0xFF20_6385),
    (6, 10, 1, 1, 0xFF37_9FA3),
    (7, 10, 1, 1, 0xFFBB_E4F3),
    (8, 10, 2, 1, 0xFF37_9FA3),
    (10, 10, 2, 1, 0xFF1B_455F),
    (12, 10, 1, 1, 0xFF20_6385),
    (3, 11, 2, 1, 0xFF37_9FA3),
    (5, 11, 1, 1, 0xFF14_1C29),
    (6, 11, 1, 1, 0xFF20_6385),
    (7, 11, 2, 1, 0xFFFA_A926),
    (9, 11, 1, 1, 0xFF1B_455F),
    (10, 11, 1, 1, 0xFF14_1C29),
    (11, 11, 2, 1, 0xFF1B_455F),
    (0, 12, 4, 1, 0xFF14_1C29),
    (4, 12, 1, 1, 0xFF1B_455F),
    (5, 12, 1, 1, 0xFF37_9FA3),
    (6, 12, 1, 1, 0xFF7F_C7BB),
    (7, 12, 1, 1, 0xFF9D_7453),
    (8, 12, 1, 1, 0xFF20_6385),
    (9, 12, 1, 1, 0xFF37_9FA3),
    (10, 12, 1, 1, 0xFF1B_455F),
    (11, 12, 5, 1, 0xFF14_1C29),
    (0, 13, 6, 1, 0xFF14_1C29),
    (6, 13, 2, 1, 0xFF37_9FA3),
    (8, 13, 2, 1, 0xFF1B_455F),
    (10, 13, 6, 1, 0xFF14_1C29),
    (1, 14, 14, 1, 0xFF14_1C29),
    (2, 15, 12, 1, 0xFF14_1C29),
];

/// The mark as 16×16 RGBA texels, rows from the top.
pub fn texels() -> [[u8; 4]; 256] {
    let side = usize::from(SIDE);
    let mut out = [[0; 4]; 256];
    for (x, y, w, h, argb) in MARK {
        let [a, r, g, b] = argb.to_be_bytes();
        for yy in y..y + h {
            for xx in x..x + w {
                out[usize::from(yy) * side + usize::from(xx)] = [r, g, b, a];
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_stays_in_its_square() {
        for (x, y, w, h, _) in MARK {
            assert!(w > 0 && h > 0 && x + w <= SIDE && y + h <= SIDE);
        }
        assert!(texels().iter().any(|t| t[3] == 255));
    }
}
