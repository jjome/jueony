//! A table as a tiling of rectangles in HWPUNIT, for the commands that change its rows, columns
//! and cells (줄/칸 추가·지우기, 셀 나누기, 크기 조절, 표 그리기·지우개, 표 뒤집기). Working on the
//! rectangles instead of on row and column numbers lets every command take merged cells; the row
//! and column grid is made again from the edges afterwards.
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::table::{Cell, Table, TableZone};
use ::rhwp::model::Padding;

/// The smallest cell side the commands leave (about 1 mm).
const MIN_SIDE: i64 = 283;
/// A new line this near to a line the table has (0.35 mm) is put on it.
const SNAP: i64 = 100;

pub(super) const X: usize = 0;
pub(super) const Y: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Area {
    pub(super) lo: [i64; 2],
    pub(super) hi: [i64; 2],
}

impl Area {
    fn meets(&self, other: &Area) -> bool {
        (0..2).all(|axis| self.lo[axis] < other.hi[axis] && other.lo[axis] < self.hi[axis])
    }

    fn holds(&self, other: &Area) -> bool {
        (0..2).all(|axis| self.lo[axis] <= other.lo[axis] && other.hi[axis] <= self.hi[axis])
    }

    fn join(&mut self, other: &Area) {
        for axis in 0..2 {
            self.lo[axis] = self.lo[axis].min(other.lo[axis]);
            self.hi[axis] = self.hi[axis].max(other.hi[axis]);
        }
    }

    pub(super) fn side(&self, axis: usize) -> i64 {
        self.hi[axis] - self.lo[axis]
    }
}

#[derive(Clone)]
pub(super) struct Piece {
    pub(super) area: Area,
    pub(super) cell: Cell,
    /// Its width and height when the table was read; `None` for a cell made here.
    was: Option<[i64; 2]>,
    /// Where the cell started when the table was read (row, column).
    pub(super) origin: Option<(u16, u16)>,
    /// Its text must be laid out again.
    pub(super) touched: bool,
}

impl Piece {
    fn new(area: Area, model: &Cell) -> Self {
        Self {
            area, cell: Cell::new_from_template(0, 0, model.width, model.height, model), was: None, origin: None, touched: true,
        }
    }

    fn resized(&self, axis: usize) -> bool {
        self.was.map_or(true, |was| was[axis] != self.area.side(axis))
    }

    /// Whether the piece lies in the stretch (`band`) a line across `axis` moves over by itself;
    /// always when the whole line moves.
    fn within(&self, band: Option<(i64, i64)>, axis: usize) -> bool {
        band.map_or(true, |(from, to)| self.area.lo[1 - axis] >= from && self.area.hi[1 - axis] <= to)
    }
}

#[derive(Clone)]
pub(super) struct Shape {
    pub(super) pieces: Vec<Piece>,
    zones: Vec<(Area, u16)>,
    was: [i64; 2],
    padding: Padding,
    /// Row heights were worked on: every cell stores the height its row has on the page.
    heights: bool,
    /// How far the table's left and top edges moved.
    shift: [i64; 2],
    /// What stays chosen after the command.
    pub(super) chosen: Option<Area>,
}

/// The sizes of the grid's tracks along one axis, from the cells covering one track each and then
/// from the wider ones.
fn tracks(table: &Table, rows: bool) -> Vec<i64> {
    let count = usize::from(if rows { table.row_count } else { table.col_count });
    let read = |cell: &Cell| -> (usize, usize, i64) {
        let (at, span, size) = if rows { (cell.row, cell.row_span, cell.height) } else { (cell.col, cell.col_span, cell.width) };
        let at = usize::from(at).min(count);
        (at, (at + usize::from(span.max(1))).min(count), i64::from(size.min(i32::MAX as u32)))
    };
    let mut sizes: Vec<Option<i64>> = vec![None; count];
    for cell in &table.cells {
        let (from, to, size) = read(cell);
        if to == from + 1 && size > 0 {
            sizes[from] = Some(sizes[from].map_or(size, |known| known.max(size)));
        }
    }
    loop {
        // The wider cell with the fewest unknown tracks settles them.
        let next = table.cells.iter().filter_map(|cell| {
            let (from, to, size) = read(cell);
            let unknown = sizes[from..to].iter().filter(|size| size.is_none()).count();
            (unknown > 0 && size > 0).then_some((unknown, from, to, size))
        }).min_by_key(|found| found.0);
        let Some((unknown, from, to, size)) = next else { break };
        let known: i64 = sizes[from..to].iter().flatten().sum();
        let rest = (size - known).max(unknown as i64 * 2);
        let mut given = 0;
        for size in sizes[from..to].iter_mut().filter(|size| size.is_none()) {
            given += 1;
            *size = Some(rest * given / unknown as i64 - rest * (given - 1) / unknown as i64);
        }
    }
    let fallback = if rows { 1282 } else { 1800 };
    sizes.into_iter().map(|size| size.unwrap_or(fallback).max(1)).collect()
}

fn running(sizes: &[i64]) -> Vec<i64> {
    let mut edges = vec![0];
    for size in sizes {
        edges.push(edges[edges.len() - 1] + size);
    }
    edges
}

