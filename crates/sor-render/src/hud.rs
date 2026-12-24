//! Crisp HUD words and numbers.
//!
//! The arena HUD's words ("Total", "Chain!", "Salvos!") and its digits are
//! pictures in two of the HUD's own textures, in the same Roman-capitals
//! style as the title menu: a light fill with a one-texel black outline,
//! the first capital larger and set lower than the rest, and old-style
//! figures. This redraws each of those letters and digits [`SCALE`] times
//! larger from Cinzel (SIL OFL; see `words`), each fitted to the box its
//! original fill occupies, with an outline of the same weight. The rest of
//! the texture (frames, bars, icons) is enlarged with bilinear filtering,
//! which matches how the GS samples the original. The sprites and their
//! texel rectangles stay the game's, so the HUD is laid out exactly as
//! before.
//!
//! A texture is recognised by the fill boxes of its letters, measured from
//! its pixels; anything else is left alone.

use ab_glyph::{Font, FontRef, PxScale};
use sor_gs::regs::psm;
use sor_gs::tex::Texture;

use super::words::{blur, pack, rgba};
use super::{thicken, HiRes, SCALE};

/// The face (SIL OFL 1.1; licence next to the file).
static FONT_TTF: &[u8] = include_bytes!("../assets/fonts/Cinzel-Bold.ttf");

/// One redrawn group: the rectangle it may draw in (the sprite's texel
/// rectangle, which holds nothing else), and its glyphs as fill boxes
/// (left, top, one past right, one past bottom) with their characters.
struct Group {
    area: (u32, u32, u32, u32),
    glyphs: &'static [(u32, u32, u32, u32, char)],
}

pub(super) struct Sheet {
    width: u32,
    height: u32,
    groups: &'static [Group],
}

/// Most texels the end of a letter's outline has outside its area.
const OUTLINE_END: usize = 16;

impl Sheet {
    /// Clears what enlarging spread from the old letters into the empty
    /// texels around their areas. The sprites reach a texel or two past the
    /// areas, so it showed as thin lines beside and under the new letters
    /// ("Talk", "Open").
    fn clear_fringe(&self, t: &Texture, out: &mut [u32]) {
        let (w, h) = (t.width as usize, t.height as usize);
        let mut letters = vec![false; w * h];
        for (x0, y0, x1, y1) in self.groups.iter().map(|g| g.area) {
            for y in y0 as usize..(y1 as usize).min(h) {
                letters[y * w + x0 as usize..y * w + (x1 as usize).min(w)].fill(true);
            }
        }
        let s = SCALE as usize;
        let mut ends = Vec::new();
        let around = |n: usize| {
            let (x, y) = (n % w, n / w);
            (y.saturating_sub(1)..(y + 2).min(h)).flat_map(move |ny| (x.saturating_sub(1)..(x + 2).min(w)).map(move |nx| ny * w + nx))
        };
        let drawn = |n: usize| t.texels[n] >> 24 != 0;
        // A few dark texels hanging off an area with nothing light among
        // them are the end of a letter's outline, not a picture of their own.
        let mut seen = letters.clone();
        for start in 0..w * h {
            if seen[start] || !drawn(start) {
                continue;
            }
            seen[start] = true;
            let (mut piece, mut i) = (vec![start], 0);
            while i < piece.len() {
                for n in around(piece[i]).filter(|&n| drawn(n)) {
                    if !std::mem::replace(&mut seen[n], true) {
                        piece.push(n);
                    }
                }
                i += 1;
            }
            let dark = |c: u32| [c, c >> 8, c >> 16].iter().all(|v| v & 0xff < 48);
            if piece.len() <= OUTLINE_END && piece.iter().all(|&n| dark(t.texels[n])) && piece.iter().any(|&n| around(n).any(|m| letters[m] && drawn(m))) {
                ends.extend(piece);
            }
        }
        for n in ends {
            letters[n] = true;
            for row in (n / w) * s..(n / w + 1) * s {
                out[(row * w + n % w) * s..(row * w + n % w + 1) * s].fill(0);
            }
        }
        for y in 0..h {
            for x in 0..w {
                if letters[y * w + x] || drawn(y * w + x) {
                    continue;
                }
                // Next to a letter, and to nothing else that is drawn.
                let by_letter = around(y * w + x).any(|n| letters[n]);
                let by_art = around(y * w + x).any(|n| !letters[n] && drawn(n));
                if by_letter && !by_art {
                    for row in y * s..(y + 1) * s {
                        out[row * w * s + x * s..row * w * s + (x + 1) * s].fill(0);
                    }
                }
            }
        }
    }
}

