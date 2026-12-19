//! 변경 내용 추적 on the page: lines under inserted and through deleted text, the bar beside changed
//! lines and the 변경 안내문 to the right of the page with a line to their text.

use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{D2D1_DRAW_TEXT_OPTIONS_CLIP, ID2D1HwndRenderTarget, ID2D1SolidColorBrush};
use windows::Win32::Graphics::DirectWrite::{DWRITE_MEASURING_MODE_NATURAL, IDWriteTextFormat};

use crate::preview::{ChangeLine, ChangeMarks};
use crate::track_display_dialog::{Display, mark_colour};

/// 만든 이별로: each author's own colour, over again after the last.
const AUTHOR_COLOURS: [[u8; 3]; 6] =
    [[200, 40, 60], [30, 110, 220], [150, 70, 190], [20, 140, 110], [210, 110, 20], [90, 90, 160]];
const GAP: f32 = 14.0;
const TITLE: f32 = 16.0;
const LINE: f32 = 15.0;

fn colour([red, green, blue]: [u8; 3]) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: f32::from(red) / 255.0, g: f32::from(green) / 255.0, b: f32::from(blue) / 255.0, a: 1.0 }
}

fn author_colour(choice: u8, author: usize) -> [u8; 3] {
    mark_colour(choice, AUTHOR_COLOURS[author % AUTHOR_COLOURS.len()])
}

/// How wide a note is in window DIPs at `zoom`: the width chosen in 변경 내용 표시 설정 (tenths of
/// a millimetre), but never too narrow to read.
pub(crate) fn note_width(display: Display, zoom: f32) -> f32 {
    (f32::from(display.width) / 254.0 * 96.0 * zoom).clamp(120.0, 420.0)
}

/// The text of a note in lines of `columns` half-width places, three at most.
fn note_lines(text: &str, columns: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut used = 0;
    for ch in text.chars() {
        let width = if (ch as u32) < 0x1100 { 1 } else { 2 };
        if used + width > columns {
            if lines.len() == 3 {
                if let Some(last) = lines.last_mut() {
                    last.push('…');
                }
                break;
            }
            lines.push(String::new());
            used = 0;
        }
        if let Some(last) = lines.last_mut() {
            last.push(ch);
        }
        used += width;
    }
    lines
}

/// Where each note goes: top and bottom in window DIPs, in the order given, none over another.
pub(crate) fn note_places(tops: &[f32], heights: &[f32]) -> Vec<[f32; 2]> {
    let mut floor = f32::MIN;
    tops.iter().zip(heights).map(|(top, height)| {
        let top = top.max(floor);
        floor = top + height + 5.0;
        [top, top + height]
    }).collect()
}

struct Pen<'a> {
    target: &'a ID2D1HwndRenderTarget,
    brush: &'a ID2D1SolidColorBrush,
}

impl Pen<'_> {
    fn colour(&self, value: [u8; 3]) {
        unsafe { self.brush.SetColor(&colour(value)) };
    }

    fn fill(&self, left: f32, top: f32, right: f32, bottom: f32) {
        unsafe { self.target.FillRectangle(&D2D_RECT_F { left, top, right, bottom }, self.brush) };
    }

    fn frame(&self, left: f32, top: f32, right: f32, bottom: f32) {
        self.fill(left, top, right, top + 1.0);
        self.fill(left, bottom - 1.0, right, bottom);
        self.fill(left, top, left + 1.0, bottom);
        self.fill(right - 1.0, top, right, bottom);
    }

    fn text(&self, format: &IDWriteTextFormat, text: &str, left: f32, top: f32, right: f32) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let bounds = D2D_RECT_F { left, top, right, bottom: top + LINE };
        unsafe {
            self.target.DrawText(&wide, format, &bounds, self.brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
    }
}