/// Where `at` goes as the lines at `lines` move to `placed`, in proportion between them.
fn follow(lines: &[i64], placed: &[i64], at: i64) -> i64 {
    let last = lines.len() - 1;
    if at <= lines[0] {
        return at + placed[0] - lines[0];
    }
    if at >= lines[last] {
        return at + placed[last] - lines[last];
    }
    let part = lines.partition_point(|line| *line <= at) - 1;
    let (from, to) = (lines[part], lines[part + 1]);
    placed[part] + (at - from) * (placed[part + 1] - placed[part]) / (to - from)
}

impl Shape {
    /// Reads `table`, its rows as tall as `measured` shows them on the page. `None` for a table
    /// whose cells do not cover its grid exactly.
    pub(super) fn read(table: &Table, measured: Option<&[u32]>) -> Option<Self> {
        let rows: Vec<i64> = tracks(table, true).into_iter().enumerate().map(|(row, height)| {
            measured.and_then(|rows| rows.get(row)).map_or(height, |&shown| height.max(i64::from(shown)))
        }).collect();
        let (xs, ys) = (running(&tracks(table, false)), running(&rows));
        let at = |edges: &[i64], index: u16| edges.get(usize::from(index)).copied();
        let mut pieces = Vec::with_capacity(table.cells.len());
        for cell in &table.cells {
            let area = Area {
                lo: [at(&xs, cell.col)?, at(&ys, cell.row)?],
                hi: [at(&xs, cell.col.checked_add(cell.col_span.max(1))?)?, at(&ys, cell.row.checked_add(cell.row_span.max(1))?)?],
            };
            pieces.push(Piece {
                area, cell: cell.clone(), was: Some([area.side(X), area.side(Y)]), origin: Some((cell.row, cell.col)), touched: false,
            });
        }
        let zones = table.zones.iter().filter_map(|zone| Some((Area {
            lo: [at(&xs, zone.start_col)?, at(&ys, zone.start_row)?],
            hi: [at(&xs, zone.end_col.checked_add(1)?)?, at(&ys, zone.end_row.checked_add(1)?)?],
        }, zone.border_fill_id))).collect();
        let shape = Self {
            pieces, zones, was: [*xs.last()?, *ys.last()?], padding: table.padding, heights: false, shift: [0, 0], chosen: None,
        };
        shape.tiles().then_some(shape)
    }

    /// Whether the pieces cover the whole table once.
    fn tiles(&self) -> bool {
        let whole = self.whole();
        let covered: i128 = self.pieces.iter().map(|piece| i128::from(piece.area.side(X)) * i128::from(piece.area.side(Y))).sum();
        if self.pieces.is_empty() || whole.lo != [0, 0] || covered != i128::from(whole.hi[X]) * i128::from(whole.hi[Y])
            || self.pieces.iter().any(|piece| piece.area.side(X) <= 0 || piece.area.side(Y) <= 0)
        {
            return false;
        }
        // The same area with no two pieces meeting is a tiling.
        let mut order: Vec<&Piece> = self.pieces.iter().collect();
        order.sort_by_key(|piece| piece.area.lo[Y]);
        order.iter().enumerate().all(|(index, piece)| {
            order[index + 1..].iter().take_while(|next| next.area.lo[Y] < piece.area.hi[Y]).all(|next| !next.area.meets(&piece.area))
        })
    }

    fn whole(&self) -> Area {
        let mut whole = Area { lo: [0, 0], hi: [0, 0] };
        for piece in &self.pieces {
            whole.join(&piece.area);
        }
        whole
    }

    /// The rectangle of the cells from `first` to `last` (row, column of their starts), grown
    /// until no merged cell sticks out of it.
    pub(super) fn region(&self, first: (u16, u16), last: (u16, u16)) -> Option<Area> {
        let (rows, columns) = (first.0.min(last.0)..=first.0.max(last.0), first.1.min(last.1)..=first.1.max(last.1));
        let mut found: Option<Area> = None;
        for piece in &self.pieces {
            if piece.origin.is_some_and(|(row, column)| rows.contains(&row) && columns.contains(&column)) {
                match &mut found {
                    Some(area) => area.join(&piece.area),
                    None => found = Some(piece.area),
                }
            }
        }
        let mut area = found?;
        loop {
            let before = area;
            for piece in self.pieces.iter().filter(|piece| piece.area.meets(&before)) {
                area.join(&piece.area);
            }
            if area == before {
                return Some(area);
            }
        }
    }

    /// The cells of `area` in reading order.
    pub(super) fn inside(&self, area: &Area) -> Vec<usize> {
        let mut found: Vec<usize> = (0..self.pieces.len()).filter(|&index| area.holds(&self.pieces[index].area)).collect();
        found.sort_by_key(|&index| (self.pieces[index].area.lo[Y], self.pieces[index].area.lo[X]));
        found
    }

    pub(super) fn at_origin(&self, cell: (u16, u16)) -> Option<usize> {
        self.pieces.iter().position(|piece| piece.origin == Some(cell))
    }

    /// The lines of the cells in `area` along `axis`, in order.
    fn lines(&self, area: &Area, axis: usize) -> Vec<i64> {
        let mut lines: Vec<i64> = self.pieces.iter().filter(|piece| area.holds(&piece.area))
            .flat_map(|piece| [piece.area.lo[axis], piece.area.hi[axis]]).collect();
        lines.sort_unstable();
        lines.dedup();
        lines
    }

    fn every_area(&mut self) -> impl Iterator<Item = &mut Area> {
        self.pieces.iter_mut().map(|piece| &mut piece.area).chain(self.zones.iter_mut().map(|zone| &mut zone.0))
    }

