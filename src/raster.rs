//! Fixed-size pixels for the isolated worker and the trusted desktop controller.
//! A tile describes local display slots. It grants no network or filesystem access.

use crate::network::{Dispatch, MAX_REDIRECTS};
use crate::Verdict;
use std::io;

/// Allowed media labels, ordered like the five ordinary sites in the panel.
pub const MEDIA: &[u8; 5] = b"JCASN";

fn check(condition: bool) -> io::Result<()> {
    condition
        .then_some(())
        .ok_or(io::ErrorKind::InvalidData.into())
}

pub(crate) fn grants([media, tracker, manual]: [Dispatch; 3]) -> io::Result<u8> {
    let revision = media.decision.revision;
    check(
        revision.is_some_and(|id| id > 0)
            && tracker.decision.revision == revision
            && manual.decision.revision == revision
            && media.decision.verdict == Verdict::Allow
            && (1..=1 + MAX_REDIRECTS).contains(&media.attempts)
            && manual.decision.verdict == Verdict::BlockManual
            && manual.attempts == 0,
    )?;
    match (tracker.decision.verdict, tracker.attempts) {
        (Verdict::BlockTracker, 0) => Ok(1),
        (Verdict::Paused, 1) => Ok(3),
        _ => Err(io::Error::other("Invalid tracker result")),
    }
}

pub(crate) fn verify_tile(tile: &[u8; 64], site: u8, mask: u8) -> io::Result<()> {
    check(MEDIA.contains(&site) && matches!(mask, 1 | 3))?;
    let t = if mask == 3 { b'T' } else { site };
    for (y, row) in tile.chunks_exact(8).enumerate() {
        let expected = if y == 0 || y == 7 {
            [site; 8]
        } else {
            [site, b'M', b'M', b'M', b'M', t, t, site]
        };
        check(row == expected)?;
    }
    Ok(())
}

/// Paint only the fixed media and optional tracker slots. There is no slot
/// for the manual deny and the worker cannot change the site or mask.
pub fn paint(site: u8, grants: u8) -> io::Result<[u8; 64]> {
    check(MEDIA.contains(&site) && matches!(grants, 1 | 3))?;
    let mut tile = [site; 64];
    for y in 1..7 {
        for x in 1..7 {
            tile[8 * y + x] = if x < 5 {
                b'M'
            } else if grants == 3 {
                b'T'
            } else {
                site
            };
        }
    }
    Ok(tile)
}

const WIDTH: usize = 350;
const HEIGHT: usize = 100;
const SHORE: i32 = 65;

// A fixed set of peaks. Each column has a lit face, a shaded face and
// a snow line. The sun, ranges and reflections move with the selected view.
fn mountain(x: i32) -> (i32, i32, i32) {
    let mut ridge = (SHORE, 0, 0);
    for (peak, summit, slope) in [
        (13, 30, 52),
        (62, 18, 68),
        (93, 26, 50),
        (116, 10, 78),
        (145, 28, 62),
        (180, 39, 61),
        (224, 52, 48),
        (258, 30, 63),
        (280, 34, 71),
        (313, 15, 73),
        (339, 28, 54),
    ] {
        let dx = x - peak;
        let height = summit + dx.abs() * slope / 100;
        if height < ridge.0 {
            ridge = (height, summit, dx);
        }
    }
    ridge
}

fn sky(x: i32, y: i32, sun: i32, altitude: i32) -> u8 {
    let distance = (x - sun).pow(2) + (y - altitude).pow(2);
    match distance {
        0..=324 => b'E',
        325..=400 => b'F',
        401..=1089 => b'D',
        _ if (y == 12 && (4..40).contains(&x))
            || (y == 13 && (18..56).contains(&x))
            || (y == 21 && (151..185).contains(&x)) =>
        {
            b'D'
        }
        _ if y < 9 => b'A',
        _ if y < 21 => b'B',
        _ if y < 34 => b'C',
        _ => b'D',
    }
}

// Read only previously painted sky and mountain rows, never another frame.
// Small horizontal ripples keep the warmer sun path distinct from the lake.
fn lake(pixels: &[u8], x: usize, y: i32, sun: i32) -> u8 {
    let depth = y - SHORE;
    let ripple = (y * 17 + y * y) % 13 - 6;
    let reflection = (x as i32 - sun + ripple).abs();
    if reflection < 9 + depth / 3 {
        return if depth % 3 == 0 { b'E' } else { b'F' };
    }
    if reflection < 25 + depth / 3 {
        return b'D';
    }
    let row = (SHORE - 1 - depth - ripple / 2).clamp(0, SHORE - 1) as usize;
    match pixels[row * WIDTH + x] {
        b'J'..=b'N' => b'J',
        b'H'..=b'I' => b'O',
        _ => b'P',
    }
}