/// Draws the marks on the text of the shown page, whose paper is `paper` at `zoom`. The brush is
/// left white.
pub(crate) fn draw_changes(target: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, paper: &D2D_RECT_F, zoom: f32, marks: &ChangeMarks) {
    if *marks == ChangeMarks::default() {
        return;
    }
    let display = crate::phrases::track_display();
    let pen = Pen { target, brush };
    let place = |(line, ..): &ChangeLine| {
        let [left, top, right, height] = *line;
        [paper.left + left * zoom, paper.top + top * zoom, paper.left + right * zoom, paper.top + (top + height) * zoom]
    };

    for line in &marks.inserted {
        pen.colour(author_colour(display.colours[0], line.1));
        let [left, top, right, bottom] = place(line);
        if line.2 {
            // Down the left of a column, where vertical text has its 밑줄.
            let bottom = bottom.max(top + 2.0);
            pen.fill(left, top, left + 1.0, bottom);
            if display.inserted_lines() == 2 {
                pen.fill(left - 2.5, top, left - 1.5, bottom);
            }
            continue;
        }
        let right = right.max(left + 2.0);
        pen.fill(left, bottom - 1.0, right, bottom);
        if display.inserted_lines() == 2 {
            pen.fill(left, bottom + 1.5, right, bottom + 2.5);
        }
    }
    for line in marks.deleted.iter().filter(|_| display.shows_deleted()) {
        pen.colour(author_colour(display.colours[1], line.1));
        let [left, top, right, bottom] = place(line);
        if line.2 {
            let middle = (left + right) / 2.0;
            if bottom - top < 1.0 {
                pen.fill(left, top - 1.0, right, top + 1.0);
            } else if display.shapes[1] == 1 {
                pen.fill(middle - 2.0, top, middle - 1.0, bottom);
                pen.fill(middle + 1.0, top, middle + 2.0, bottom);
            } else {
                pen.fill(middle - 0.5, top, middle + 0.5, bottom);
            }
            continue;
        }
        if right - left < 1.0 {
            pen.fill(left - 1.0, top, left + 1.0, bottom);
            continue;
        }
        let middle = (top + bottom) / 2.0;
        if display.shapes[1] == 1 {
            pen.fill(left, middle - 2.0, right, middle - 1.0);
            pen.fill(left, middle + 1.0, right, middle + 2.0);
        } else {
            pen.fill(left, middle - 0.5, right, middle + 0.5);
        }
    }
    for line in marks.formats.iter().filter(|_| display.shapes[3] != 0) {
        pen.colour(author_colour(display.colours[3], line.1));
        let [left, top, right, bottom] = place(line);
        if line.2 {
            let mut at = top;
            while at < bottom {
                pen.fill(left - 1.0, at, left, (at + 2.0).min(bottom));
                at += 4.0;
            }
            continue;
        }
        let mut at = left;
        while at < right {
            pen.fill(at, bottom, (at + 2.0).min(right), bottom + 1.0);
            at += 4.0;
        }
    }
    if display.shapes[2] != 3 {
        // 변경된 부분: a bar at the edge of the paper beside every changed line.
        pen.colour(mark_colour(display.colours[2], [120, 120, 120]));
        let at = if display.shapes[2] == 2 { paper.right - 8.0 * zoom.max(0.5) } else { paper.left + 8.0 * zoom.max(0.5) };
        for [top, bottom] in &marks.bars {
            pen.fill(at, paper.top + top * zoom, at + 2.0, paper.top + bottom * zoom);
        }
        // Over the columns of vertical text.
        let at = paper.top + 8.0 * zoom.max(0.5);
        for [left, right] in &marks.level_bars {
            pen.fill(paper.left + left * zoom, at, paper.left + right * zoom, at + 2.0);
        }
    }
    pen.colour([255, 255, 255]);
}

/// How wide the notes beside the page are; none without any.
pub(crate) fn column_width(marks: &ChangeMarks, zoom: f32) -> Option<f32> {
    (!marks.notes.is_empty()).then(|| note_width(crate::phrases::track_display(), zoom))
}

/// Draws the 변경 안내문 beside the paper from `left` on ([`crate::memo_boxes::columns`]), outside
/// the page's own clip and before the memo boxes, which lie over their lines. The brush is left
/// white.
pub(crate) fn draw_notes(
    target: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, format: &IDWriteTextFormat,
    paper: &D2D_RECT_F, zoom: f32, marks: &ChangeMarks, left: f32,
) {
    if marks.notes.is_empty() {
        return;
    }
    let display = crate::phrases::track_display();
    let pen = Pen { target, brush };
    let width = note_width(display, zoom);
    let columns = ((width - 12.0) / 6.5) as usize;
    let texts: Vec<Vec<String>> = marks.notes.iter().map(|note| note_lines(&note.text, columns)).collect();
    let heights: Vec<f32> = texts.iter().map(|lines| TITLE + LINE * lines.len() as f32 + 6.0).collect();
    let tops: Vec<f32> = marks.notes.iter().map(|note| paper.top + note.anchor[1] * zoom).collect();
    for ((note, lines), [top, bottom]) in marks.notes.iter().zip(&texts).zip(note_places(&tops, &heights)) {
        let own = author_colour(0, note.author);
        if display.lines {
            // 텍스트와 연결된 선: under the line of text to the edge of the paper, then to the note.
            pen.colour(own);
            let [x, y, height] = note.anchor;
            let base = paper.top + (y + height) * zoom;
            let bend = (paper.right + GAP / 2.0).min(left);
            let middle = top + TITLE / 2.0;
            pen.fill(paper.left + x * zoom, base, bend, base + 1.0);
            pen.fill(bend, base.min(middle), bend + 1.0, base.max(middle) + 1.0);
            pen.fill(bend, middle, left, middle + 1.0);
        }
        pen.colour([255, 252, 244]);
        pen.fill(left, top, left + width, bottom);
        pen.colour(own);
        pen.frame(left, top, left + width, bottom);
        pen.fill(left, top, left + 3.0, bottom);
        pen.text(format, &note.title, left + 8.0, top + 2.0, left + width - 4.0);
        pen.colour([40, 40, 40]);
        for (index, line) in lines.iter().enumerate() {
            pen.text(format, line, left + 8.0, top + TITLE + 2.0 + LINE * index as f32, left + width - 4.0);
        }
    }
    pen.colour([255, 255, 255]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_wrap_and_never_cover_one_another() {
        assert_eq!(note_lines("가나다라", 4), ["가나", "다라"]);
        assert_eq!(note_lines(&"가".repeat(9), 4).len(), 3);
        assert_eq!(note_places(&[10.0, 12.0, 100.0], &[20.0, 20.0, 20.0]), [[10.0, 30.0], [35.0, 55.0], [100.0, 120.0]]);
    }
}