    /// Moves every line of the table along `axis`.
    fn move_lines(&mut self, axis: usize, place: impl Fn(i64) -> i64) {
        for area in self.every_area() {
            (area.lo[axis], area.hi[axis]) = (place(area.lo[axis]), place(area.hi[axis]));
        }
        self.heights |= axis == Y;
    }

    fn least(&self, piece: &Piece, axis: usize) -> i64 {
        let padding = piece.cell.effective_padding(&self.padding);
        let sides = if axis == X { (padding.left, padding.right) } else { (padding.top, padding.bottom) };
        (i64::from(sides.0.max(0)) + i64::from(sides.1.max(0)) + 100).max(MIN_SIDE)
    }

    /// The height one line of text needs in `piece`.
    fn line_height(&self, piece: &Piece) -> i64 {
        let padding = piece.cell.effective_padding(&self.padding);
        let line = piece.cell.paragraphs.first().and_then(|paragraph| paragraph.line_segs.first()).map_or(1000, |line| line.line_height);
        i64::from(line.clamp(100, 20000)) + i64::from(padding.top.max(0)) + i64::from(padding.bottom.max(0))
    }

    /// 줄/칸 추가하기: `count` rows (`axis` Y) or columns before or after `area`, each like the
    /// row or column of the area at that edge.
    pub(super) fn insert(&mut self, area: Area, axis: usize, after: bool, count: u16) -> bool {
        let count = i64::from(count);
        let line = if after { area.hi[axis] } else { area.lo[axis] };
        let whole = self.lines(&self.whole(), axis);
        let Some(index) = whole.iter().position(|&at| at == line) else { return false };
        let shown = if after { line - whole[index - 1] } else { whole[index + 1] - line };
        let beside = |piece: &Piece| if after { piece.area.hi[axis] == line } else { piece.area.lo[axis] == line };
        // New rows take the stored height of their model row, not the room its long text made.
        let size = if axis == Y {
            self.pieces.iter().filter(|piece| beside(piece) && piece.area.side(Y) == shown)
                .map(|piece| i64::from(piece.cell.height).max(self.line_height(piece)).min(shown)).min().unwrap_or(shown)
        } else {
            shown
        };
        let mut made = Vec::new();
        for piece in self.pieces.iter().filter(|piece| beside(piece)) {
            for step in 0..count {
                let mut area = piece.area;
                (area.lo[axis], area.hi[axis]) = (line + size * step, line + size * (step + 1));
                made.push(Piece::new(area, &piece.cell));
            }
        }
        let grown = size * count;
        for area in self.every_area() {
            if area.lo[axis] >= line { area.lo[axis] += grown; }
            if area.hi[axis] > line { area.hi[axis] += grown; }
        }
        self.pieces.extend(made);
        self.heights |= axis == Y;
        let mut chosen = area;
        if !after {
            chosen.lo[axis] += grown;
            chosen.hi[axis] += grown;
        }
        self.chosen = Some(chosen);
        true
    }

    /// 줄/칸 지우기: every row or column `area` runs through goes; merged cells reaching past them
    /// keep the rest. Nothing is left when the area covers the table.
    pub(super) fn delete(&mut self, area: Area, axis: usize) {
        let (from, to) = (area.lo[axis], area.hi[axis]);
        self.pieces.retain(|piece| piece.area.lo[axis] < from || piece.area.hi[axis] > to);
        self.zones.retain(|(zone, _)| zone.lo[axis] < from || zone.hi[axis] > to);
        self.move_lines(axis, |at| if at <= from { at } else if at < to { from } else { at - (to - from) });
        let last = self.whole().hi[axis];
        // The caret goes to the row or column that took the place, or the one before it.
        let mut chosen = area;
        (chosen.lo[axis], chosen.hi[axis]) = if from < last { (from, from + 1) } else { (last - 1, last) };
        chosen.hi[1 - axis] = chosen.lo[1 - axis] + 1;
        self.chosen = Some(chosen);
    }

    /// 셀 합치기: one cell takes the place of those in `area`, keeping their text in reading order.
    pub(super) fn merge(&mut self, area: Area) -> bool {
        let found = self.inside(&area);
        let Some((&first, rest)) = found.split_first() else { return false };
        self.chosen = Some(area);
        if rest.is_empty() {
            return true;
        }
        let mut more = Vec::new();
        for &index in rest {
            if !is_blank(&self.pieces[index].cell) {
                more.append(&mut self.pieces[index].cell.paragraphs);
            }
        }
        let keeper = &mut self.pieces[first];
        keeper.area = area;
        keeper.touched = true;
        if !more.is_empty() && is_blank(&keeper.cell) {
            keeper.cell.paragraphs.clear();
        }
        keeper.cell.paragraphs.append(&mut more);
        let mut index = 0;
        self.pieces.retain(|_| {
            index += 1;
            !rest.contains(&(index - 1))
        });
        self.heights = true;
        true
    }

    /// A line of the table within reach of `at`, strictly between `from` and `to`.
    fn near_line(&self, axis: usize, at: i64, from: i64, to: i64) -> i64 {
        self.pieces.iter().flat_map(|piece| [piece.area.lo[axis], piece.area.hi[axis]])
            .filter(|&line| line > from && line < to && (line - at).abs() <= SNAP)
            .min_by_key(|line| (line - at).abs()).unwrap_or(at)
    }

