//! 쪽 배열 (확대/축소 › 쪽 배열): how many pages the editing view shows beside each other. The page
//! that holds the caret stays the one that is edited; `page::View` places it in its cell and the
//! other cells are painted from the same document.

use std::cell::Cell;

/// Space between two pages shown beside or under each other, in DIPs.
pub(crate) const GAP: f32 = 14.0;
/// The most pages across and down 여러 쪽 takes, as Hangul's 쪽 배열 grid.
pub(crate) const MAX_COLUMNS: u8 = 8;
pub(crate) const MAX_ROWS: u8 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Arrangement {
    /// 한 쪽.
    #[default]
    Single,
    /// 자동: as many pages across as the window holds at the current zoom.
    Auto,
    /// 두 쪽.
    Two,
    /// 맞쪽: page 1 alone on the right, then even pages left and odd pages right.
    Facing,
    /// 여러 쪽.
    Grid { columns: u8, rows: u8 },
}

impl Arrangement {
    pub(crate) fn to_text(self) -> String {
        match self {
            Self::Single => "1".to_owned(),
            Self::Auto => "auto".to_owned(),
            Self::Two => "2".to_owned(),
            Self::Facing => "facing".to_owned(),
            Self::Grid { columns, rows } => format!("{columns}x{rows}"),
        }
    }

    pub(crate) fn from_text(text: &str) -> Self {
        match text.trim() {
            "auto" => Self::Auto,
            "2" => Self::Two,
            "facing" => Self::Facing,
            other => other.split_once('x')
                .and_then(|(columns, rows)| Some((columns.parse::<u8>().ok()?, rows.parse::<u8>().ok()?)))
                .filter(|(columns, rows)| (1..=MAX_COLUMNS).contains(columns) && (1..=MAX_ROWS).contains(rows))
                .map_or(Self::Single, |(columns, rows)| Self::Grid { columns, rows }),
        }
    }

    /// Pages across and down; `fitting` is how many fit across for 자동.
    fn cells(self, fitting: u32) -> (u32, u32) {
        match self {
            Self::Single => (1, 1),
            Self::Auto => (fitting.clamp(1, u32::from(MAX_COLUMNS)), 1),
            Self::Two | Self::Facing => (2, 1),
            Self::Grid { columns, rows } => (u32::from(columns.max(1)), u32::from(rows.max(1))),
        }
    }
}

thread_local! {
    static ARRANGEMENT: Cell<Arrangement> = const { Cell::new(Arrangement::Single) };
    /// The page `page::View` places: the one shown for editing, or the one being painted.
    static CURRENT: Cell<u32> = const { Cell::new(0) };
}

pub(crate) fn arrangement() -> Arrangement {
    ARRANGEMENT.get()
}

pub(crate) fn set_arrangement(arrangement: Arrangement) {
    ARRANGEMENT.set(arrangement);
}

/// Names the page whose place `page::View::page` gives.
pub(crate) fn set_current_page(page: u32) {
    CURRENT.set(page);
}

/// The cells of the view and the one that holds the current page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cells {
    pub(crate) columns: u32,
    pub(crate) rows: u32,
    pub(crate) column: u32,
    pub(crate) row: u32,
    /// The page the first cell would hold; -1 when 맞쪽 leaves it empty.
    first: i64,
}

impl Cells {
    /// The pages of the other cells, each with how many columns and rows it is from the current
    /// page's cell.
    pub(crate) fn others(self, count: u32) -> Vec<(u32, i32, i32)> {
        (0..self.rows).flat_map(|row| (0..self.columns).map(move |column| (column, row)))
            .filter(|cell| *cell != (self.column, self.row))
            .filter_map(|(column, row)| {
                let page = u32::try_from(self.first + i64::from(row * self.columns + column)).ok().filter(|page| *page < count)?;
                Some((page, column as i32 - self.column as i32, row as i32 - self.row as i32))
            })
            .collect()
    }
}

/// The cells for the current page, with `fitting` pages across for 자동.
pub(crate) fn cells(fitting: u32) -> Cells {
    let arrangement = ARRANGEMENT.get();
    let (columns, rows) = arrangement.cells(fitting);
    // 맞쪽 starts with an empty left side.
    let lead = u32::from(arrangement == Arrangement::Facing);
    let slot = CURRENT.get().saturating_add(lead);
    let group = columns * rows;
    let place = slot % group;
    Cells {
        columns, rows, column: place % columns, row: place / columns,
        first: i64::from(slot - place) - i64::from(lead),
    }
}
