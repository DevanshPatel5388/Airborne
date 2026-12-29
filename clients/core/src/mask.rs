//! Which pixels of a frame are blacked out before it is encoded. Pure: the
//! OS client reads windows, fields and the words in the picture, and this
//! decides. Boxes are `[x, y, w, h]` in pixels of the captured image, which
//! is never resized, cropped or shifted by masking.

use crate::hide;

pub type Box4 = [i64; 4];

/// One word that text recognition read, and where.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub rect: Box4,
}

/// Grow a box a little: letter edges, and JPEG smears across its 16 px blocks.
const PAD: i64 = 4;

pub fn pad(b: Box4) -> Box4 {
    [b[0] - PAD, b[1] - PAD, b[2] + 2 * PAD, b[3] + 2 * PAD]
}

/// Solid black BGRA inside each box.
pub fn paint(width: u32, height: u32, data: &mut [u8], boxes: &[Box4]) {
    fill(width, height, data, boxes, [0, 0, 0, 255]);
}

/// Solid black RGB (three bytes a pixel) inside each box.
pub fn paint_rgb(width: u32, height: u32, data: &mut [u8], boxes: &[Box4]) {
    fill(width, height, data, boxes, [0, 0, 0]);
}

fn fill<const N: usize>(width: u32, height: u32, data: &mut [u8], boxes: &[Box4], black: [u8; N]) {
    let (w, h, n) = (i64::from(width), i64::from(height), N as i64);
    for b in boxes {
        let (x0, x1) = (b[0].clamp(0, w), b[0].saturating_add(b[2]).clamp(0, w));
        let (y0, y1) = (b[1].clamp(0, h), b[1].saturating_add(b[3]).clamp(0, h));
        for y in y0..y1 {
            if let Some(row) = data.get_mut(((y * w + x0) * n) as usize..((y * w + x1.max(x0)) * n) as usize) {
                for px in row.chunks_exact_mut(N) {
                    px.copy_from_slice(&black);
                }
            }
        }
    }
}

/// The parts of `b` that no box in `covers` hides.
pub fn visible(b: Box4, covers: &[Box4]) -> Vec<Box4> {
    let mut parts = vec![b];
    for c in covers {
        let mut next = Vec::new();
        for p in parts {
            let (px1, py1, cx1, cy1) = (p[0] + p[2], p[1] + p[3], c[0] + c[2], c[1] + c[3]);
            if c[0] >= px1 || cx1 <= p[0] || c[1] >= py1 || cy1 <= p[1] {
                next.push(p);
                continue;
            }
            let (top, bottom) = (c[1].max(p[1]), cy1.min(py1));
            next.extend([
                [p[0], p[1], p[2], top - p[1]],
                [p[0], bottom, p[2], py1 - bottom],
                [p[0], top, c[0] - p[0], bottom - top],
                [cx1, top, px1 - cx1, bottom - top],
            ]);
        }
        parts = next.into_iter().filter(|p| p[2] > 0 && p[3] > 0).collect();
    }
    parts
}

/// Text recognition splits one row of a form into several lines (label left,
/// value right). Put them back in reading order.
fn rows(words: &[Word]) -> Vec<Vec<&Word>> {
    let mut sorted: Vec<&Word> = words.iter().collect();
    sorted.sort_by_key(|w| w.rect[1] + w.rect[3] / 2);
    let mut rows: Vec<Vec<&Word>> = Vec::new();
    for w in sorted {
        let mid = w.rect[1] + w.rect[3] / 2;
        match rows.last_mut() {
            Some(row) if row.iter().any(|r| (r.rect[1]..=r.rect[1] + r.rect[3]).contains(&mid)) => row.push(w),
            _ => rows.push(vec![w]),
        }
    }
    for row in &mut rows {
        row.sort_by_key(|w| w.rect[0]);
    }
    rows
}

/// Letters that recognition confuses with digits, in a word that is mostly
/// digits. One ASCII character for another, so offsets stay the same.
fn as_digits(word: &str) -> String {
    let digits = word.bytes().filter(u8::is_ascii_digit).count();
    if digits * 2 < word.len() {
        return word.to_string();
    }
    word.chars()
        .map(|c| match c {
            'O' | 'o' | 'Q' | 'D' => '0',
            'l' | 'I' | 'i' | '|' => '1',
            'Z' | 'z' => '2',
            'S' | 's' => '5',
            'B' => '8',
            c => c,
        })
        .collect()
}