    /// 셀 나누기: every cell of `area` becomes `rows` × `columns` cells; its text stays in the
    /// first. With `equal` the new rows are as tall as each other, otherwise the first keeps the
    /// room. With `merge` the cells become one before.
    pub(super) fn split(&mut self, area: Area, rows: u16, columns: u16, equal: bool, merge: bool) -> bool {
        if rows < 1 || columns < 1 || (rows == 1 && columns == 1) || (merge && !self.merge(area)) {
            return false;
        }
        let mut area = area;
        // Splitting only adds pieces, so these places stay right.
        for index in self.inside(&area) {
            let line = self.line_height(&self.pieces[index]);
            let target = self.pieces[index].area;
            let more = line * i64::from(rows) - target.side(Y);
            if rows > 1 && more > 0 {
                let bottom = target.hi[Y];
                self.move_lines(Y, |at| if at >= bottom { at + more } else { at });
                area.hi[Y] += more;
            }
            let target = self.pieces[index].area;
            let cuts = |axis: usize, parts: u16, equal: bool| -> Vec<i64> {
                let (from, to, parts) = (target.lo[axis], target.hi[axis], i64::from(parts));
                let mut cuts = vec![from];
                for part in 1..parts {
                    // Hangul 2024 (12-23) makes new columns of one whole width and leaves what is
                    // over to the last: 27968 into three is 9322, 9322 and 9324.
                    let at = match (equal, axis == X) {
                        (true, true) => from + (to - from) / parts * part,
                        (true, false) => from + (to - from) * part / parts,
                        (false, _) => to - line * (parts - part),
                    };
                    cuts.push(self.near_line(axis, at, cuts[cuts.len() - 1], to));
                }
                cuts.push(to);
                cuts
            };
            let (ys, xs) = (cuts(Y, rows, equal), cuts(X, columns, true));
            if ys.windows(2).chain(xs.windows(2)).any(|pair| pair[1] <= pair[0]) {
                return false;
            }
            for y in ys.windows(2) {
                for x in xs.windows(2) {
                    let part = Area { lo: [x[0], y[0]], hi: [x[1], y[1]] };
                    if part.lo == target.lo {
                        self.pieces[index].area = part;
                        self.pieces[index].touched = true;
                    } else {
                        let made = Piece::new(part, &self.pieces[index].cell);
                        self.pieces.push(made);
                    }
                }
            }
        }
        self.heights |= rows > 1;
        self.chosen = Some(area);
        true
    }

    /// 셀 높이를 같게 (`axis` Y) or 셀 너비를 같게: the rows or columns of the cells in `area`
    /// share its side equally. Cells outside the area keep their place.
    pub(super) fn equalize(&mut self, area: Area, axis: usize) -> bool {
        self.chosen = Some(area);
        let lines = self.lines(&area, axis);
        let parts = lines.len() as i64 - 1;
        if parts < 2 {
            return false;
        }
        let mut placed: Vec<i64> = (0..=parts).map(|part| area.lo[axis] + area.side(axis) * part / parts).collect();
        if placed.windows(2).any(|pair| pair[1] <= pair[0]) {
            return false;
        }
        for at in 1..placed.len() - 1 {
            // Beside other cells a line almost level with theirs is put level with it.
            let level = self.pieces.iter().filter(|piece| !area.holds(&piece.area))
                .flat_map(|piece| [piece.area.lo[axis], piece.area.hi[axis]])
                .filter(|line| (line - placed[at]).abs() <= 30 && *line > placed[at - 1] && *line < placed[at + 1])
                .min_by_key(|line| (line - placed[at]).abs());
            placed[at] = level.unwrap_or(placed[at]);
        }
        if placed == lines {
            return false;
        }
        self.heights |= axis == Y;
        for index in self.inside(&area) {
            let piece = &mut self.pieces[index].area;
            (piece.lo[axis], piece.hi[axis]) = (follow(&lines, &placed, piece.lo[axis]), follow(&lines, &placed, piece.hi[axis]));
        }
        true
    }

    /// The area's lines, and where they go with every part `delta` larger and none under its
    /// least side.
    fn grown_lines(&self, area: &Area, axis: usize, delta: i64) -> (Vec<i64>, Vec<i64>) {
        let lines = self.lines(area, axis);
        let mut placed = vec![lines[0]];
        for pair in lines.windows(2) {
            let least = self.pieces.iter()
                .filter(|piece| area.holds(&piece.area) && (piece.area.lo[axis], piece.area.hi[axis]) == (pair[0], pair[1]))
                .map(|piece| self.least(piece, axis)).max().unwrap_or(MIN_SIDE);
            let side = pair[1] - pair[0];
            let next = if delta < 0 { (side + delta).max(least.min(side)) } else { side + delta };
            placed.push(placed[placed.len() - 1] + next);
        }
        (lines, placed)
    }

    /// Ctrl+arrow on a cell block: the whole columns or rows of `area` grow or shrink by `delta`
    /// each, and the table with them.
    pub(super) fn grow(&mut self, area: Area, axis: usize, delta: i64) -> bool {
        let (lines, placed) = self.grown_lines(&area, axis, delta);
        let mut chosen = area;
        (chosen.lo[axis], chosen.hi[axis]) = (placed[0], placed[placed.len() - 1]);
        self.chosen = Some(chosen);
        if lines == placed {
            return false;
        }
        self.move_lines(axis, |at| follow(&lines, &placed, at));
        true
    }