/// A digit: its 16x24 cell (cells run 1 to 5, then 6 to 0, from (48, 128))
/// and its fill box.
const fn digit(cell: u32, glyph: &'static [(u32, u32, u32, u32, char)]) -> Group {
    let (x, y) = (48 + 16 * (cell % 5), 128 + 24 * (cell / 5));
    Group { area: (x, y, x + 16, y + 24), glyphs: glyph }
}

/// The HUD sheet with "Salvos!" and the digits (256x256).
const SALVOS: Sheet = Sheet {
    width: 256,
    height: 256,
    groups: &[
        Group {
            area: (168, 24, 256, 56),
            glyphs: &[
                (171, 28, 183, 52, 'S'),
                (184, 32, 196, 48, 'A'),
                (198, 33, 208, 48, 'L'),
                (207, 32, 220, 48, 'V'),
                (219, 32, 233, 48, 'O'),
                (234, 32, 243, 48, 'S'),
                (247, 29, 250, 48, '!'),
            ],
        },
        digit(0, &[(53, 132, 59, 146, '1')]),
        digit(1, &[(67, 131, 77, 146, '2')]),
        digit(2, &[(84, 132, 93, 148, '3')]),
        digit(3, &[(99, 131, 110, 148, '4')]),
        digit(4, &[(115, 131, 126, 149, '5')]),
        digit(5, &[(51, 154, 60, 172, '6')]),
        digit(6, &[(67, 154, 77, 173, '7')]),
        digit(7, &[(83, 154, 92, 172, '8')]),
        digit(8, &[(98, 155, 110, 173, '9')]),
        digit(9, &[(115, 156, 126, 171, '0')]),
        // The coin and arrow counters' "x", and "/".
        Group { area: (239, 80, 256, 96), glyphs: &[(242, 83, 253, 94, 'X')] },
        Group { area: (41, 233, 56, 254), glyphs: &[(43, 235, 54, 252, '/')] },
    ],
};

/// The HUD sheet with "Total" and "Chain!" (256x128).
const TOTAL: Sheet = Sheet {
    width: 256,
    height: 128,
    groups: &[
        Group {
            area: (200, 80, 256, 104),
            glyphs: &[
                (204, 82, 216, 102, 'T'),
                (215, 85, 226, 98, 'O'),
                (226, 86, 234, 98, 'T'),
                (234, 86, 243, 98, 'A'),
                (244, 86, 252, 98, 'L'),
            ],
        },
        Group {
            area: (192, 104, 256, 128),
            glyphs: &[
                (195, 106, 206, 126, 'C'),
                (208, 110, 218, 122, 'H'),
                (220, 110, 229, 122, 'A'),
                (231, 110, 235, 122, 'I'),
                (238, 110, 248, 122, 'N'),
                (251, 107, 254, 122, '!'),
            ],
        },
    ],
};