/// Four groups of four digits that start like a card, or Amex's 4-6-5. In a
/// picture this is enough: one misread digit breaks the checksum.
fn card_like(row: &[&Word], out: &mut Vec<Box4>) {
    let lens: Vec<usize> = row
        .iter()
        .map(|w| {
            let t = as_digits(&w.text);
            if t.bytes().all(|b| b.is_ascii_digit()) {
                t.len()
            } else {
                0
            }
        })
        .collect();
    for shape in [&[4, 4, 4, 4][..], &[4, 6, 5][..]] {
        for (i, w) in lens.windows(shape.len()).enumerate() {
            if w == shape && as_digits(&row[i].text).starts_with(['3', '4', '5', '6']) {
                out.extend(row[i..i + shape.len()].iter().map(|w| w.rect));
            }
        }
    }
}

/// Boxes over the words that hold private values.
pub fn text_boxes(words: &[Word]) -> Vec<Box4> {
    let rows = rows(words);
    let mut out = Vec::new();
    let read = |fix: bool| {
        let mut text = String::new();
        let mut at: Vec<(usize, usize, Box4)> = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            for (j, w) in row.iter().enumerate() {
                if j > 0 {
                    text.push(' ');
                } else if i > 0 {
                    text.push('\n');
                }
                let start = text.len();
                text.push_str(&if fix { as_digits(&w.text) } else { w.text.clone() });
                at.push((start, text.len(), w.rect));
            }
        }
        (text, at)
    };
    for fix in [false, true] {
        let (text, at) = read(fix);
        for s in hide::spans(&text) {
            out.extend(at.iter().filter(|(a, b, _)| *a < s.end && *b > s.start).map(|w| w.2));
        }
    }
    for row in &rows {
        card_like(row, &mut out);
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Rows that differ between two images of the same size, as `(top, bottom)`
/// bands with a margin; bands closer than the margin are one.
pub fn changed_bands(old: &[u8], new: &[u8], width: u32, height: u32, margin: u32) -> Vec<(u32, u32)> {
    let row = width as usize * 4;
    let mut bands: Vec<(u32, u32)> = Vec::new();
    for y in 0..height {
        let r = y as usize * row..(y as usize + 1) * row;
        if old.get(r.clone()) == new.get(r) {
            continue;
        }
        let (top, bottom) = (y.saturating_sub(margin), (y + 1 + margin).min(height));
        match bands.last_mut() {
            Some(b) if top <= b.1 => b.1 = bottom,
            _ => bands.push((top, bottom)),
        }
    }
    bands
}

/// Widen the bands until none cuts through a word that was read before, and
/// split `words` into the ones outside every band (still valid).
pub fn keep_outside(bands: &mut Vec<(u32, u32)>, words: Vec<Word>, height: u32) -> Vec<Word> {
    loop {
        let mut grown = false;
        for b in bands.iter_mut() {
            for w in &words {
                let (top, bottom) = (w.rect[1].max(0) as u32, (w.rect[1] + w.rect[3]).max(0) as u32);
                if top < b.1 && bottom > b.0 && (top < b.0 || bottom > b.1) {
                    *b = (b.0.min(top), b.1.max(bottom).min(height));
                    grown = true;
                }
            }
        }
        if !grown {
            break;
        }
    }
    bands.sort_unstable();
    let mut merged: Vec<(u32, u32)> = Vec::new();
    for b in bands.drain(..) {
        match merged.last_mut() {
            Some(m) if b.0 <= m.1 => m.1 = m.1.max(b.1),
            _ => merged.push(b),
        }
    }
    *bands = merged;
    words
        .into_iter()
        .filter(|w| {
            let (top, bottom) = (w.rect[1].max(0) as u32, (w.rect[1] + w.rect[3]).max(0) as u32);
            !bands.iter().any(|b| top < b.1 && bottom > b.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words laid out 10 px per character, rows 30 px apart.
    fn page(rows: &[&str]) -> Vec<Word> {
        let mut out = Vec::new();
        for (y, row) in rows.iter().enumerate() {
            let mut x = 0;
            for w in row.split(' ') {
                let n = w.chars().count() as i64;
                if n > 0 {
                    out.push(Word {
                        text: w.into(),
                        rect: [x * 10, y as i64 * 30, n * 10, 20],
                    });
                }
                x += n + 1;
            }
        }
        out
    }

    fn hidden(rows: &[&str]) -> Vec<String> {
        let words = page(rows);
        let boxes = text_boxes(&words);
        words
            .into_iter()
            .filter(|w| boxes.contains(&w.rect))
            .map(|w| w.text)
            .collect()
    }

    #[test]
    fn covers_the_value_and_not_its_label() {
        assert_eq!(hidden(&["Password:    Zebra!plum", "Save"]), ["Zebra!plum"]);
        assert_eq!(
            hidden(&["Card 5555 5555 5555 4444 Sam"]),
            ["5555", "5555", "5555", "4444"]
        );
        assert_eq!(hidden(&["Verification code", "730115", "Continue"]), ["730115"]);
        assert!(hidden(&["Order 482913 for Sam", "call 416-555-0100", "Save"]).is_empty());
    }

    #[test]
    fn a_misread_card_number_is_still_covered() {
        // 0 read as O, and a wrong digit that breaks the checksum.
        assert_eq!(hidden(&["4242 4242 4242 424Z"]).len(), 4);
        assert_eq!(hidden(&["4242 4242 4242 4241"]).len(), 4);
        assert_eq!(hidden(&["SIN 13O 692 544"]).len(), 3);
        assert!(hidden(&["1234 5678 9012 3456"]).is_empty(), "not a card's first digit");
    }

    #[test]
    fn a_label_and_value_read_as_two_lines_are_one_row() {
        let mut words = page(&["PIN"]);
        words.insert(
            0,
            Word {
                text: "8841".into(),
                rect: [300, 4, 40, 18],
            },
        );
        assert_eq!(text_boxes(&words), [[300, 4, 40, 18]]);
    }

    #[test]
    fn paints_only_inside_the_box_and_clips_it() {
        let mut data = vec![200u8; 8 * 6 * 4];
        paint(8, 6, &mut data, &[[-3, 2, 5, 2], [7, 5, 100, 100], [50, 50, 4, 4]]);
        let black = |x: usize, y: usize| data[(y * 8 + x) * 4..][..4] == [0, 0, 0, 255];
        for y in 0..6 {
            for x in 0..8 {
                assert_eq!(
                    black(x, y),
                    (x < 2 && (2..4).contains(&y)) || (x, y) == (7, 5),
                    "{x},{y}"
                );
            }
        }
    }

    #[test]
    fn paints_rgb_pictures_the_same_way() {
        let mut data = vec![200u8; 4 * 3 * 3];
        paint_rgb(4, 3, &mut data, &[[2, 1, 9, 1]]);
        for (i, px) in data.chunks(3).enumerate() {
            let black = i == 6 || i == 7;
            assert_eq!(px, if black { [0; 3] } else { [200; 3] }, "pixel {i}");
        }
    }

    #[test]
    fn a_covered_window_is_not_masked_and_a_part_of_it_is() {
        let bank = [100, 100, 400, 300];
        assert_eq!(visible(bank, &[]), [bank]);
        assert!(visible(bank, &[[0, 0, 1920, 1080]]).is_empty());
        let parts = visible(bank, &[[300, 0, 1000, 1000]]);
        assert_eq!(parts, [[100, 100, 200, 300]]);
        let area: i64 = visible(bank, &[[200, 200, 50, 50]]).iter().map(|p| p[2] * p[3]).sum();
        assert_eq!(area, 400 * 300 - 50 * 50);
    }

    #[test]
    fn only_changed_rows_are_read_again() {
        let old = vec![0u8; 4 * 100 * 4];
        assert!(changed_bands(&old, &old, 4, 100, 5).is_empty());
        let mut new = old.clone();
        new[4 * 4 * 50] = 1;
        assert_eq!(changed_bands(&old, &new, 4, 100, 5), [(45, 56)]);
        new[0] = 1;
        assert_eq!(changed_bands(&old, &new, 4, 100, 5), [(0, 6), (45, 56)]);
        assert_eq!(changed_bands(&old, &new, 4, 100, 40), [(0, 91)]);
    }

    #[test]
    fn a_band_never_cuts_a_known_word() {
        let word = |y| Word {
            text: "x".into(),
            rect: [0, y, 10, 20],
        };
        let mut bands = vec![(45, 56)];
        let kept = keep_outside(&mut bands, vec![word(0), word(30), word(80)], 100);
        assert_eq!(bands, [(30, 56)]);
        assert_eq!(kept, [word(0), word(80)]);
    }
}