    /// Alt+arrow: the columns or rows of `area` grow or shrink and the one after them (before
    /// them, at the table's end) gives or takes the difference, so the table keeps its size.
    /// With `only` (Shift+arrow) just the cells level with the area move.
    pub(super) fn share(&mut self, area: Area, axis: usize, delta: i64, only: bool) -> bool {
        self.chosen = Some(area);
        let after = area.hi[axis] < self.whole().hi[axis];
        if !after && area.lo[axis] == 0 {
            return false;
        }
        let line = if after { area.hi[axis] } else { area.lo[axis] };
        let band = only.then(|| self.level_band(line, axis, &area));
        let (mut lines, mut placed) = self.grown_lines(&area, axis, delta);
        let mut grown = placed[placed.len() - 1] - lines[lines.len() - 1];
        // The neighbour keeps its least side.
        let room = self.pieces.iter()
            .filter(|piece| if after { piece.area.lo[axis] == line } else { piece.area.hi[axis] == line })
            .filter(|piece| piece.within(band, axis))
            .map(|piece| piece.area.side(axis) - self.least(piece, axis)).min().unwrap_or(0).max(0);
        if grown > room {
            let side = area.side(axis);
            placed = lines.iter().map(|at| lines[0] + (at - lines[0]) * (side + room) / side).collect();
            grown = room;
        }
        if grown == 0 {
            return false;
        }
        if !after {
            placed.iter_mut().for_each(|at| *at -= grown);
        }
        let moved = if after { line + grown } else { line - grown };
        if only {
            let own = self.inside(&area);
            for (index, piece) in self.pieces.iter_mut().enumerate() {
                if own.contains(&index) {
                    let piece = &mut piece.area;
                    (piece.lo[axis], piece.hi[axis]) = (follow(&lines, &placed, piece.lo[axis]), follow(&lines, &placed, piece.hi[axis]));
                } else if piece.within(band, axis) {
                    if piece.area.lo[axis] == line { piece.area.lo[axis] = moved; }
                    if piece.area.hi[axis] == line { piece.area.hi[axis] = moved; }
                }
            }
            self.heights |= axis == Y;
        } else {
            // The neighbour's far edge stays, and everything beyond it.
            let far = self.pieces.iter().filter_map(|piece| if after {
                (piece.area.lo[axis] == line).then_some(piece.area.hi[axis])
            } else {
                (piece.area.hi[axis] == line).then_some(piece.area.lo[axis])
            });
            let Some(far) = (if after { far.min() } else { far.max() }) else { return false };
            let place = if after { lines.len() } else { 0 };
            lines.insert(place, far);
            placed.insert(place, far);
            let (first, last) = (lines[0], lines[lines.len() - 1]);
            self.move_lines(axis, |at| if at <= first || at >= last { at } else { follow(&lines, &placed, at) });
        }
        let mut chosen = area;
        if after { chosen.hi[axis] = moved; } else { chosen.lo[axis] = moved; }
        self.chosen = Some(chosen);
        true
    }

    /// The stretch across `axis`, around `area`, over which the line at `line` can move by itself:
    /// no cell along the line reaches past its ends.
    fn level_band(&self, line: i64, axis: usize, area: &Area) -> (i64, i64) {
        let cross = 1 - axis;
        let mut band = (area.lo[cross], area.hi[cross]);
        loop {
            let before = band;
            for piece in &self.pieces {
                let along = piece.area.lo[axis] == line || piece.area.hi[axis] == line;
                if along && piece.area.lo[cross] < before.1 && before.0 < piece.area.hi[cross] {
                    band = (band.0.min(piece.area.lo[cross]), band.1.max(piece.area.hi[cross]));
                }
            }
            if band == before {
                return band;
            }
        }
    }

    /// A dragged cell border: the edge of the cell at `cell` (`far` its right or bottom one) moves
    /// by `delta`. Column lines share the change between their two sides unless `push`, which, as
    /// row lines always do, moves everything after the line; `only` moves the line just beside
    /// the cell. The table's own edges change its size.
    pub(super) fn drag(&mut self, cell: (u16, u16), axis: usize, far: bool, delta: i64, push: bool, only: bool) -> bool {
        let Some(index) = self.at_origin(cell) else { return false };
        let area = self.pieces[index].area;
        let line = if far { area.hi[axis] } else { area.lo[axis] };
        let outer = line == 0 || line == self.whole().hi[axis];
        let band = (only && !outer).then(|| self.level_band(line, axis, &area));
        let pushes = (push || axis == Y) && !only;
        // How far the cells on each side let it go.
        let spare = |before: bool| self.pieces.iter()
            .filter(|piece| if before { piece.area.hi[axis] == line } else { piece.area.lo[axis] == line })
            .filter(|piece| piece.within(band, axis))
            .map(|piece| (piece.area.side(axis) - self.least(piece, axis)).max(0)).min();
        let mut delta = delta;
        if let Some(back) = spare(true) { delta = delta.max(-back); }
        if let Some(ahead) = spare(false).filter(|_| !pushes || line == 0) { delta = delta.min(ahead); }
        if delta != 0 {
            if line == 0 {
                // The table's left or top edge: its first column or row takes the change.
                self.move_lines(axis, |at| if at > 0 { at - delta } else { 0 });
                self.shift[axis] += delta;
            } else if outer || pushes {
                self.move_lines(axis, |at| if at >= line { at + delta } else { at });
            } else {
                for piece in self.pieces.iter_mut().filter(|piece| piece.within(band, axis)) {
                    if piece.area.lo[axis] == line { piece.area.lo[axis] += delta; }
                    if piece.area.hi[axis] == line { piece.area.hi[axis] += delta; }
                }
                for (zone, _) in self.zones.iter_mut().filter(|_| band.is_none()) {
                    if zone.lo[axis] == line { zone.lo[axis] += delta; }
                    if zone.hi[axis] == line { zone.hi[axis] += delta; }
                }
                self.heights |= axis == Y;
            }
        }
        self.chosen = Some(self.pieces[index].area);
        delta != 0
    }