/// The HUD's letter sheet (256x256, 4-bit): capitals A to Z in six sizes,
/// digits, "( ) ? ! & - + /" and the words "KEY" and "RUDIS". The arena's
/// bonus and combo names ("First Strike", "Hit Fury", "Rest In Peace")
/// are set letter by letter from it. Each letter is its own group, its
/// area its fill box grown by the outline and cut halfway to a
/// neighbour's; the two words are one group each, their letters touching.
/// The big "1"s are serif capital I's on the sheet, so they are drawn as I.
const LETTERS: Sheet = Sheet {
    width: 256,
    height: 256,
    groups: &[
        Group { area: (0, 2, 10, 13), glyphs: &[(2, 4, 8, 11, 'A')] },
        Group { area: (16, 2, 26, 13), glyphs: &[(18, 4, 24, 11, 'B')] },
        Group { area: (33, 2, 43, 13), glyphs: &[(35, 4, 41, 11, 'C')] },
        Group { area: (48, 2, 59, 13), glyphs: &[(50, 4, 57, 11, 'D')] },
        Group { area: (64, 2, 73, 13), glyphs: &[(66, 4, 71, 11, 'E')] },
        Group { area: (80, 2, 89, 13), glyphs: &[(82, 4, 87, 11, 'F')] },
        Group { area: (96, 2, 107, 13), glyphs: &[(98, 4, 105, 11, 'G')] },
        Group { area: (112, 2, 122, 13), glyphs: &[(114, 4, 120, 11, 'H')] },
        Group { area: (129, 2, 135, 13), glyphs: &[(131, 4, 133, 11, 'I')] },
        Group { area: (136, 1, 144, 15), glyphs: &[(138, 3, 142, 13, 'J')] },
        Group { area: (144, 2, 155, 13), glyphs: &[(146, 4, 153, 11, 'K')] },
        Group { area: (161, 2, 170, 13), glyphs: &[(163, 4, 168, 11, 'L')] },
        Group { area: (176, 2, 189, 13), glyphs: &[(178, 4, 187, 11, 'M')] },
        Group { area: (192, 2, 203, 13), glyphs: &[(194, 4, 201, 11, 'N')] },
        Group { area: (208, 1, 221, 13), glyphs: &[(210, 3, 219, 11, 'O')] },
        Group { area: (225, 1, 234, 13), glyphs: &[(227, 3, 232, 11, 'P')] },
        Group { area: (240, 1, 252, 14), glyphs: &[(242, 3, 250, 12, 'Q')] },
        Group { area: (0, 17, 11, 29), glyphs: &[(2, 19, 9, 27, 'R')] },
        Group { area: (16, 17, 26, 29), glyphs: &[(18, 19, 24, 27, 'S')] },
        Group { area: (32, 17, 42, 29), glyphs: &[(34, 19, 40, 27, 'T')] },
        Group { area: (49, 17, 59, 29), glyphs: &[(51, 19, 57, 27, 'U')] },
        Group { area: (65, 17, 76, 29), glyphs: &[(67, 19, 74, 27, 'V')] },
        Group { area: (80, 17, 93, 28), glyphs: &[(82, 19, 91, 26, 'W')] },
        Group { area: (96, 17, 107, 29), glyphs: &[(98, 19, 105, 27, 'X')] },
        Group { area: (112, 17, 122, 29), glyphs: &[(114, 19, 120, 27, 'Y')] },
        Group { area: (129, 17, 139, 29), glyphs: &[(131, 19, 137, 27, 'Z')] },
        Group { area: (144, 17, 151, 31), glyphs: &[(146, 19, 149, 29, '(')] },
        Group { area: (153, 17, 160, 31), glyphs: &[(155, 19, 158, 29, ')')] },
        Group { area: (161, 19, 171, 37), glyphs: &[(163, 21, 169, 35, '?')] },
        Group { area: (177, 20, 184, 37), glyphs: &[(179, 22, 182, 35, '!')] },
        Group { area: (184, 17, 200, 37), glyphs: &[(186, 19, 198, 35, 'Y')] },
        Group { area: (208, 17, 225, 37), glyphs: &[(210, 19, 223, 35, 'Z')] },
        Group { area: (233, 17, 253, 38), glyphs: &[(235, 19, 251, 36, '&')] },
        Group { area: (1, 32, 10, 38), glyphs: &[(3, 34, 8, 36, '-')] },
        Group { area: (1, 40, 14, 56), glyphs: &[(3, 42, 12, 54, 'A')] },
        Group { area: (17, 39, 28, 56), glyphs: &[(19, 41, 26, 54, 'B')] },
        Group { area: (32, 39, 45, 56), glyphs: &[(34, 41, 43, 54, 'C')] },
        Group { area: (49, 39, 62, 56), glyphs: &[(51, 41, 60, 54, 'D')] },
        Group { area: (64, 39, 75, 56), glyphs: &[(66, 41, 73, 54, 'E')] },
        Group { area: (81, 39, 92, 56), glyphs: &[(83, 41, 90, 54, 'F')] },
        Group { area: (97, 39, 109, 56), glyphs: &[(99, 41, 107, 54, 'G')] },
        Group { area: (112, 39, 124, 56), glyphs: &[(114, 41, 122, 54, 'H')] },
        Group { area: (129, 39, 136, 56), glyphs: &[(131, 41, 134, 54, 'I')] },
        Group { area: (136, 39, 146, 57), glyphs: &[(138, 41, 144, 55, 'J')] },
        Group { area: (153, 40, 166, 56), glyphs: &[(155, 42, 164, 54, 'K')] },
        Group { area: (169, 39, 179, 56), glyphs: &[(171, 41, 177, 54, 'L')] },
        Group { area: (184, 39, 198, 56), glyphs: &[(186, 41, 196, 54, 'M')] },
        Group { area: (200, 39, 213, 56), glyphs: &[(202, 41, 211, 54, 'N')] },
        Group { area: (216, 40, 232, 55), glyphs: &[(218, 42, 230, 53, 'O')] },
        Group { area: (233, 39, 244, 56), glyphs: &[(235, 41, 242, 54, 'P')] },
        Group { area: (169, 57, 185, 77), glyphs: &[(171, 59, 183, 75, 'A')] },
        Group { area: (193, 57, 207, 77), glyphs: &[(195, 59, 205, 75, 'B')] },
        Group { area: (217, 57, 233, 77), glyphs: &[(219, 59, 231, 75, 'C')] },
        Group { area: (1, 60, 16, 78), glyphs: &[(3, 62, 14, 76, 'Q')] },
        Group { area: (16, 60, 30, 76), glyphs: &[(18, 62, 28, 74, 'R')] },
        Group { area: (33, 64, 43, 80), glyphs: &[(35, 66, 41, 78, 'S')] },
        Group { area: (48, 63, 61, 80), glyphs: &[(50, 65, 59, 78, 'T')] },
        Group { area: (65, 63, 77, 80), glyphs: &[(67, 65, 75, 78, 'U')] },
        Group { area: (81, 63, 95, 80), glyphs: &[(83, 65, 93, 78, 'V')] },
        Group { area: (97, 64, 114, 80), glyphs: &[(99, 66, 112, 78, 'W')] },
        Group { area: (121, 64, 133, 80), glyphs: &[(123, 66, 131, 78, 'X')] },
        Group { area: (137, 63, 149, 80), glyphs: &[(139, 65, 147, 78, 'Y')] },
        Group { area: (153, 64, 164, 80), glyphs: &[(155, 66, 162, 78, 'Z')] },
        Group { area: (0, 81, 18, 101), glyphs: &[(2, 83, 16, 99, 'D')] },
        Group { area: (25, 81, 39, 101), glyphs: &[(27, 83, 37, 99, 'E')] },
        Group { area: (49, 81, 63, 101), glyphs: &[(51, 83, 61, 99, 'F')] },
        Group { area: (73, 81, 88, 101), glyphs: &[(75, 83, 86, 99, 'G')] },
        Group { area: (97, 81, 114, 101), glyphs: &[(99, 83, 112, 99, 'H')] },
        Group { area: (120, 81, 130, 101), glyphs: &[(122, 83, 128, 99, 'I')] },
        Group { area: (136, 81, 148, 104), glyphs: &[(138, 83, 146, 102, 'J')] },
        Group { area: (153, 81, 169, 101), glyphs: &[(155, 83, 167, 99, 'K')] },
        Group { area: (177, 81, 192, 101), glyphs: &[(179, 83, 190, 99, 'L')] },
        Group { area: (201, 81, 221, 101), glyphs: &[(203, 83, 219, 99, 'M')] },
        Group { area: (232, 81, 251, 101), glyphs: &[(234, 83, 249, 99, 'N')] },
        Group { area: (0, 104, 19, 125), glyphs: &[(2, 106, 17, 123, 'O')] },
        Group { area: (25, 105, 39, 125), glyphs: &[(27, 107, 37, 123, 'P')] },
        Group { area: (49, 104, 69, 128), glyphs: &[(51, 106, 67, 126, 'Q')] },
        Group { area: (80, 104, 97, 125), glyphs: &[(82, 106, 95, 123, 'R')] },
        Group { area: (105, 104, 119, 125), glyphs: &[(107, 106, 117, 123, 'S')] },
        Group { area: (128, 105, 143, 125), glyphs: &[(130, 107, 141, 123, 'T')] },
        Group { area: (153, 105, 170, 125), glyphs: &[(155, 107, 168, 123, 'U')] },
        Group { area: (177, 105, 195, 125), glyphs: &[(179, 107, 193, 123, 'V')] },
        Group { area: (201, 105, 221, 125), glyphs: &[(203, 107, 219, 123, 'W')] },
        Group { area: (232, 105, 250, 125), glyphs: &[(234, 107, 248, 123, 'X')] },
        Group { area: (25, 128, 43, 159), glyphs: &[(27, 130, 41, 157, 'B')] },
        Group { area: (49, 128, 68, 159), glyphs: &[(51, 130, 66, 157, 'C')] },
        Group { area: (73, 128, 94, 159), glyphs: &[(75, 130, 92, 157, 'D')] },
        Group { area: (145, 128, 163, 159), glyphs: &[(147, 130, 161, 157, 'G')] },
        Group { area: (233, 128, 249, 159), glyphs: &[(235, 130, 247, 157, 'L')] },
        Group { area: (96, 129, 114, 159), glyphs: &[(98, 131, 112, 157, 'E')] },
        Group { area: (121, 129, 137, 159), glyphs: &[(123, 131, 135, 157, 'F')] },
        Group { area: (169, 129, 187, 159), glyphs: &[(171, 131, 185, 157, 'H')] },
        Group { area: (192, 129, 203, 159), glyphs: &[(194, 131, 201, 157, 'I')] },
        Group { area: (0, 130, 23, 159), glyphs: &[(2, 132, 21, 157, 'A')] },
        Group { area: (209, 130, 229, 159), glyphs: &[(211, 132, 227, 157, 'K')] },
        Group { area: (81, 160, 98, 191), glyphs: &[(83, 162, 96, 189, 'P')] },
        Group { area: (1, 161, 24, 191), glyphs: &[(3, 163, 22, 189, 'M')] },
        Group { area: (24, 161, 46, 191), glyphs: &[(26, 163, 44, 189, 'N')] },
        Group { area: (48, 161, 72, 190), glyphs: &[(50, 163, 70, 188, 'O')] },
        Group { area: (105, 161, 127, 192), glyphs: &[(107, 163, 125, 190, 'R')] },
        Group { area: (129, 161, 145, 191), glyphs: &[(131, 163, 143, 189, 'S')] },
        Group { area: (152, 161, 174, 191), glyphs: &[(154, 163, 172, 189, 'T')] },
        Group { area: (177, 161, 197, 191), glyphs: &[(179, 163, 195, 189, 'U')] },
        Group { area: (201, 161, 223, 191), glyphs: &[(203, 163, 221, 189, 'V')] },
        Group { area: (225, 162, 254, 191), glyphs: &[(227, 164, 252, 189, 'W')] },
        Group { area: (1, 195, 19, 223), glyphs: &[(3, 197, 17, 221, 'X')] },
        Group { area: (24, 192, 44, 223), glyphs: &[(26, 194, 42, 221, 'Y')] },
        Group { area: (192, 192, 208, 226), glyphs: &[(194, 194, 206, 224, 'J')] },
        Group { area: (48, 193, 66, 223), glyphs: &[(50, 195, 64, 221, 'Z')] },
        Group { area: (88, 193, 109, 222), glyphs: &[(90, 195, 107, 220, '2')] },
        Group { area: (209, 193, 235, 227), glyphs: &[(211, 195, 233, 225, 'Q')] },
        Group { area: (73, 194, 87, 222), glyphs: &[(75, 196, 85, 220, 'I')] },
        Group { area: (112, 193, 142, 215), glyphs: &[(114, 195, 126, 213, 'K'), (125, 198, 132, 209, 'E'), (133, 198, 140, 209, 'Y')] },
        Group { area: (144, 193, 191, 215), glyphs: &[(146, 195, 158, 213, 'R'), (157, 198, 166, 210, 'U'), (168, 198, 176, 210, 'D'), (177, 199, 181, 210, 'I'), (182, 198, 189, 210, 'S')] },
        Group { area: (243, 192, 252, 224), glyphs: &[(245, 194, 250, 222, '!')] },
        Group { area: (2, 226, 15, 252), glyphs: &[(4, 228, 14, 250, 'I')] },
        Group { area: (15, 226, 36, 252), glyphs: &[(15, 228, 34, 250, 'O')] },
        Group { area: (41, 226, 60, 255), glyphs: &[(43, 228, 58, 253, '3')] },
        Group { area: (65, 224, 90, 255), glyphs: &[(67, 226, 88, 253, '4')] },
        Group { area: (97, 225, 118, 255), glyphs: &[(99, 227, 116, 253, '8')] },
        Group { area: (121, 226, 128, 238), glyphs: &[(123, 228, 126, 236, '1')] },
        Group { area: (136, 226, 147, 238), glyphs: &[(138, 228, 145, 236, '2')] },
        Group { area: (152, 226, 162, 239), glyphs: &[(154, 228, 160, 237, '3')] },
        Group { area: (169, 226, 180, 240), glyphs: &[(171, 228, 178, 238, '4')] },
        Group { area: (121, 242, 132, 256), glyphs: &[(123, 244, 130, 254, '5')] },
        Group { area: (136, 240, 147, 255), glyphs: &[(138, 242, 145, 253, '6')] },
        Group { area: (153, 240, 164, 256), glyphs: &[(155, 242, 162, 254, '7')] },
        Group { area: (169, 240, 179, 255), glyphs: &[(171, 242, 177, 253, '8')] },
        Group { area: (184, 242, 196, 256), glyphs: &[(186, 244, 194, 254, '9')] },
        Group { area: (200, 242, 211, 255), glyphs: &[(202, 244, 209, 253, '0')] },
        Group { area: (235, 242, 245, 255), glyphs: &[(237, 244, 243, 253, '/')] },
        Group { area: (218, 243, 229, 254), glyphs: &[(220, 245, 227, 252, '+')] },
    ],
};

