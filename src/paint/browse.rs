use super::{AMBER, BIG, BLACK, COLUMN, DIM, GAP, INK, LETTER, Pen, RULE, SKY, W, WHITE, center};
use crate::pages::browse::{BrowseView, ListView, Tone};
use push_draw::text;

/// Of a list, two columns.
const WIDE: i32 = 2 * COLUMN - 2 * GAP;
const TOP: i32 = 39;
const LINE: i32 = 14;
/// The line that the words above the lower buttons stand on.
const LOWER: i32 = 155;
/// Where the words about the place are, over two columns.
const PLACE: i32 = 4 * COLUMN;

pub fn draw(p: &mut Pen, v: &BrowseView) {
    if v.choose {
        let ask = "WHICH KIND OF TRACK?";
        text::draw_scaled(p.0, (W - text::width_scaled(ask, BIG)) / 2, 90, BIG, ask, WHITE);
        for (n, kind) in ["MIDI", "AUDIO", "RETURN"].into_iter().enumerate() {
            p.middle(center(n), LOWER, 1, kind, if v.place.tone == Tone::Busy { DIM } else { WHITE });
        }
    } else {
        for (n, l) in v.lists.iter().enumerate().take(4) {
            list(p, n as i32 * 2 * COLUMN + GAP, l, n, v.on);
        }
        if v.preview {
            p.0.fill(GAP, 141, COLUMN - 2 * GAP, 19, INK);
        }
        let (word, color) = if v.preview { ("PREVIEW ON", BLACK) } else { ("PREVIEW OFF", INK) };
        p.middle(center(0), LOWER, 1, word, color);
        let can = !v.place.text.is_empty() && matches!(v.place.tone, Tone::Plain | Tone::Care);
        for (n, word) in [(6, "LOAD"), (7, "LOAD + STAY")] {
            p.middle(center(n), LOWER, 1, word, if can { WHITE } else { DIM });
        }
    }
    p.middle(center(3), LOWER, 1, "CLOSE", INK);
    place(p, v);
}

/// Ends beside LOAD, so that it reads as one line.
fn place(p: &mut Pen, v: &BrowseView) {
    let words = text::truncate(&v.place.text, ((WIDE - 4) / LETTER) as usize);
    let color = match v.place.tone {
        Tone::Plain => SKY,
        Tone::Care => AMBER,
        Tone::No => INK,
        Tone::Busy => {
            p.0.fill(PLACE + GAP, 141, WIDE, 19, INK);
            BLACK
        }
    };
    text::draw(p.0, PLACE + 2 * COLUMN - 2 * GAP - text::width(&words), LOWER, &words, color);
}

fn list(p: &mut Pen, x: i32, l: &ListView, n: usize, on: usize) {
    let hand = n == on;
    let letters = (WIDE - 12) / LETTER;
    p.left(x + 6, 14, &l.name, (letters - l.count.len() as i32 - 1).max(0) as usize, if hand { WHITE } else { INK });
    text::draw(p.0, x + WIDE - 6 - text::width(&l.count), 14, &l.count, INK);
    p.0.fill(x, 18, WIDE, 1, if hand { SKY } else { RULE });
    if let Some(note) = l.note {
        p.left(x + 6, TOP + 11, note, letters as usize, INK);
    }
    for (i, line) in l.lines.iter().enumerate() {
        let top = TOP + i as i32 * LINE;
        // those before show the way, those after only what is in it
        let picked = l.picked == Some(i) && n <= on;
        if picked {
            p.0.fill(x, top, WIDE, LINE, if hand { SKY } else { RULE });
        }
        let ink = match line.dim {
            _ if picked && hand => BLACK,
            true => DIM,
            false if picked => WHITE,
            false => INK,
        };
        p.left(x + 6, top + 11, &line.text, letters as usize - 2, ink);
        if line.folder {
            text::draw(p.0, x + WIDE - 6 - LETTER, top + 11, ">", ink);
        }
    }
}