    /// A line drawn with 표 그리기 across `cells`, each with how far inside it the line runs along
    /// `axis`: each cell becomes two. Under a drawn row line go the paragraphs below it.
    pub(super) fn draw_line(&mut self, axis: usize, cells: &[((u16, u16), i64)]) -> bool {
        let mut level: Option<i64> = None;
        let mut drawn: Option<Area> = None;
        for &(cell, offset) in cells {
            let Some(index) = self.at_origin(cell) else { continue };
            let area = self.pieces[index].area;
            let near = self.near_line(axis, area.lo[axis] + offset, area.lo[axis], area.hi[axis]);
            let at = level.filter(|level| (level - near).abs() <= 300).unwrap_or(near);
            if at - area.lo[axis] < MIN_SIDE || area.hi[axis] - at < MIN_SIDE {
                continue;
            }
            level = Some(at);
            let mut below = area;
            below.lo[axis] = at;
            let mut other = Piece::new(below, &self.pieces[index].cell);
            let padding = self.pieces[index].cell.effective_padding(&self.padding);
            let piece = &mut self.pieces[index];
            piece.area.hi[axis] = at;
            piece.touched = true;
            if axis == Y {
                let cut = at - area.lo[Y] - i64::from(padding.top.max(0));
                let first_below = piece.cell.paragraphs.iter().enumerate().skip(1)
                    .find(|(_, paragraph)| paragraph.line_segs.first().is_some_and(|line| {
                        i64::from(line.vertical_pos) + i64::from(line.line_height) / 2 >= cut
                    })).map(|(index, _)| index);
                if let Some(first) = first_below {
                    other.cell.paragraphs = piece.cell.paragraphs.split_off(first);
                }
            }
            match &mut drawn {
                Some(all) => all.join(&area),
                None => drawn = Some(area),
            }
            self.pieces.push(other);
        }
        self.heights |= axis == Y && drawn.is_some();
        self.chosen = drawn;
        drawn.is_some()
    }

    /// 표 지우개 over the edges `(cell, side)` (0 left, 1 right, 2 top, 3 bottom). Two cells that
    /// share the whole edge become one; any other edge is given back to be drawn with no line,
    /// as `(piece, side)`.
    pub(super) fn erase(&mut self, edges: &[((u16, u16), u8)]) -> (bool, Vec<(usize, u8)>) {
        let homes: Vec<((u16, u16), Area)> = self.pieces.iter().filter_map(|piece| Some((piece.origin?, piece.area))).collect();
        let mut plain: Vec<(Area, u8)> = Vec::new();
        let mut merged = false;
        for &(cell, side) in edges {
            let Some(home) = homes.iter().find(|home| home.0 == cell).map(|home| home.1) else { continue };
            let Some(area) = self.pieces.iter().map(|piece| piece.area).find(|area| area.holds(&home)) else { continue };
            let (axis, far) = (if side < 2 { X } else { Y }, side % 2 == 1);
            let cross = 1 - axis;
            let line = if far { home.hi[axis] } else { home.lo[axis] };
            if line != (if far { area.hi[axis] } else { area.lo[axis] }) {
                // The line went with an edge rubbed out before it.
                continue;
            }
            let facing: Vec<Area> = self.pieces.iter().map(|piece| piece.area)
                .filter(|next| (if far { next.lo[axis] } else { next.hi[axis] }) == line).collect();
            if let Some(next) = facing.iter().find(|next| (next.lo[cross], next.hi[cross]) == (area.lo[cross], area.hi[cross])) {
                let mut both = area;
                both.join(next);
                merged |= self.merge(both);
            } else {
                plain.push((home, side));
                // The cells on the other side draw the same line.
                plain.extend(facing.iter().filter(|next| next.lo[cross] >= area.lo[cross] && next.hi[cross] <= area.hi[cross])
                    .map(|next| (*next, side ^ 1)));
            }
        }
        let mut bare = Vec::new();
        for (home, side) in plain {
            let Some(index) = self.pieces.iter().position(|piece| piece.area.holds(&home)) else { continue };
            let area = self.pieces[index].area;
            let axis = if side < 2 { X } else { Y };
            let still = if side % 2 == 1 { area.hi[axis] == home.hi[axis] } else { area.lo[axis] == home.lo[axis] };
            if still && !bare.contains(&(index, side)) {
                bare.push((index, side));
            }
        }
        (merged, bare)
    }