const SHEETS: [&Sheet; 3] = [&SALVOS, &TOTAL, &LETTERS];

/// Outline width, in original texels (the game's is one texel, drawn hard
/// and then softened by bilinear filtering).
const RIM: f32 = 1.0;

/// Extra stroke weight, in original texels on each side (the game's
/// letters are heavier than Cinzel Bold).
const BOLD: f32 = 0.3;

/// How far the font's ink sits inside a measured fill box, in texels (the
/// box includes the fill's antialiased edge).
const INSET: f32 = 0.3;

pub(crate) struct HudSwap {
    font: FontRef<'static>,
}

impl Default for HudSwap {
    fn default() -> Self {
        Self::new()
    }
}

/// Most of a sheet's letter areas that may be fill. A letter fills under
/// half of its box and less of its area; a picture that is light all over
/// (the pause menu's parchment) fills them completely, and would pass for
/// any sheet by its boxes' edges alone.
const MAX_FILLED: f32 = 0.7;

/// Light, solid texel: part of a letter's fill.
fn is_fill(c: u32) -> bool {
    let [r, g, b, a] = rgba(c);
    r.max(g).max(b) > 90.0 && a > 40.0
}

impl HudSwap {
    pub fn new() -> Self {
        HudSwap {
            font: FontRef::try_from_slice(FONT_TTF).expect("bundled font"),
        }
    }