/// Expand the media slot into a bounded top-down 350 x 100 palette image.
/// Only the matched HTTPS label selects the scene. The tracker slot has no
/// effect on the media pixels. Neither a URL nor a decoder is involved.
pub fn landscape(tile: &[u8; 64], media: u8) -> io::Result<Vec<u8>> {
    verify_tile(tile, media, if tile[13] == b'T' { 3 } else { 1 })?;
    let (shift, sun, altitude, mirror) = match media {
        b'J' => (0, 214, 27, false),
        b'C' => (15, 213, 20, true),
        b'A' => (-20, 169, 31, false),
        b'S' => (-9, 230, 29, true),
        b'N' => (20, 209, 20, false),
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    let mut pixels = vec![b'A'; WIDTH * HEIGHT];
    let reflection = if mirror { 349 - sun } else { sun };
    for column in 0..WIDTH {
        let x = if mirror { WIDTH - 1 - column } else { column } as i32;
        let (top, summit, dx) = mountain(x + shift);
        let edge = x.min(349 - x);
        let snow = (30 - summit).max(0) / 2 + (x * 7 / 3) % 4 - dx.abs() / 4;
        let tree = (x * 13 + x * x) % 7;
        let foothill = 34 + edge / 5 + (x % 38 - 19).abs() / 3;
        let bank = 43 + edge * 2 / 7 + (x % 30 - 15).abs() / 4;
        let waterline = if x < 175 { 79 - edge / 24 } else { 73 };
        let shore = if x < 175 {
            75 + edge / 5
        } else {
            82 + edge / 6
        };
        let crown = if edge < 68 {
            shore - (64 - edge / 10 * 10) / 3 - (x / 10 * 7) % 6 + (x % 10 - 5).abs() * 4
        } else {
            101
        };
        for row in 0..HEIGHT {
            let y = row as i32;
            let shadow = dx < (y - summit) / 3;
            let color = if y >= shore || y >= crown {
                b'N'
            } else if bank <= waterline && y >= bank - tree.min(waterline - bank) && y <= waterline
            {
                if y < bank + 2 {
                    b'L'
                } else {
                    b'M'
                }
            } else if y >= SHORE {
                lake(&pixels, column, y, reflection)
            } else if y >= foothill + 6 - tree / 2 {
                b'K'
            } else if y >= foothill {
                b'J'
            } else if y < top {
                sky(x, y, sun, altitude)
            } else if y < top + snow {
                if shadow {
                    b'G'
                } else {
                    b'E'
                }
            } else if y > 47 + (x % 24 - 12).abs() / 2 {
                b'H'
            } else if shadow {
                b'I'
            } else {
                b'H'
            };
            pixels[row * WIDTH + column] = color;
        }
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_matching_media_slot_can_supply_a_scene() {
        let mut scenes = Vec::new();
        for &site in MEDIA {
            let frame = paint(site, 1).unwrap();
            let paused = paint(site, 3).unwrap();
            assert!(!frame.contains(&b'T'));
            assert!(!paused.contains(&b'X'));
            let pixels = landscape(&frame, site).unwrap();
            assert_eq!(pixels.len(), 35_000);
            assert!(pixels.iter().all(|p| (b'A'..=b'P').contains(p)));
            assert!(!scenes.contains(&pixels));
            assert_eq!(landscape(&paused, site).unwrap(), pixels);
            scenes.push(pixels);
            for &other in MEDIA {
                if other != site {
                    assert!(landscape(&frame, other).is_err());
                }
            }
            for index in 0..64 {
                let mut broken = frame;
                broken[index] = if index % 2 == 0 { b'X' } else { b'T' };
                assert!(landscape(&broken, site).is_err());
            }
        }
        for site in [0, b'M', b'T', b'X', 255] {
            assert!(paint(site, 1).is_err());
            assert!(landscape(&[site; 64], site).is_err());
        }
        for mask in [0, 2, 4, 255] {
            assert!(paint(b'J', mask).is_err());
        }
    }
}