    /// 표 뒤집기 with merged cells: `turn` swaps rows and columns first, then the rows and the
    /// columns are mirrored. A turned table shares its width among its new columns and gives every
    /// row the tallest old height, as a turn without merged cells does. With `margins` the cells'
    /// own inner margins turn too.
    pub(super) fn flip(&mut self, turn: bool, mirror_rows: bool, mirror_columns: bool, margins: bool) {
        let whole = self.whole();
        if turn {
            let (xs, ys) = (self.lines(&whole, X), self.lines(&whole, Y));
            let tall = ys.windows(2).map(|pair| pair[1] - pair[0]).max().unwrap_or(1282).max(400);
            let (width, columns) = (whole.hi[X].max(1800), ys.len() as i64 - 1);
            let place = |lines: &[i64], at: i64| lines.iter().position(|line| *line == at).unwrap_or(0) as i64;
            for piece in &mut self.pieces {
                let area = piece.area;
                piece.area = Area {
                    lo: [width * place(&ys, area.lo[Y]) / columns, tall * place(&xs, area.lo[X])],
                    hi: [width * place(&ys, area.hi[Y]) / columns, tall * place(&xs, area.hi[X])],
                };
            }
            self.zones.clear();
        }
        let whole = self.whole();
        for (axis, mirrored) in [(X, mirror_columns), (Y, mirror_rows)] {
            if mirrored {
                for area in self.every_area() {
                    (area.lo[axis], area.hi[axis]) = (whole.hi[axis] - area.hi[axis], whole.hi[axis] - area.lo[axis]);
                }
            }
        }
        for piece in &mut self.pieces {
            piece.touched = true;
            if margins {
                turn_margins(&mut piece.cell.padding, turn, mirror_rows, mirror_columns);
            }
        }
        self.heights = true;
    }

    /// The rows 정렬 moves in `area`: the tops and bottoms of the bands no cell of the area crosses.
    pub(super) fn bands(&self, area: &Area) -> Vec<(i64, i64)> {
        let lines: Vec<i64> = self.lines(area, Y).into_iter()
            .filter(|&line| !self.pieces.iter().any(|piece| area.holds(&piece.area) && piece.area.lo[Y] < line && line < piece.area.hi[Y]))
            .collect();
        lines.windows(2).map(|pair| (pair[0], pair[1])).collect()
    }

    /// The cells of one band in reading order.
    pub(super) fn band_cells(&self, area: &Area, band: (i64, i64)) -> Vec<usize> {
        self.inside(&Area { lo: [area.lo[X], band.0], hi: [area.hi[X], band.1] })
    }

    /// 정렬: band `order[n]` comes to place n. The cells keep their look and give up their text;
    /// rows across the whole table take their heights along.
    pub(super) fn reorder(&mut self, area: Area, order: &[usize]) -> bool {
        self.chosen = Some(area);
        let bands = self.bands(&area);
        let mut seen = order.to_vec();
        seen.sort_unstable();
        if bands.len() < 2 || seen != (0..bands.len()).collect::<Vec<_>>() {
            return false;
        }
        let cells: Vec<Vec<usize>> = bands.iter().map(|&band| self.band_cells(&area, band)).collect();
        // Rows of one cell height each may differ in height; bands of merged cells must match.
        let simple = cells.iter().zip(&bands).all(|(row, band)| row.iter().all(|&index| {
            let area = self.pieces[index].area;
            (area.lo[Y], area.hi[Y]) == *band
        }));
        let layout = |place: usize| cells[place].iter().map(|&index| {
            let area = self.pieces[index].area;
            let down = if simple { (0, 0) } else { (area.lo[Y] - bands[place].0, area.hi[Y] - bands[place].0) };
            (area.lo[X], area.hi[X], down)
        }).collect::<Vec<_>>();
        if (1..bands.len()).any(|place| layout(place) != layout(0)) {
            return false;
        }
        let texts: Vec<Vec<Vec<Paragraph>>> = cells.iter()
            .map(|row| row.iter().map(|&index| self.pieces[index].cell.paragraphs.clone()).collect()).collect();
        for (place, &from) in order.iter().enumerate() {
            for (&index, text) in cells[place].iter().zip(&texts[from]) {
                self.pieces[index].cell.paragraphs = text.clone();
                self.pieces[index].touched = true;
            }
        }
        if simple && area.lo[X] == 0 && area.hi[X] == self.whole().hi[X] {
            let mut top = area.lo[Y];
            for (place, &from) in order.iter().enumerate() {
                let height = bands[from].1 - bands[from].0;
                for &index in &cells[place] {
                    (self.pieces[index].area.lo[Y], self.pieces[index].area.hi[Y]) = (top, top + height);
                }
                top += height;
            }
            self.heights = true;
        }
        true
    }

    fn grid(&self, axis: usize) -> Vec<i64> {
        let mut lines: Vec<i64> = self.pieces.iter().flat_map(|piece| [piece.area.lo[axis], piece.area.hi[axis]]).collect();
        lines.sort_unstable();
        lines.dedup();
        lines
    }