    /// Which of the HUD sheets `t` is, if any: every glyph's fill reaches
    /// all four sides of its box. (The 8-bit sheets and the 4-bit letter
    /// sheet are told apart by those boxes too.)
    pub(super) fn recognise(t: &Texture) -> Option<&'static Sheet> {
        if !matches!(t.tex0.psm(), psm::T8 | psm::T8H | psm::T4 | psm::T4HL | psm::T4HH) {
            return None;
        }
        SHEETS.into_iter().find(|s| {
            s.width == t.width
                && s.height == t.height
                && s.groups.iter().all(|g| {
                    g.glyphs.iter().all(|&(x0, y0, x1, y1, _)| {
                        let fill = |x: u32, y: u32| is_fill(t.texels[(y * t.width + x) as usize]);
                        let row = |y: u32| (x0..x1).any(|x| fill(x, y));
                        let col = |x: u32| (y0..y1).any(|y| fill(x, y));
                        row(y0) && row(y1 - 1) && col(x0) && col(x1 - 1)
                    })
                })
                && Self::filled(t, s) < MAX_FILLED
        })
    }

    /// How much of the sheet's letter areas is fill in `t`, 0 to 1.
    fn filled(t: &Texture, s: &Sheet) -> f32 {
        let (mut fill, mut all) = (0u32, 0u32);
        for (x0, y0, x1, y1) in s.groups.iter().map(|g| g.area) {
            for y in y0..y1 {
                let row = (y * t.width) as usize;
                fill += t.texels[row + x0 as usize..row + x1 as usize].iter().filter(|c| is_fill(**c)).count() as u32;
            }
            all += (x1 - x0) * (y1 - y0);
        }
        fill as f32 / all.max(1) as f32
    }

    /// Draws `t`'s words and digits into `out`, a copy of `t` at [`SCALE`]
    /// made by another redraw (`hud_art`).
    pub(crate) fn paint_over(t: &Texture, out: &mut [u32]) {
        let Some(sheet) = Self::recognise(t) else { return };
        let swap = Self::new();
        sheet.clear_fringe(t, out);
        for g in sheet.groups {
            swap.group(t, out, t.width * SCALE, t.height * SCALE, g);
        }
    }

    pub fn build(&self, t: &Texture) -> Option<HiRes> {
        let sheet = Self::recognise(t)?;
        let s = SCALE;
        let (w, h) = (t.width * s, t.height * s);
        let mut out = upscale_bilinear(t, s);
        sheet.clear_fringe(t, &mut out);
        for g in sheet.groups {
            self.group(t, &mut out, w, h, g);
        }
        Some(HiRes {
            id: t.id ^ 0x6875_6400_0000_0000 ^ s as u64,
            width: w,
            height: h,
            texels: out,
            levels: Default::default(),
        })
    }

    fn group(&self, t: &Texture, out: &mut [u32], w: u32, _h: u32, g: &Group) {
        let s = SCALE as f32;
        let (ax0, ay0, ax1, ay1) = g.area;
        let px = |x: u32, y: u32| rgba(t.texels[(y * t.width + x) as usize]);
        let lum = |c: [f32; 4]| c[0].max(c[1]).max(c[2]);
        // Colours from the original: the fill row by row (the game's
        // letters are shaded top to bottom) and the outline.
        let cells: Vec<(u32, u32, [f32; 4])> = (ay0..ay1)
            .flat_map(|y| (ax0..ax1).map(move |x| (x, y)))
            .map(|(x, y)| (x, y, px(x, y)))
            .filter(|c| c.2[3] > 40.0)
            .collect();
        let max_l = cells.iter().map(|c| lum(c.2)).fold(0.0, f32::max);
        let max_a = cells.iter().map(|c| c.2[3]).fold(0.0, f32::max);
        if max_l <= 0.0 {
            return;
        }
        let mean = |v: &mut dyn Iterator<Item = [f32; 4]>| {
            let (mut m, mut n) = ([0f32; 4], 0usize);
            for c in v {
                for k in 0..4 {
                    m[k] += c[k];
                }
                n += 1;
            }
            (n > 0).then(|| m.map(|x| x / n as f32))
        };
        let bright = |c: &&(u32, u32, [f32; 4])| lum(c.2) >= max_l * 0.7;
        let all_fill = mean(&mut cells.iter().filter(bright).map(|c| c.2)).unwrap_or([255.0; 4]);
        // Rows are averaged over a few neighbours, so the shading stays a
        // smooth gradient.
        let row_fill: Vec<[f32; 3]> = (ay0..ay1)
            .map(|y| {
                let near = |c: &&(u32, u32, [f32; 4])| c.1 + 3 >= y && c.1 <= y + 3;
                let n = cells.iter().filter(bright).filter(near).count();
                let m = if n >= 4 { mean(&mut cells.iter().filter(bright).filter(near).map(|c| c.2)) } else { None };
                let m = m.unwrap_or(all_fill);
                [m[0], m[1], m[2]]
            })
            .collect();
        let dark = mean(&mut cells.iter().filter(|c| lum(c.2) < max_l * 0.12).map(|c| c.2)).unwrap_or([0.0; 4]);

        // Coverage of the new letters over the area, at high resolution.
        let (cw, chh) = (((ax1 - ax0) as f32 * s) as usize, ((ay1 - ay0) as f32 * s) as usize);
        let mut cov = vec![0f32; cw * chh];
        for &(x0, y0, x1, y1, ch) in g.glyphs {
            let id = self.font.glyph_id(ch);
            let Some(probe) = self.font.outline_glyph(id.with_scale(PxScale::from(1000.0))) else {
                continue;
            };
            let pb = probe.px_bounds();
            let (bx0, by0) = ((x0 as f32 + INSET - ax0 as f32) * s, (y0 as f32 + INSET - ay0 as f32) * s);
            let (bw, bh) = ((x1 - x0) as f32 - 2.0 * INSET, (y1 - y0) as f32 - 2.0 * INSET);
            let scale = PxScale {
                x: 1000.0 * bw * s / pb.width(),
                y: 1000.0 * bh * s / pb.height(),
            };
            let Some(gl) = self.font.outline_glyph(id.with_scale(scale)) else {
                continue;
            };
            let b = gl.px_bounds();
            // Place the ink box on the fill box (sub-pixel, through the
            // glyph position).
            let gl = self
                .font
                .outline_glyph(id.with_scale_and_position(scale, ab_glyph::point(bx0 - b.min.x, by0 - b.min.y)))
                .unwrap_or(gl);
            let b = gl.px_bounds();
            gl.draw(|gx, gy, v| {
                let x = b.min.x as i64 + gx as i64;
                let y = b.min.y as i64 + gy as i64;
                if x >= 0 && y >= 0 && (x as usize) < cw && (y as usize) < chh {
                    let c = &mut cov[y as usize * cw + x as usize];
                    *c = (*c + v).min(1.0);
                }
            });
        }
        let bold = (BOLD * s).round() as usize;
        if bold > 0 {
            cov = blur(&thicken(&cov, cw, chh, bold), cw, chh, 1);
        }
        let ring = blur(&thicken(&cov, cw, chh, (RIM * s).round() as usize), cw, chh, (RIM * s * 0.25).round() as usize);

        // Replace the area: transparent black, then the new letters.
        for y in 0..chh {
            for x in 0..cw {
                let (tx, ty) = (ax0 as usize * SCALE as usize + x, ay0 as usize * SCALE as usize + y);
                let f = cov[y * cw + x];
                let o = ring[y * cw + x].max(f);
                // Between row centres, blended (no bands).
                let fy = ((y as f32 + 0.5) / s - 0.5).clamp(0.0, (row_fill.len() - 1) as f32);
                let (r0, r1) = (fy.floor() as usize, (fy.ceil() as usize).min(row_fill.len() - 1));
                let fc: [f32; 3] = std::array::from_fn(|i| row_fill[r0][i] + (row_fill[r1][i] - row_fill[r0][i]) * fy.fract());
                let c = if o <= 0.0 {
                    [0.0; 4]
                } else {
                    let k = f / o;
                    let mut c = [0f32; 4];
                    for i in 0..3 {
                        c[i] = fc[i] * k + dark[i] * (1.0 - k);
                    }
                    c[3] = max_a * o;
                    c
                };
                out[ty * w as usize + tx] = pack(c);
            }
        }
    }
}

/// Enlarges `t` `s` times with bilinear filtering (texel centres, edges
/// clamped), as the GS would sample it.
pub(crate) fn upscale_bilinear(t: &Texture, s: u32) -> Vec<u32> {
    let (tw, th) = (t.width as usize, t.height as usize);
    let (w, h) = (tw * s as usize, th * s as usize);
    let src: Vec<[f32; 4]> = t.texels.iter().map(|&v| rgba(v)).collect();
    // Per output coordinate: the two source indices and the weight.
    let taps = |n: usize, len: usize| -> Vec<(usize, usize, f32)> {
        (0..n)
            .map(|i| {
                let u = (i as f32 + 0.5) / s as f32 - 0.5;
                let f = u.floor();
                let a = (f.max(0.0) as usize).min(len - 1);
                let b = ((f + 1.0).max(0.0) as usize).min(len - 1);
                (a, b, u - f)
            })
            .collect()
    };
    let (xs, ys) = (taps(w, tw), taps(h, th));
    let mut out = vec![0u32; w * h];
    for (y, &(y0, y1, fy)) in ys.iter().enumerate() {
        for (x, &(x0, x1, fx)) in xs.iter().enumerate() {
            let p = |xx: usize, yy: usize| src[yy * tw + xx];
            let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
            let mut v = [0f32; 4];
            for k in 0..4 {
                let top = a[k] + (b[k] - a[k]) * fx;
                let bot = c[k] + (d[k] - c[k]) * fx;
                v[k] = top + (bot - top) * fy;
            }
            out[y * w + x] = pack(v);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_gs::regs::Tex0;

    fn picture(texel: impl Fn(u32, u32) -> u32) -> Texture {
        let texels = (0..256 * 256).map(|i| texel(i % 256, i / 256)).collect();
        Texture { id: 1, width: 256, height: 256, texels, tex0: Tex0(u64::from(psm::T4) << 20) }
    }

    #[test]
    fn a_plain_light_picture_is_no_letter_sheet() {
        // The pause menu's parchment: light and solid all over.
        assert!(HudSwap::recognise(&picture(|x, y| 0x8060_80a0 + (x ^ y) % 8)).is_none());
        // Outlines of the digits' and "Salvos!" boxes on a clear sheet.
        let boxes = |x: u32, y: u32| {
            SALVOS.groups.iter().flat_map(|g| g.glyphs).any(|&(x0, y0, x1, y1, _)| {
                (x0..x1).contains(&x) && (y0..y1).contains(&y) && (x == x0 || x == x1 - 1 || y == y0 || y == y1 - 1)
            })
        };
        assert!(HudSwap::recognise(&picture(|x, y| if boxes(x, y) { 0x80ff_ffff } else { 0 })).is_some());
    }

    #[test]
    fn nothing_of_the_old_letters_is_left_around_the_new() {
        // Each area solid to its edges, as the game's outlines are.
        let areas = |x: u32, y: u32| SALVOS.groups.iter().any(|g| (g.area.0..g.area.2).contains(&x) && (g.area.1..g.area.3).contains(&y));
        // Something else drawn three texels off "Salvos!".
        let art = |x: u32, y: u32| x == 164 && (30..50).contains(&y);
        let t = picture(|x, y| if areas(x, y) || art(x, y) { 0x80ff_ffff } else { 0 });
        let mut out = upscale_bilinear(&t, SCALE);
        let before = out.clone();
        SALVOS.clear_fringe(&t, &mut out);
        let at = |v: &[u32], x: u32, y: u32| v[((y * SCALE + 4) * 256 * SCALE + x * SCALE + SCALE - 1) as usize];
        assert_ne!(at(&before, 167, 40), 0, "enlarging spreads the letter");
        assert_eq!(at(&out, 167, 40), 0);
        assert_eq!(at(&out, 163, 40), at(&before, 163, 40), "other pictures keep their edges");
        assert_eq!(at(&out, 200, 40), at(&before, 200, 40));
    }

    /// Redraws a dumped sheet for checking by eye: SOR_HUD_SHEET = raw
    /// RGBA8 file named `<id>_<w>x<h>_p<psm hex>.rgba`; writes `<file>.hires`
    /// (RGBA8, SCALE times larger).
    #[test]
    #[ignore]
    fn redraw_dumped_sheet() {
        let path = std::env::var("SOR_HUD_SHEET").expect("SOR_HUD_SHEET");
        let name = std::path::Path::new(&path).file_stem().unwrap().to_string_lossy().into_owned();
        let parts: Vec<&str> = name.split('_').collect();
        let (w, h) = parts[1].split_once('x').unwrap();
        let psm = u64::from_str_radix(parts[2].trim_start_matches('p'), 16).unwrap();
        let raw = std::fs::read(&path).unwrap();
        let t = Texture {
            id: 1,
            width: w.parse().unwrap(),
            height: h.parse().unwrap(),
            texels: raw.chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect(),
            tex0: Tex0(psm << 20),
        };
        let hi = HudSwap::new().build(&t).expect("sheet not recognised");
        let out: Vec<u8> = hi.texels.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(format!("{path}.hires"), out).unwrap();
    }
}