    /// The table again: its grid made from the lines of the pieces. `None` when they no longer
    /// cover it or it would be too large. Also gives the cells whose text has to be laid out again.
    pub(super) fn write(&self, table: &Table) -> Option<(Table, Vec<usize>)> {
        if !self.tiles() {
            return None;
        }
        let (xs, ys) = (self.grid(X), self.grid(Y));
        let (columns, rows) = (u16::try_from(xs.len() - 1).ok()?, u16::try_from(ys.len() - 1).ok()?);
        if columns > 256 || usize::from(columns) * usize::from(rows) > 1_000_000 {
            return None;
        }
        let place = |lines: &[i64], at: i64| lines.binary_search(&at).ok().map(|index| index as u16);
        let mut made: Vec<(bool, Cell)> = Vec::with_capacity(self.pieces.len());
        for piece in &self.pieces {
            let mut cell = piece.cell.clone();
            let (left, top) = (place(&xs, piece.area.lo[X])?, place(&ys, piece.area.lo[Y])?);
            (cell.col, cell.row) = (left, top);
            (cell.col_span, cell.row_span) = (place(&xs, piece.area.hi[X])? - left, place(&ys, piece.area.hi[Y])? - top);
            let size = |axis: usize| u32::try_from(piece.area.side(axis)).ok().filter(|&side| side < i32::MAX as u32 / 2);
            if piece.resized(X) {
                let width = size(X)?;
                // LIST_HEADER also holds the width of the cell's text area, which moves along.
                if let Some(bytes) = cell.raw_list_extra.get_mut(0..4) {
                    let before = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                    let after = (i64::from(before) + i64::from(width) - i64::from(cell.width)).max(0);
                    if before != 0 {
                        bytes.copy_from_slice(&u32::try_from(after).ok()?.to_le_bytes());
                    }
                }
                cell.width = width;
            }
            if self.heights || piece.resized(Y) {
                cell.height = size(Y)?;
            }
            made.push((piece.touched || piece.resized(X), cell));
        }
        made.sort_by_key(|(_, cell)| (cell.row, cell.col));
        let reflow = made.iter().enumerate().filter(|(_, (reflow, _))| *reflow).map(|(index, _)| index).collect();
        let mut next = table.clone();
        next.cells = made.into_iter().map(|(_, cell)| cell).collect();
        (next.row_count, next.col_count) = (rows, columns);
        next.row_sizes = vec![0; usize::from(rows)];
        for cell in &next.cells {
            next.row_sizes[usize::from(cell.row)] += 1;
        }
        let nearest = |lines: &[i64], at: i64| lines.iter().enumerate().min_by_key(|(_, line)| (*line - at).abs()).map(|(index, _)| index as u16);
        next.zones = self.zones.iter().filter_map(|(zone, id)| {
            let (left, right) = (nearest(&xs, zone.lo[X])?, nearest(&xs, zone.hi[X])?);
            let (top, bottom) = (nearest(&ys, zone.lo[Y])?, nearest(&ys, zone.hi[Y])?);
            (left < right && top < bottom).then(|| TableZone {
                start_col: left, start_row: top, end_col: right - 1, end_row: bottom - 1, border_fill_id: *id,
            })
        }).collect();
        next.rebuild_grid();
        let whole = self.whole();
        let sized = |before: u32, axis: usize| -> Option<u32> {
            let delta = whole.hi[axis] - self.was[axis];
            if delta == 0 {
                return Some(before);
            }
            u32::try_from(if before == 0 { whole.hi[axis] } else { (i64::from(before) + delta).max(MIN_SIDE) }).ok()
        };
        next.common.width = sized(table.common.width, X)?;
        next.common.height = if self.heights && table.cell_spacing == 0 { u32::try_from(whole.hi[Y]).ok()? } else { sized(table.common.height, Y)? };
        let moved = |before: u32, by: i64| (i64::from(before as i32) + by).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32 as u32;
        if !table.common.treat_as_char {
            next.common.horizontal_offset = moved(table.common.horizontal_offset, self.shift[X]);
            next.common.vertical_offset = moved(table.common.vertical_offset, self.shift[Y]);
        }
        store_common(&mut next);
        Some((next, reflow))
    }

    /// The starts of the first and last cells of the chosen area in the grid [`Self::write`] makes.
    pub(super) fn chosen_cells(&self) -> Option<((u16, u16), (u16, u16))> {
        let area = self.chosen?;
        let (xs, ys, whole) = (self.grid(X), self.grid(Y), self.whole());
        let start = |at: [i64; 2]| {
            let at = [at[X].clamp(0, whole.hi[X] - 1), at[Y].clamp(0, whole.hi[Y] - 1)];
            let piece = self.pieces.iter().find(|piece| (0..2).all(|axis| piece.area.lo[axis] <= at[axis] && at[axis] < piece.area.hi[axis]))?;
            Some((ys.binary_search(&piece.area.lo[Y]).ok()? as u16, xs.binary_search(&piece.area.lo[X]).ok()? as u16))
        };
        Some((start(area.lo)?, start([area.hi[X] - 1, area.hi[Y] - 1])?))
    }
}

/// Puts the table's offsets and size into the control bytes the HWP writer reuses.
pub(super) fn store_common(table: &mut Table) {
    let common = &table.common;
    for (range, value) in [
        (4..8, common.vertical_offset), (8..12, common.horizontal_offset), (12..16, common.width), (16..20, common.height),
    ] {
        if let Some(bytes) = table.raw_ctrl_data.get_mut(range) {
            bytes.copy_from_slice(&value.to_le_bytes());
        }
    }
    if table.raw_ctrl_seal.is_some() {
        table.raw_ctrl_seal = Some(::rhwp::model::raw_provenance::record_digest(&table.common));
    }
}

pub(super) fn is_blank(cell: &Cell) -> bool {
    matches!(cell.paragraphs.as_slice(), [only] if only.text.is_empty() && only.controls.is_empty())
}

/// Inner margins turned with their cell or table.
pub(super) fn turn_margins(padding: &mut Padding, turn: bool, mirror_rows: bool, mirror_columns: bool) {
    if turn {
        *padding = Padding { left: padding.top, right: padding.bottom, top: padding.left, bottom: padding.right };
    }
    if mirror_rows {
        std::mem::swap(&mut padding.top, &mut padding.bottom);
    }
    if mirror_columns {
        std::mem::swap(&mut padding.left, &mut padding.right);
    }
}
