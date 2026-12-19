//! Original line icons for the Hangul-style ribbon, drawn on a 24-unit grid.

use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

use super::palette::*;
use super::{Align, Canvas, Font, Rect, rgb};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Icon {
    // Clipboard and editing.
    Cut, Copy, Paste, FormatPainter, ClearMarks, CharShape, ParaShape, Style, Find, Replace, Sort,
    // Page layout.
    Portrait, Landscape, PageMargin, MasterPage, Columns, EditPaper, TextDirection, Header, Footer, PageBorder,
    PageNumber, NewNumber, HidePage, LineNumbers, PageBreak, ColumnBreak, EraseBreak, ColumnSetting, ColumnSetBreak,
    SectionSetting, SectionBreak, Label, Manuscript,
    // Objects.
    Shape, Picture, Table, Chart, SelectObject, ProtectObject, Glyph, Equation, Ole, FormObject, Field,
    Footnote, Endnote, Memo, ProofMark, Bookmark, CrossRef, Hyperlink, Symbol, InputHelper, Hanja, ShapeGallery,
    // View.
    PageOutline, DocumentColor, Grid, Guides, HanjaShow, TaskPane, SplitView, Arrange, SwitchWindow, ZoomOut, ZoomIn,
    Zoom100, FitPage, FitWidth,
    // Security.
    Password, PasswordChange, Distribute, DistributeEdit, DistributePassword, ProtectText, PrivacyFind, PrivacyRelease,
    PrivacyPassword, DocumentSecurity,
    // Review.
    History, Compare, TrackChanges, ShowChanges, ViewChanges, Original, OriginalChanges, FinalChanges, Final, Apply,
    Reject, PreviousChange, NextChange, NewMemo, MemoMenu,
    // Tools.
    Index, Contents, Citation, BlockCalc, Macro, Spelling, QuickCorrect, Dictionary, Translate, Presentation,
    Keyboard, UserSettings, Preferences, PrivacyChange, Asset, Assistant, StyleAdd, ParaAlign, Outline, Numbering,
    Bullets,
    // Format bar.
    New, Open, Save, Print, Preview, Undo, Redo, StyleMark, FontMark, Bold, Italic, Underline, Strike, FontColor,
    Highlight, Superscript, Subscript, AlignJustify, AlignLeft, AlignCenter, AlignRight, AlignDistribute, AlignSplit,
    LineSpacing, IndentMore, IndentLess,
    // Status and tab rows.
    DocumentList, ViewNormal, ViewWidth, ViewPage, ViewFit, Magnifier, Login, Gear, Expand, Hand, Help,
    // File menu.
    PdfDocument, PictureDocument, SaveAs, Info, Braille, StatusFit,
    // Dialogs.
    BindOne, BindTwo, BindTop, OutlineGlyph, ShadowGlyph, EmbossGlyph, EngraveGlyph, PlainGlyph, SuperBox, SubBox,
    RubyAbove, RubyBelow,
    // Lines, fills and places of objects.
    LineColour, LineWidth, LineKind, Arrowhead, FillColour, ShadeUp, ShadeDown, ObjectShadow, TurnObject, AlignObjects, AsCharacter,
    WrapSquare, WrapTopBottom, InFront, BehindText, Forward, Backward, GroupObjects, Caption, TextBox, PolygonEdit, Connector, ObjectLook,
    ObjectProperties, ObjectNote,
    // Pictures.
    Crop, PictureReset, Brightness, Contrast, Tone, Reflection, Glow, SoftEdge, PictureMargin, ReducePicture, ReplacePicture,
    Video, Sound,
    // Tables.
    RowAbove, RowBelow, ColumnLeft, ColumnRight, DeleteStrip, SplitCell, MergeCell, EqualHeight, EqualWidth, SplitTable, JoinTable,
    FlipTable, CellBorder, CellFill, CellAlign, DrawTable, EraseTable, TableDesign, Formula, Thousands, AutoFill, TableBreak, TableSize,
    // 바탕쪽, 머리말/꼬리말, 주석, 메모, 양식 개체 and XML.
    MasterBoth, MasterOdd, MasterEven, MasterLast, MasterPage1, PreviousItem, NextItem, DeleteItem, CloseScreen, Link, Overlap, Import,
    ConvertNotes, MemoGuide, MemoPane, PushButton, CheckBox, ComboBox, ListBox, RadioButton, EditBox, FormScroll, FormDesign, RadioGroup,
    XmlDocument, XmlField, XmlGroup, Validate,
    // Text.
    Calendar, Phrase, CharSpacing, CharWidth, CharBorder, ParagraphOptions, LineTabs, StyleMadang, PageCopy, PagePaste, Toolbars, Pages,
    ZoomLock, MailMerge, AddIn,
}

/// Pen draws in a 24-unit grid placed at (x, y) and scaled to `size` pixels.
struct Pen<'a, 'b> {
    canvas: &'a Canvas<'b>,
    x: f32,
    y: f32,
    k: f32,
    enabled: bool,
    /// Replaces the icon's ink, as a user skin's 오른쪽 위 아이콘 색 does.
    ink: Option<D2D1_COLOR_F>,
}

impl Pen<'_, '_> {
    fn c(&self, colour: D2D1_COLOR_F) -> D2D1_COLOR_F {
        if colour == INK && self.ink.is_some() { self.ink.unwrap_or(INK) } else if self.enabled { colour } else if colour == PAPER { PAPER } else { rgb_fade(colour) }
    }
    fn px(&self, value: f32) -> f32 { self.x + value * self.k }
    fn py(&self, value: f32) -> f32 { self.y + value * self.k }
    fn r(&self, l: f32, t: f32, r: f32, b: f32) -> Rect { Rect::new(self.px(l), self.py(t), self.px(r), self.py(b)) }
    fn w(&self) -> f32 { (self.k * 1.0).max(1.0) }

    fn fill(&self, l: f32, t: f32, r: f32, b: f32, colour: D2D1_COLOR_F) {
        self.canvas.fill(self.r(l, t, r, b), self.c(colour));
    }
    fn frame(&self, l: f32, t: f32, r: f32, b: f32, colour: D2D1_COLOR_F) {
        self.canvas.outline(self.r(l, t, r, b), self.c(colour), self.w());
    }
    fn boxed(&self, l: f32, t: f32, r: f32, b: f32, fill: D2D1_COLOR_F, edge: D2D1_COLOR_F) {
        self.fill(l, t, r, b, fill);
        self.frame(l, t, r, b, edge);
    }
    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, colour: D2D1_COLOR_F) {
        self.canvas.line(self.px(x1), self.py(y1), self.px(x2), self.py(y2), self.c(colour), self.w());
    }
    fn thick(&self, x1: f32, y1: f32, x2: f32, y2: f32, colour: D2D1_COLOR_F, width: f32) {
        self.canvas.line(self.px(x1), self.py(y1), self.px(x2), self.py(y2), self.c(colour), width * self.k);
    }
    fn poly(&self, points: &[(f32, f32)], colour: D2D1_COLOR_F, fill: bool) {
        let points: Vec<_> = points.iter().map(|&(x, y)| (self.px(x), self.py(y))).collect();
        self.canvas.path(&points, self.c(colour), fill, true, self.w());
    }
    fn open(&self, points: &[(f32, f32)], colour: D2D1_COLOR_F) {
        let points: Vec<_> = points.iter().map(|&(x, y)| (self.px(x), self.py(y))).collect();
        self.canvas.path(&points, self.c(colour), false, false, self.w());
    }
    fn circle(&self, cx: f32, cy: f32, r: f32, colour: D2D1_COLOR_F, fill: bool) {
        self.canvas.ellipse(self.px(cx), self.py(cy), r * self.k, r * self.k, self.c(colour), fill, self.w());
    }
    fn label(&self, text: &str, l: f32, t: f32, r: f32, b: f32, colour: D2D1_COLOR_F, font: Font) {
        self.canvas.text(text, self.r(l, t, r, b), font, Align::Center, self.c(colour));
    }
    /// A page with a folded corner and optional text lines.
    fn page(&self, l: f32, t: f32, r: f32, b: f32, lines: usize) {
        self.poly(&[(l, t), (r - 4.0, t), (r, t + 4.0), (r, b), (l, b)], PAPER, true);
        self.poly(&[(l, t), (r - 4.0, t), (r, t + 4.0), (r, b), (l, b)], INK, false);
        self.open(&[(r - 4.0, t), (r - 4.0, t + 4.0), (r, t + 4.0)], INK);
        for index in 0..lines {
            let y = t + 6.0 + index as f32 * 3.0;
            if y < b - 2.0 {
                self.line(l + 3.0, y, r - 3.0, y, INK);
            }
        }
    }
    fn lines(&self, l: f32, t: f32, r: f32, count: usize, gap: f32, colour: D2D1_COLOR_F) {
        for index in 0..count {
            let y = t + index as f32 * gap;
            self.line(l, y, r, y, colour);
        }
    }
    fn badge_x(&self, cx: f32, cy: f32) {
        self.thick(cx - 3.0, cy - 3.0, cx + 3.0, cy + 3.0, RED, 1.6);
        self.thick(cx + 3.0, cy - 3.0, cx - 3.0, cy + 3.0, RED, 1.6);
    }
    fn lock(&self, cx: f32, cy: f32, colour: D2D1_COLOR_F) {
        self.open(&[(cx - 3.0, cy - 1.0), (cx - 3.0, cy - 4.0), (cx - 1.5, cy - 5.5), (cx + 1.5, cy - 5.5),
            (cx + 3.0, cy - 4.0), (cx + 3.0, cy - 1.0)], INK);
        self.fill(cx - 4.5, cy - 1.0, cx + 4.5, cy + 5.0, colour);
    }
    fn magnifier(&self, cx: f32, cy: f32, r: f32) {
        self.circle(cx, cy, r, INK, false);
        self.thick(cx + r * 0.7, cy + r * 0.7, cx + r * 1.7, cy + r * 1.7, INK, 2.0);
    }
    fn arrow_right(&self, x1: f32, y: f32, x2: f32, colour: D2D1_COLOR_F) {
        self.line(x1, y, x2, y, colour);
        self.open(&[(x2 - 3.0, y - 3.0), (x2, y), (x2 - 3.0, y + 3.0)], colour);
    }
}

fn rgb_fade(colour: D2D1_COLOR_F) -> D2D1_COLOR_F {
    let grey = (colour.r + colour.g + colour.b) / 3.0;
    let mix = |value: f32| value * 0.25 + grey * 0.25 + 0.5 * 0.82;
    D2D1_COLOR_F { r: mix(colour.r), g: mix(colour.g), b: mix(colour.b), a: 1.0 }
}

/// Draws `icon` into a `size` pixel square whose top-left corner is (x, y).
pub(crate) fn draw(canvas: &Canvas<'_>, icon: Icon, x: f32, y: f32, size: f32, enabled: bool) {
    draw_inked(canvas, icon, x, y, size, enabled, None);
}

/// Draws `icon` with its ink replaced by `ink` when one is given.
pub(crate) fn draw_inked(canvas: &Canvas<'_>, icon: Icon, x: f32, y: f32, size: f32, enabled: bool, ink: Option<D2D1_COLOR_F>) {
    let p = Pen { canvas, x, y, k: size / 24.0, enabled, ink };
    use Icon::*;
    match icon {
        Cut => {
            p.circle(7.0, 18.0, 3.0, INK, false);
            p.circle(17.0, 18.0, 3.0, INK, false);
            p.line(9.0, 16.0, 17.0, 3.0, INK);
            p.line(15.0, 16.0, 7.0, 3.0, INK);
        }
        Copy => {
            p.page(4.0, 3.0, 15.0, 17.0, 3);
            p.page(9.0, 7.0, 20.0, 21.0, 3);
        }
        Paste => {
            p.boxed(4.0, 4.0, 18.0, 21.0, YELLOW, ORANGE);
            p.boxed(8.0, 2.0, 14.0, 6.0, PAPER, INK);
            p.page(10.0, 9.0, 21.0, 22.0, 3);
        }
        FormatPainter => {
            p.boxed(4.0, 3.0, 17.0, 9.0, BLUE, INK);
            p.line(17.0, 6.0, 20.0, 6.0, INK);
            p.open(&[(20.0, 6.0), (20.0, 12.0), (11.0, 12.0), (11.0, 15.0)], INK);
            p.boxed(9.5, 15.0, 12.5, 22.0, INK, INK);
        }
        ClearMarks => {
            p.label("[###]", 0.0, 1.0, 24.0, 11.0, INK, Font::Ruler);
            p.badge_x(14.0, 17.0);
        }
        CharShape => {
            p.label("가", 1.0, 1.0, 13.0, 13.0, INK, Font::Glyph);
            p.label("가", 10.0, 9.0, 23.0, 22.0, BLUE, Font::GlyphItalic);
        }
        ParaShape => {
            p.lines(3.0, 5.0, 19.0, 4, 4.0, INK);
            p.open(&[(6.0, 19.0), (10.0, 22.0), (21.0, 13.0)], BLUE);
        }
        Style => {
            p.lines(3.0, 5.0, 12.0, 4, 4.0, INK);
            p.label("A", 11.0, 4.0, 23.0, 20.0, BLUE, Font::Glyph);
            p.line(12.0, 21.0, 22.0, 21.0, BLUE);
        }
        Find => {
            p.boxed(3.0, 6.0, 10.0, 20.0, INK, INK);
            p.boxed(14.0, 6.0, 21.0, 20.0, INK, INK);
            p.fill(9.0, 9.0, 15.0, 13.0, INK);
            p.fill(5.0, 3.0, 9.0, 6.0, INK);
            p.fill(15.0, 3.0, 19.0, 6.0, INK);
        }
        Replace => {
            p.label("가", 1.0, 9.0, 12.0, 22.0, INK, Font::Glyph);
            p.label("水", 11.0, 1.0, 23.0, 13.0, BLUE, Font::Glyph);
            p.open(&[(5.0, 8.0), (5.0, 4.0), (10.0, 4.0)], INK);
            p.open(&[(8.0, 2.0), (10.0, 4.0), (8.0, 6.0)], INK);
        }
        Sort => {
            p.label("가", 2.0, 2.0, 13.0, 12.0, RED, Font::Label);
            p.label("나", 2.0, 12.0, 13.0, 22.0, INK, Font::Label);
            p.line(18.0, 3.0, 18.0, 20.0, BLUE);
            p.open(&[(15.0, 17.0), (18.0, 20.0), (21.0, 17.0)], BLUE);
        }
        Portrait => {
            p.boxed(5.0, 2.0, 19.0, 22.0, PAPER, INK);
            p.lines(8.0, 6.0, 16.0, 5, 3.0, INK);
        }
        Landscape => {
            p.boxed(2.0, 5.0, 22.0, 19.0, PAPER, INK);
            p.lines(5.0, 8.0, 19.0, 4, 3.0, INK);
        }
        PageMargin => {
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, RED);
            p.frame(7.0, 5.0, 17.0, 19.0, RED);
        }
        MasterPage => {
            p.boxed(3.0, 3.0, 11.0, 21.0, PAPER, INK);
            p.boxed(13.0, 3.0, 21.0, 21.0, PAPER, INK);
            p.fill(4.0, 4.0, 10.0, 9.0, RED);
            p.fill(14.0, 4.0, 20.0, 9.0, RED);
            p.lines(5.0, 13.0, 9.0, 3, 3.0, INK);
            p.lines(15.0, 13.0, 19.0, 3, 3.0, INK);
        }
        Columns | ColumnSetting => {
            p.lines(3.0, 4.0, 10.0, 6, 3.4, INK);
            p.lines(14.0, 4.0, 21.0, 6, 3.4, INK);
        }
        EditPaper => {
            p.page(4.0, 6.0, 16.0, 22.0, 0);
            p.page(8.0, 2.0, 20.0, 18.0, 3);
        }
        TextDirection => {
            p.label("가", 2.0, 2.0, 13.0, 12.0, INK, Font::Label);
            p.label("나", 2.0, 12.0, 13.0, 22.0, INK, Font::Label);
            p.open(&[(17.0, 3.0), (17.0, 20.0)], BLUE);
            p.open(&[(14.0, 17.0), (17.0, 20.0), (20.0, 17.0)], BLUE);
        }
        Header => {
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, INK);
            p.fill(5.0, 3.0, 19.0, 8.0, ORANGE);
            p.lines(7.0, 12.0, 17.0, 3, 3.0, INK);
        }
        Footer => {
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, INK);
            p.fill(5.0, 16.0, 19.0, 21.0, ORANGE);
            p.lines(7.0, 6.0, 17.0, 3, 3.0, INK);
        }
        PageBorder => {
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, INK);
            p.frame(6.0, 4.0, 18.0, 20.0, BLUE);
            p.circle(12.0, 12.0, 3.0, GREEN, true);
        }
        PageNumber => {
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, INK);
            p.label("-1-", 4.0, 13.0, 20.0, 21.0, BLUE, Font::Ruler);
        }
        NewNumber => {
            p.boxed(7.0, 2.0, 21.0, 18.0, PAPER, INK);
            p.boxed(3.0, 7.0, 17.0, 22.0, PAPER, INK);
            p.label("-1-", 3.0, 12.0, 17.0, 20.0, BLUE, Font::Ruler);
        }
        HidePage => {
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, INK);
            p.label("-1-", 4.0, 7.0, 20.0, 15.0, INK, Font::Ruler);
            p.badge_x(16.0, 18.0);
        }
        LineNumbers => {
            p.label("1", 2.0, 2.0, 8.0, 8.0, INK, Font::Ruler);
            p.label("2", 2.0, 9.0, 8.0, 15.0, INK, Font::Ruler);
            p.label("3", 2.0, 16.0, 8.0, 22.0, INK, Font::Ruler);
            p.lines(10.0, 5.0, 22.0, 3, 7.0, INK);
        }
        PageBreak => {
            p.line(3.0, 4.0, 13.0, 4.0, INK);
            p.line(3.0, 20.0, 13.0, 20.0, INK);
            p.line(16.0, 4.0, 16.0, 20.0, BLUE);
            p.arrow_right(4.0, 12.0, 14.0, BLUE);
        }
        ColumnBreak => {
            p.lines(3.0, 5.0, 21.0, 4, 3.0, INK);
            p.lines(3.0, 17.0, 14.0, 2, 3.0, INK);
        }
        EraseBreak => {
            p.lines(3.0, 5.0, 16.0, 3, 4.0, INK);
            p.badge_x(16.0, 17.0);
        }
        ColumnSetBreak => {
            p.lines(3.0, 4.0, 21.0, 2, 3.0, INK);
            p.lines(3.0, 13.0, 10.0, 3, 3.0, INK);
            p.lines(14.0, 13.0, 21.0, 3, 3.0, INK);
        }
        SectionSetting => {
            p.open(&[(4.0, 3.0), (4.0, 7.0), (20.0, 7.0), (20.0, 3.0)], GREEN);
            p.line(12.0, 9.0, 12.0, 20.0, INK);
            p.open(&[(8.0, 16.0), (12.0, 20.0), (16.0, 16.0)], INK);
        }
        SectionBreak => {
            p.open(&[(4.0, 3.0), (4.0, 7.0), (20.0, 7.0), (20.0, 3.0)], INK);
            p.open(&[(4.0, 21.0), (4.0, 17.0), (20.0, 17.0), (20.0, 21.0)], INK);
            p.open(&[(9.0, 12.0), (12.0, 9.0), (15.0, 12.0)], BLUE);
            p.open(&[(9.0, 12.0), (12.0, 15.0), (15.0, 12.0)], BLUE);
        }
        Label => {
            p.boxed(3.0, 2.0, 21.0, 22.0, PAPER, RED);
            for row in 0..3 {
                let t = 4.0 + row as f32 * 6.0;
                p.fill(5.0, t, 11.0, t + 4.0, RED);
                p.fill(13.0, t, 19.0, t + 4.0, RED);
            }
        }
        Manuscript => {
            p.boxed(3.0, 2.0, 21.0, 22.0, PAPER, RED);
            for index in 1..4 {
                let v = 2.0 + index as f32 * 4.5;
                p.line(v + 1.0, 2.0, v + 1.0, 22.0, RED);
                p.line(3.0, v + 1.0, 21.0, v + 1.0, RED);
            }
        }
        Shape | ShapeGallery => {
            p.boxed(3.0, 10.0, 14.0, 21.0, SKY, BLUE);
            p.circle(15.0, 9.0, 6.0, ORANGE, true);
            p.poly(&[(15.0, 3.0), (21.0, 13.0), (9.0, 13.0)], INK, false);
        }
        Picture => {
            p.boxed(2.0, 4.0, 22.0, 20.0, SKY, BLUE);
            p.poly(&[(2.0, 20.0), (9.0, 12.0), (14.0, 17.0), (17.0, 14.0), (22.0, 20.0)], GREEN, true);
            p.circle(16.0, 8.5, 2.2, YELLOW, true);
        }
        Table => {
            p.boxed(2.0, 3.0, 22.0, 21.0, PAPER, BLUE);
            p.fill(2.0, 3.0, 22.0, 7.5, SKY);
            p.frame(2.0, 3.0, 22.0, 21.0, BLUE);
            for x in [8.7, 15.3] { p.line(x, 3.0, x, 21.0, BLUE); }
            for y in [7.5, 12.0, 16.5] { p.line(2.0, y, 22.0, y, BLUE); }
        }
        Chart => {
            p.fill(3.0, 13.0, 7.0, 21.0, GREEN);
            p.fill(10.0, 5.0, 14.0, 21.0, BLUE);
            p.fill(17.0, 9.0, 21.0, 21.0, ORANGE);
            p.line(2.0, 21.5, 22.0, 21.5, INK);
        }
        SelectObject => {
            for (x, y) in [(3.0, 3.0), (11.0, 3.0), (17.0, 3.0), (3.0, 11.0), (3.0, 17.0), (17.0, 11.0)] {
                p.fill(x, y, x + 3.0, y + 3.0, BLUE);
            }
            p.frame(4.5, 4.5, 18.5, 18.5, BLUE);
            p.poly(&[(13.0, 12.0), (22.0, 18.0), (18.0, 18.5), (20.0, 23.0), (18.5, 23.5), (16.5, 19.5), (13.5, 22.0)], INK, true);
        }
        ProtectObject => {
            p.frame(3.0, 3.0, 16.0, 16.0, INK);
            p.lock(17.0, 17.0, INK);
        }
        Glyph => {
            p.boxed(2.0, 5.0, 22.0, 19.0, PAPER, BLUE);
            p.label("가나다", 2.0, 5.0, 22.0, 19.0, BLUE, Font::Ruler);
        }
        Equation => {
            p.open(&[(3.0, 14.0), (6.0, 14.0), (9.0, 21.0), (13.0, 4.0), (22.0, 4.0)], BLUE);
            p.label("x", 12.0, 8.0, 22.0, 20.0, INK, Font::GlyphItalic);
        }
        Ole => {
            p.boxed(2.0, 4.0, 22.0, 20.0, PAPER, INK);
            p.fill(2.0, 4.0, 22.0, 8.0, RED);
            p.label("OLE", 2.0, 8.0, 22.0, 20.0, RED, Font::Ruler);
        }
        FormObject => {
            p.boxed(3.0, 3.0, 19.0, 19.0, PAPER, INK);
            p.lines(6.0, 8.0, 15.0, 2, 4.0, INK);
            p.open(&[(11.0, 18.0), (14.0, 21.0), (22.0, 12.0)], RED);
        }
        Field => {
            p.open(&[(4.0, 6.0), (2.0, 6.0), (2.0, 18.0), (4.0, 18.0)], RED);
            p.open(&[(20.0, 6.0), (22.0, 6.0), (22.0, 18.0), (20.0, 18.0)], RED);
            p.line(6.0, 14.0, 18.0, 14.0, INK);
        }
        Footnote => {
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, INK);
            p.fill(5.0, 15.0, 19.0, 21.0, GREEN);
            p.lines(7.0, 6.0, 17.0, 2, 3.0, INK);
        }
        Endnote => {
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, INK);
            p.label("[1]", 4.0, 4.0, 20.0, 12.0, INK, Font::Ruler);
            p.lines(7.0, 15.0, 17.0, 2, 3.0, INK);
        }
        Memo | NewMemo => {
            p.poly(&[(3.0, 3.0), (21.0, 3.0), (21.0, 15.0), (15.0, 21.0), (3.0, 21.0)], YELLOW, true);
            p.poly(&[(3.0, 3.0), (21.0, 3.0), (21.0, 15.0), (15.0, 21.0), (3.0, 21.0)], ORANGE, false);
            p.poly(&[(15.0, 21.0), (15.0, 15.0), (21.0, 15.0)], ORANGE, true);
        }
        MemoMenu => {
            p.poly(&[(3.0, 3.0), (17.0, 3.0), (17.0, 13.0), (12.0, 18.0), (3.0, 18.0)], YELLOW, true);
            p.poly(&[(3.0, 3.0), (17.0, 3.0), (17.0, 13.0), (12.0, 18.0), (3.0, 18.0)], ORANGE, false);
            p.open(&[(15.0, 17.0), (18.0, 20.0), (21.0, 17.0)], INK);
        }
        ProofMark => {
            p.line(2.0, 6.0, 22.0, 6.0, INK);
            p.open(&[(6.0, 6.0), (6.0, 2.0), (12.0, 2.0), (12.0, 6.0)], RED);
            p.lines(2.0, 12.0, 22.0, 3, 4.0, INK);
        }
        Bookmark => {
            p.boxed(4.0, 2.0, 18.0, 22.0, PAPER, INK);
            p.lines(7.0, 6.0, 15.0, 4, 3.0, INK);
            p.poly(&[(15.0, 2.0), (21.0, 2.0), (21.0, 12.0), (18.0, 9.5), (15.0, 12.0)], BLUE, true);
        }
        CrossRef => {
            p.boxed(2.0, 2.0, 14.0, 16.0, PAPER, INK);
            p.boxed(10.0, 8.0, 22.0, 22.0, PAPER, INK);
            p.open(&[(5.0, 13.0), (8.0, 10.0), (11.0, 13.0)], BLUE);
            p.open(&[(13.0, 14.0), (16.0, 17.0), (19.0, 14.0)], BLUE);
        }
        Hyperlink => {
            p.circle(12.0, 12.0, 9.0, INK, false);
            p.line(3.0, 12.0, 21.0, 12.0, INK);
            p.open(&[(12.0, 3.0), (8.0, 8.0), (8.0, 16.0), (12.0, 21.0)], INK);
            p.open(&[(12.0, 3.0), (16.0, 8.0), (16.0, 16.0), (12.0, 21.0)], INK);
        }
        Symbol => {
            p.label("※", 1.0, 1.0, 23.0, 23.0, INK, Font::Glyph);
        }
        InputHelper => {
            p.boxed(2.0, 6.0, 22.0, 18.0, PAPER, INK);
            p.fill(4.0, 8.0, 10.0, 16.0, BLUE);
            p.label("A", 11.0, 6.0, 22.0, 18.0, INK, Font::Ruler);
        }
        Hanja => {
            p.label("가", 1.0, 9.0, 13.0, 22.0, INK, Font::Label);
            p.label("水", 10.0, 1.0, 23.0, 14.0, RED, Font::Label);
        }
        PageOutline => {
            p.boxed(3.0, 2.0, 21.0, 22.0, PAPER, INK);
            p.frame(6.0, 5.0, 18.0, 19.0, INK);
        }
        DocumentColor => {
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, INK);
            p.fill(5.0, 3.0, 19.0, 8.0, INK);
            p.lines(7.0, 12.0, 17.0, 3, 3.0, INK);
        }
        Grid => {
            for v in [6.0, 12.0, 18.0] {
                p.line(v, 3.0, v, 21.0, INK);
                p.line(3.0, v, 21.0, v, INK);
            }
        }
        Guides => {
            p.frame(3.0, 3.0, 21.0, 21.0, BLUE);
            for v in [7.5, 16.5] {
                p.line(v, 2.0, v, 22.0, BLUE);
                p.line(2.0, v, 22.0, v, BLUE);
            }
        }
        HanjaShow => {
            p.label("木", 4.0, 1.0, 20.0, 12.0, RED, Font::Label);
            p.label("수", 4.0, 11.0, 20.0, 22.0, INK, Font::Label);
        }
        TaskPane => {
            p.boxed(2.0, 3.0, 22.0, 21.0, PAPER, INK);
            p.fill(15.0, 4.0, 21.0, 20.0, BLUE);
            p.open(&[(18.0, 9.0), (20.0, 12.0), (18.0, 15.0)], PAPER);
        }
        SplitView => {
            p.boxed(2.0, 3.0, 22.0, 21.0, PAPER, INK);
            p.line(2.0, 12.0, 22.0, 12.0, BLUE);
            p.fill(10.0, 3.0, 14.0, 7.0, BLUE);
        }
        Arrange => {
            p.boxed(2.0, 2.0, 16.0, 14.0, PAPER, INK);
            p.boxed(5.0, 5.0, 19.0, 17.0, PAPER, INK);
            p.boxed(8.0, 8.0, 22.0, 20.0, PAPER, INK);
            p.fill(8.0, 8.0, 22.0, 11.0, INK);
        }
        SwitchWindow => {
            p.boxed(2.0, 6.0, 16.0, 20.0, PAPER, INK);
            p.fill(2.0, 6.0, 16.0, 9.0, INK);
            p.open(&[(14.0, 3.0), (20.0, 3.0), (20.0, 9.0)], BLUE);
            p.circle(19.0, 14.0, 3.0, BLUE, false);
        }
        ZoomOut => {
            p.magnifier(10.0, 10.0, 6.5);
            p.line(7.0, 10.0, 13.0, 10.0, INK);
        }
        ZoomIn => {
            p.magnifier(10.0, 10.0, 6.5);
            p.line(7.0, 10.0, 13.0, 10.0, INK);
            p.line(10.0, 7.0, 10.0, 13.0, INK);
        }
        Zoom100 => {
            p.magnifier(10.0, 10.0, 6.5);
            p.label("100", 3.5, 6.0, 16.5, 14.0, BLUE, Font::Ruler);
        }
        FitPage => {
            p.frame(3.0, 3.0, 21.0, 21.0, BLUE);
            p.fill(7.0, 7.0, 17.0, 17.0, SKY);
        }
        FitWidth => {
            p.frame(3.0, 5.0, 21.0, 19.0, BLUE);
            p.line(5.0, 12.0, 19.0, 12.0, BLUE);
            p.open(&[(8.0, 9.0), (5.0, 12.0), (8.0, 15.0)], BLUE);
            p.open(&[(16.0, 9.0), (19.0, 12.0), (16.0, 15.0)], BLUE);
        }
        Password => {
            p.boxed(4.0, 2.0, 20.0, 18.0, PAPER, INK);
            p.label("**", 4.0, 3.0, 20.0, 11.0, RED, Font::Ruler);
            p.lock(12.0, 17.0, RED);
        }
        PasswordChange => {
            p.boxed(4.0, 2.0, 20.0, 18.0, PAPER, INK);
            p.label("**", 4.0, 3.0, 20.0, 11.0, RED, Font::Ruler);
            p.lock(12.0, 17.0, RED);
            p.badge_x(19.0, 19.0);
        }
        Distribute => {
            p.boxed(3.0, 3.0, 21.0, 21.0, PAPER, INK);
            p.fill(6.0, 6.0, 18.0, 11.0, INK);
            p.fill(9.0, 14.0, 15.0, 21.0, INK);
        }
        DistributeEdit => {
            p.page(4.0, 2.0, 18.0, 22.0, 3);
            p.thick(12.0, 19.0, 21.0, 10.0, INK, 2.0);
        }
        DistributePassword | PrivacyPassword => {
            p.page(4.0, 2.0, 18.0, 22.0, 3);
            p.lock(18.0, 17.0, RED);
        }
        ProtectText => {
            p.label("가", 2.0, 2.0, 16.0, 16.0, INK, Font::Glyph);
            p.lock(17.0, 17.0, RED);
        }
        PrivacyFind => {
            p.boxed(2.0, 4.0, 22.0, 20.0, PAPER, INK);
            p.label("**", 2.0, 4.0, 14.0, 12.0, RED, Font::Ruler);
            p.find_glass();
        }
        PrivacyRelease => {
            p.page(4.0, 2.0, 18.0, 22.0, 3);
            p.open(&[(15.0, 15.0), (18.0, 12.0), (21.0, 15.0)], INK);
        }
        DocumentSecurity => {
            p.boxed(4.0, 2.0, 20.0, 18.0, PAPER, INK);
            p.label("**", 4.0, 3.0, 20.0, 11.0, RED, Font::Ruler);
            p.open(&[(9.0, 18.0), (12.0, 21.0), (20.0, 13.0)], BLUE);
        }
        History => {
            p.boxed(3.0, 2.0, 21.0, 22.0, PAPER, INK);
            p.label("Ver.", 3.0, 4.0, 21.0, 14.0, BLUE, Font::Ruler);
            p.lines(6.0, 16.0, 18.0, 2, 3.0, INK);
        }
        Compare => {
            p.boxed(2.0, 2.0, 13.0, 18.0, PAPER, INK);
            p.boxed(11.0, 6.0, 22.0, 22.0, PAPER, BLUE);
            p.arrow_right(4.0, 10.0, 18.0, BLUE);
        }
        TrackChanges => {
            p.page(3.0, 2.0, 17.0, 22.0, 4);
            p.thick(12.0, 19.0, 21.0, 8.0, INK, 2.0);
        }
        ShowChanges => {
            p.boxed(3.0, 2.0, 21.0, 22.0, PAPER, INK);
            p.fill(10.0, 9.0, 20.0, 19.0, RED);
            p.lines(5.0, 6.0, 9.0, 4, 3.0, INK);
        }
        ViewChanges | Original | OriginalChanges | FinalChanges | Final => {
            let accent = if matches!(icon, Original) { INK } else { RED };
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, accent);
            p.lines(7.0, 6.0, 17.0, 5, 3.0, if matches!(icon, Final | FinalChanges) { RED } else { INK });
        }
        Apply => {
            p.lines(3.0, 6.0, 13.0, 3, 4.0, INK);
            p.open(&[(9.0, 15.0), (13.0, 19.0), (21.0, 9.0)], BLUE);
        }
        Reject => {
            p.page(3.0, 2.0, 16.0, 20.0, 3);
            p.badge_x(18.0, 17.0);
        }
        PreviousChange => {
            p.fill(4.0, 4.0, 14.0, 14.0, PAPER);
            p.frame(4.0, 4.0, 14.0, 14.0, INK);
            p.open(&[(17.0, 12.0), (20.0, 9.0), (23.0, 12.0)], RED);
        }
        NextChange => {
            p.fill(4.0, 4.0, 14.0, 14.0, PAPER);
            p.frame(4.0, 4.0, 14.0, 14.0, INK);
            p.open(&[(17.0, 9.0), (20.0, 12.0), (23.0, 9.0)], RED);
        }
        Index => {
            p.page(3.0, 2.0, 15.0, 18.0, 3);
            p.boxed(12.0, 12.0, 21.0, 21.0, PAPER, GREEN);
            p.label("가", 12.0, 12.0, 21.0, 21.0, GREEN, Font::Ruler);
        }
        Contents => {
            p.page(4.0, 2.0, 20.0, 22.0, 0);
            p.lines(7.0, 7.0, 17.0, 4, 3.5, INK);
            p.fill(7.0, 6.0, 9.0, 8.0, BLUE);
        }
        Citation => {
            p.page(3.0, 4.0, 15.0, 22.0, 3);
            p.boxed(13.0, 2.0, 21.0, 10.0, PAPER, RED);
            p.line(17.0, 3.0, 17.0, 9.0, RED);
            p.line(14.0, 6.0, 20.0, 6.0, RED);
        }
        BlockCalc => {
            p.boxed(4.0, 2.0, 20.0, 22.0, PAPER, INK);
            p.fill(6.0, 4.0, 18.0, 8.0, INK);
            for row in 0..3 {
                for col in 0..3 {
                    let l = 6.0 + col as f32 * 4.3;
                    let t = 10.0 + row as f32 * 3.8;
                    p.fill(l, t, l + 3.0, t + 2.6, INK);
                }
            }
        }
        Macro => {
            p.boxed(2.0, 4.0, 22.0, 20.0, INK, INK);
            p.circle(8.0, 12.0, 3.0, PAPER, false);
            p.circle(16.0, 12.0, 3.0, PAPER, false);
            p.line(8.0, 15.0, 16.0, 15.0, PAPER);
        }
        Spelling => {
            p.open(&[(3.0, 8.0), (7.0, 12.0), (14.0, 3.0)], RED);
            p.label("가나다", 0.0, 12.0, 24.0, 22.0, INK, Font::Ruler);
        }
        QuickCorrect => {
            p.poly(&[(13.0, 1.0), (8.0, 10.0), (12.0, 10.0), (9.0, 17.0), (17.0, 7.0), (13.0, 7.0), (16.0, 1.0)], ORANGE, true);
            p.label("ABC", 0.0, 15.0, 24.0, 23.0, BLUE, Font::Ruler);
        }
        Dictionary => {
            p.boxed(3.0, 2.0, 21.0, 22.0, INK, INK);
            p.boxed(6.0, 5.0, 18.0, 19.0, PAPER, PAPER);
            p.fill(11.0, 7.0, 13.0, 17.0, INK);
        }
        Translate => {
            p.boxed(2.0, 2.0, 22.0, 22.0, PAPER, INK);
            p.label("a", 2.0, 2.0, 12.0, 12.0, INK, Font::Label);
            p.label("가", 11.0, 11.0, 22.0, 22.0, BLUE, Font::Ruler);
            p.arrow_right(5.0, 16.0, 11.0, INK);
        }
        Presentation => {
            p.boxed(2.0, 3.0, 22.0, 17.0, PAPER, INK);
            p.poly(&[(10.0, 6.5), (16.0, 10.0), (10.0, 13.5)], INK, true);
            p.line(12.0, 17.0, 12.0, 21.0, INK);
            p.line(7.0, 21.0, 17.0, 21.0, INK);
        }
        Keyboard => {
            p.boxed(1.0, 6.0, 23.0, 18.0, PAPER, INK);
            for col in 0..5 {
                let l = 3.0 + col as f32 * 4.0;
                p.fill(l, 8.5, l + 2.0, 10.5, INK);
                p.fill(l, 11.5, l + 2.0, 13.5, INK);
            }
            p.fill(6.0, 14.5, 18.0, 16.0, INK);
        }
        UserSettings => {
            p.circle(10.0, 7.0, 4.0, INK, false);
            p.open(&[(2.0, 21.0), (3.0, 15.0), (10.0, 12.0), (17.0, 15.0)], INK);
            p.open(&[(13.0, 18.0), (16.0, 21.0), (22.0, 14.0)], GREEN);
        }
        Preferences | Gear => {
            p.circle(12.0, 12.0, 7.0, INK, false);
            p.circle(12.0, 12.0, 3.0, INK, false);
            for index in 0..8 {
                let angle = index as f32 * std::f32::consts::FRAC_PI_4;
                let (s, c) = angle.sin_cos();
                p.thick(12.0 + c * 7.0, 12.0 + s * 7.0, 12.0 + c * 10.0, 12.0 + s * 10.0, INK, 2.4);
            }
        }
        PrivacyChange => {
            p.page(3.0, 2.0, 17.0, 20.0, 3);
            p.open(&[(15.0, 16.0), (21.0, 16.0)], INK);
            p.open(&[(18.0, 13.0), (21.0, 16.0), (18.0, 19.0)], INK);
        }
        Asset => {
            p.poly(&[(12.0, 2.0), (21.0, 7.0), (21.0, 17.0), (12.0, 22.0), (3.0, 17.0), (3.0, 7.0)], INK, true);
            p.poly(&[(12.0, 6.0), (17.0, 9.0), (12.0, 12.0), (7.0, 9.0)], PAPER, true);
        }
        Assistant => {
            p.boxed(4.0, 7.0, 20.0, 20.0, PAPER, INK);
            p.circle(9.0, 13.0, 1.5, INK, true);
            p.circle(15.0, 13.0, 1.5, INK, true);
            p.line(12.0, 3.0, 12.0, 7.0, INK);
            p.circle(12.0, 3.0, 1.5, GREEN, true);
            p.line(9.0, 17.0, 15.0, 17.0, INK);
        }
        StyleAdd => {
            p.label("A", 2.0, 2.0, 14.0, 14.0, BLUE, Font::Glyph);
            p.lines(3.0, 17.0, 13.0, 2, 3.0, INK);
            p.line(18.0, 3.0, 18.0, 11.0, GREEN);
            p.line(14.0, 7.0, 22.0, 7.0, GREEN);
        }
        ParaAlign => {
            p.lines(3.0, 4.0, 21.0, 5, 4.0, INK);
            p.fill(3.0, 20.0, 21.0, 21.0, INK);
        }
        Outline => {
            p.label("1.", 1.0, 1.0, 8.0, 9.0, INK, Font::Ruler);
            p.line(9.0, 5.0, 22.0, 5.0, INK);
            p.label("가.", 4.0, 9.0, 12.0, 17.0, INK, Font::Ruler);
            p.line(13.0, 13.0, 22.0, 13.0, INK);
            p.line(13.0, 20.0, 22.0, 20.0, INK);
        }
        Numbering => {
            p.label("1", 1.0, 1.0, 7.0, 8.0, INK, Font::Ruler);
            p.label("2", 1.0, 8.5, 7.0, 15.5, INK, Font::Ruler);
            p.label("3", 1.0, 16.0, 7.0, 23.0, INK, Font::Ruler);
            p.lines(9.0, 4.5, 22.0, 3, 7.5, INK);
        }
        Bullets => {
            for row in 0..3 {
                let y = 4.5 + row as f32 * 7.5;
                p.circle(4.0, y, 1.8, INK, true);
                p.line(9.0, y, 22.0, y, INK);
            }
        }
        New => p.page(5.0, 2.0, 19.0, 22.0, 0),
        Open => {
            p.poly(&[(2.0, 5.0), (9.0, 5.0), (11.0, 7.0), (19.0, 7.0), (19.0, 19.0), (2.0, 19.0)], ORANGE, true);
            p.poly(&[(5.0, 11.0), (22.0, 11.0), (19.0, 19.0), (2.0, 19.0)], YELLOW, true);
        }
        Save => {
            p.boxed(3.0, 3.0, 21.0, 21.0, INK, INK);
            p.fill(7.0, 4.0, 17.0, 10.0, PAPER);
            p.fill(7.0, 14.0, 17.0, 20.0, PAPER);
        }
        Print => {
            p.boxed(6.0, 2.0, 18.0, 8.0, PAPER, INK);
            p.boxed(2.0, 8.0, 22.0, 17.0, INK, INK);
            p.boxed(6.0, 14.0, 18.0, 22.0, PAPER, INK);
        }
        Preview => {
            p.page(3.0, 2.0, 17.0, 20.0, 3);
            p.magnifier(15.0, 15.0, 4.0);
        }
        Undo => {
            p.open(&[(7.0, 5.0), (3.0, 9.0), (7.0, 13.0)], INK);
            p.open(&[(3.0, 9.0), (15.0, 9.0), (20.0, 13.0), (20.0, 16.0), (15.0, 20.0), (8.0, 20.0)], INK);
        }
        Redo => {
            p.open(&[(17.0, 5.0), (21.0, 9.0), (17.0, 13.0)], INK);
            p.open(&[(21.0, 9.0), (9.0, 9.0), (4.0, 13.0), (4.0, 16.0), (9.0, 20.0), (16.0, 20.0)], INK);
        }
        StyleMark => {
            p.lines(4.0, 6.0, 20.0, 4, 4.0, INK);
        }
        FontMark => {
            p.label("T", 2.0, 2.0, 14.0, 16.0, GREEN, Font::Glyph);
            p.label("T", 10.0, 8.0, 22.0, 22.0, INK, Font::Label);
        }
        Bold => p.label("가", 0.0, 0.0, 24.0, 24.0, INK, Font::Glyph),
        Italic => p.label("가", 0.0, 0.0, 24.0, 24.0, INK, Font::GlyphItalic),
        Underline => {
            p.label("가", 0.0, -1.0, 24.0, 21.0, INK, Font::Menu);
            p.line(6.0, 20.0, 18.0, 20.0, INK);
        }
        Strike => {
            p.label("가", 0.0, 0.0, 24.0, 24.0, INK, Font::Menu);
            p.line(5.0, 12.5, 19.0, 12.5, INK);
        }
        FontColor => {
            p.label("가", 0.0, -2.0, 24.0, 20.0, INK, Font::Menu);
            p.fill(5.0, 19.0, 19.0, 22.0, RED);
        }
        Highlight => {
            p.thick(8.0, 17.0, 17.0, 5.0, INK, 3.0);
            p.fill(4.0, 19.0, 20.0, 22.0, YELLOW);
        }
        Superscript => {
            p.label("가", 0.0, 4.0, 15.0, 22.0, INK, Font::Label);
            p.label("2", 13.0, 1.0, 22.0, 10.0, BLUE, Font::Ruler);
        }
        Subscript => {
            p.label("가", 0.0, 2.0, 15.0, 20.0, INK, Font::Label);
            p.label("2", 13.0, 13.0, 22.0, 22.0, BLUE, Font::Ruler);
        }
        AlignJustify => p.align_lines(&[(3.0, 21.0); 5]),
        AlignLeft => p.align_lines(&[(3.0, 21.0), (3.0, 15.0), (3.0, 21.0), (3.0, 15.0), (3.0, 21.0)]),
        AlignCenter => p.align_lines(&[(3.0, 21.0), (6.0, 18.0), (3.0, 21.0), (6.0, 18.0), (3.0, 21.0)]),
        AlignRight => p.align_lines(&[(3.0, 21.0), (9.0, 21.0), (3.0, 21.0), (9.0, 21.0), (3.0, 21.0)]),
        AlignDistribute => {
            p.align_lines(&[(3.0, 21.0); 4]);
            p.fill(3.0, 19.0, 21.0, 21.0, INK);
        }
        AlignSplit => {
            p.align_lines(&[(3.0, 21.0); 4]);
            for x in [3.0, 8.0, 13.0, 18.0] {
                p.fill(x, 19.0, x + 3.0, 21.0, INK);
            }
        }
        LineSpacing => {
            p.lines(10.0, 6.0, 21.0, 4, 4.0, INK);
            p.line(5.0, 3.0, 5.0, 21.0, BLUE);
            p.open(&[(2.0, 6.0), (5.0, 3.0), (8.0, 6.0)], BLUE);
            p.open(&[(2.0, 18.0), (5.0, 21.0), (8.0, 18.0)], BLUE);
        }
        IndentMore => {
            p.lines(10.0, 5.0, 21.0, 4, 4.5, INK);
            p.arrow_right(2.0, 12.0, 8.0, BLUE);
        }
        IndentLess => {
            p.lines(10.0, 5.0, 21.0, 4, 4.5, INK);
            p.line(2.0, 12.0, 8.0, 12.0, BLUE);
            p.open(&[(5.0, 9.0), (2.0, 12.0), (5.0, 15.0)], BLUE);
        }
        DocumentList => {
            p.boxed(4.0, 3.0, 20.0, 21.0, PAPER, INK);
            p.poly(&[(9.0, 3.0), (15.0, 3.0), (15.0, 13.0), (12.0, 10.5), (9.0, 13.0)], INK, false);
        }
        ViewNormal => {
            p.frame(3.0, 2.0, 21.0, 22.0, INK);
            p.frame(6.0, 5.0, 18.0, 19.0, BLUE);
        }
        ViewWidth => {
            p.frame(2.0, 4.0, 22.0, 20.0, INK);
            p.line(5.0, 12.0, 19.0, 12.0, BLUE);
            p.open(&[(8.0, 9.0), (5.0, 12.0), (8.0, 15.0)], BLUE);
            p.open(&[(16.0, 9.0), (19.0, 12.0), (16.0, 15.0)], BLUE);
        }
        ViewPage => {
            p.frame(3.0, 3.0, 21.0, 21.0, INK);
            p.frame(6.0, 6.0, 18.0, 18.0, BLUE);
        }
        BindOne => {
            p.boxed(5.0, 2.0, 19.0, 22.0, PAPER, INK);
            p.fill(8.0, 7.0, 17.0, 17.0, SKY);
            p.label("가", 6.0, 5.0, 18.0, 19.0, BLUE, Font::Label);
            for y in [4.0, 8.0, 12.0, 16.0, 20.0] { p.line(5.0, y, 7.0, y, INK); }
        }
        BindTwo => {
            p.boxed(2.0, 4.0, 12.0, 20.0, PAPER, INK);
            p.boxed(12.0, 4.0, 22.0, 20.0, PAPER, INK);
            p.label("가", 2.0, 6.0, 12.0, 18.0, BLUE, Font::Ruler);
            p.label("나", 12.0, 6.0, 22.0, 18.0, BLUE, Font::Ruler);
        }
        BindTop => {
            p.boxed(5.0, 2.0, 19.0, 22.0, PAPER, INK);
            p.label("가", 6.0, 6.0, 18.0, 20.0, BLUE, Font::Label);
            for x in [8.0, 12.0, 16.0] { p.line(x, 2.0, x, 4.0, INK); }
        }
        OutlineGlyph => {
            p.label("가", 0.5, 0.5, 24.5, 24.5, INK, Font::Glyph);
            p.label("가", 0.0, 0.0, 24.0, 24.0, PAPER, Font::Menu);
        }
        ShadowGlyph => {
            p.label("가", 1.5, 1.5, 25.5, 25.5, rgb(170, 170, 170), Font::Menu);
            p.label("가", 0.0, 0.0, 24.0, 24.0, INK, Font::Menu);
        }
        EmbossGlyph => {
            p.label("가", 0.0, 0.0, 24.0, 24.0, rgb(150, 150, 150), Font::Menu);
            p.label("가", -0.8, -0.8, 23.2, 23.2, INK, Font::Menu);
        }
        EngraveGlyph => {
            p.label("가", 0.8, 0.8, 24.8, 24.8, INK, Font::Menu);
            p.label("가", 0.0, 0.0, 24.0, 24.0, rgb(200, 200, 200), Font::Menu);
        }
        PlainGlyph => p.label("가", 0.0, 0.0, 24.0, 24.0, INK, Font::Menu),
        SuperBox => {
            p.frame(3.0, 7.0, 15.0, 19.0, INK);
            p.label("가", 11.0, 1.0, 23.0, 12.0, INK, Font::Ruler);
        }
        SubBox => {
            p.frame(3.0, 4.0, 15.0, 16.0, INK);
            p.label("가", 11.0, 12.0, 23.0, 23.0, INK, Font::Ruler);
        }
        // 덧말 위치: a 본말 box with the small 덧말 strokes over or under it.
        RubyAbove => {
            p.line(7.0, 4.0, 17.0, 4.0, BLUE);
            p.line(7.0, 6.0, 17.0, 6.0, BLUE);
            p.frame(4.0, 9.0, 20.0, 21.0, INK);
            p.label("가", 4.0, 9.0, 20.0, 21.0, INK, Font::Ruler);
        }
        RubyBelow => {
            p.frame(4.0, 3.0, 20.0, 15.0, INK);
            p.label("가", 4.0, 3.0, 20.0, 15.0, INK, Font::Ruler);
            p.line(7.0, 18.0, 17.0, 18.0, BLUE);
            p.line(7.0, 20.0, 17.0, 20.0, BLUE);
        }
        StatusFit => {
            p.boxed(3.0, 3.0, 21.0, 21.0, rgb(190, 190, 190), INK);
        }
        ViewFit => {
            p.frame(4.0, 4.0, 20.0, 20.0, INK);
            p.frame(9.0, 9.0, 15.0, 15.0, INK);
        }
        Magnifier => p.magnifier(10.0, 10.0, 6.5),
        Login => p.label("로그인", 0.0, 0.0, 24.0, 24.0, PAPER, Font::Ruler),
        Expand => {
            p.line(5.0, 19.0, 19.0, 5.0, INK);
            p.open(&[(12.0, 5.0), (19.0, 5.0), (19.0, 12.0)], INK);
            p.open(&[(5.0, 12.0), (5.0, 19.0), (12.0, 19.0)], INK);
        }
        Hand => {
            p.poly(&[(8.0, 21.0), (5.0, 13.0), (7.0, 12.0), (9.0, 15.0), (9.0, 5.0), (11.0, 4.0), (12.0, 5.0),
                (12.0, 11.0), (12.0, 4.0), (14.0, 3.0), (15.0, 4.0), (15.0, 11.0), (15.0, 5.0), (17.0, 5.0),
                (18.0, 6.0), (18.0, 12.0), (18.0, 8.0), (20.0, 8.0), (20.0, 16.0), (17.0, 21.0)], INK, false);
        }
        Help => p.label("?", 0.0, 0.0, 24.0, 24.0, INK, Font::Title),
        PdfDocument => {
            p.page(4.0, 2.0, 20.0, 22.0, 0);
            p.fill(2.0, 11.0, 17.0, 19.0, RED);
            p.label("PDF", 2.0, 11.0, 17.0, 19.0, PAPER, Font::Ruler);
        }
        PictureDocument => {
            p.page(4.0, 2.0, 18.0, 18.0, 0);
            p.boxed(10.0, 10.0, 22.0, 22.0, SKY, BLUE);
            p.poly(&[(10.0, 22.0), (14.0, 16.0), (18.0, 19.0), (22.0, 15.0), (22.0, 22.0)], GREEN, true);
        }
        SaveAs => {
            p.boxed(2.0, 4.0, 17.0, 19.0, INK, INK);
            p.fill(5.0, 5.0, 14.0, 9.0, PAPER);
            p.page(11.0, 9.0, 22.0, 22.0, 2);
        }
        Info => {
            p.circle(12.0, 12.0, 9.5, BLUE, true);
            p.fill(11.0, 10.0, 13.0, 17.5, PAPER);
            p.fill(11.0, 6.0, 13.0, 8.0, PAPER);
        }
        Braille => {
            for (x, y) in [(7.0, 5.0), (7.0, 12.0), (7.0, 19.0), (15.0, 5.0), (15.0, 12.0)] {
                p.circle(x, y, 2.3, INK, true);
            }
        }
        LineColour => {
            p.thick(4.0, 17.0, 15.0, 4.0, INK, 2.0);
            p.fill(3.0, 19.0, 21.0, 22.0, BLUE);
        }
        LineWidth => {
            p.thick(3.0, 5.0, 21.0, 5.0, INK, 1.0);
            p.thick(3.0, 11.0, 21.0, 11.0, INK, 2.5);
            p.thick(3.0, 18.5, 21.0, 18.5, INK, 4.5);
        }
        LineKind => {
            p.line(3.0, 5.0, 21.0, 5.0, INK);
            for start in [3.0, 10.0, 17.0] {
                p.thick(start, 12.0, start + 4.0, 12.0, INK, 1.6);
            }
            for dot in [4.0, 8.0, 12.0, 16.0, 20.0] {
                p.circle(dot, 19.0, 1.1, INK, true);
            }
        }
        Arrowhead => {
            p.line(3.0, 19.0, 16.0, 8.0, INK);
            p.poly(&[(21.0, 4.0), (12.5, 7.0), (17.5, 13.0)], BLUE, true);
        }
        FillColour | CellFill => {
            if icon == CellFill {
                p.boxed(3.0, 3.0, 21.0, 16.0, YELLOW, INK);
                p.line(12.0, 3.0, 12.0, 16.0, INK);
            } else {
                p.poly(&[(10.0, 3.0), (19.0, 11.0), (11.0, 17.0), (4.0, 10.0)], SKY, true);
                p.poly(&[(10.0, 3.0), (19.0, 11.0), (11.0, 17.0), (4.0, 10.0)], INK, false);
            }
            p.fill(3.0, 19.0, 21.0, 22.0, ORANGE);
        }
        ShadeUp | ShadeDown => {
            p.boxed(3.0, 5.0, 13.0, 19.0, if icon == ShadeUp { INK } else { PAPER }, INK);
            p.line(18.0, 7.0, 18.0, 17.0, BLUE);
            let (tip, wing) = if icon == ShadeUp { (7.0, 10.0) } else { (17.0, 14.0) };
            p.open(&[(15.0, wing), (18.0, tip), (21.0, wing)], BLUE);
        }
        ObjectShadow => {
            p.fill(7.0, 8.0, 21.0, 21.0, INK);
            p.boxed(3.0, 4.0, 17.0, 17.0, PAPER, INK);
        }
        TurnObject => {
            p.frame(3.0, 9.0, 14.0, 21.0, INK);
            p.open(&[(8.0, 5.0), (14.0, 3.0), (19.0, 7.0), (20.0, 14.0)], BLUE);
            p.open(&[(17.0, 11.0), (20.0, 14.0), (22.5, 10.5)], BLUE);
        }
        AlignObjects => {
            p.line(3.0, 2.0, 3.0, 22.0, BLUE);
            p.boxed(5.0, 4.0, 19.0, 10.0, SKY, BLUE);
            p.boxed(5.0, 14.0, 13.0, 20.0, ORANGE, INK);
        }
        AsCharacter => {
            p.label("가", 0.0, 6.0, 10.0, 20.0, INK, Font::Label);
            p.boxed(10.0, 8.0, 21.0, 18.0, SKY, BLUE);
            p.line(2.0, 20.5, 22.0, 20.5, INK);
        }
        WrapSquare => {
            p.lines(2.0, 4.0, 22.0, 6, 3.2, INK);
            p.boxed(7.0, 7.0, 17.0, 17.0, SKY, BLUE);
        }
        WrapTopBottom => {
            p.lines(2.0, 3.0, 22.0, 2, 3.0, INK);
            p.boxed(7.0, 8.5, 17.0, 15.5, SKY, BLUE);
            p.lines(2.0, 18.0, 22.0, 2, 3.0, INK);
        }
        InFront | BehindText => {
            if icon == BehindText {
                p.boxed(6.0, 6.0, 18.0, 18.0, SKY, BLUE);
            }
            p.lines(2.0, 4.0, 22.0, 6, 3.2, INK);
            if icon == InFront {
                p.boxed(6.0, 6.0, 18.0, 18.0, SKY, BLUE);
            }
        }
        Forward => {
            p.boxed(3.0, 3.0, 14.0, 14.0, PAPER, INK);
            p.boxed(9.0, 9.0, 21.0, 21.0, SKY, BLUE);
        }
        Backward => {
            p.boxed(9.0, 9.0, 21.0, 21.0, SKY, BLUE);
            p.boxed(3.0, 3.0, 14.0, 14.0, PAPER, INK);
        }
        GroupObjects => {
            p.boxed(5.0, 5.0, 13.0, 12.0, SKY, BLUE);
            p.boxed(11.0, 11.0, 19.0, 19.0, ORANGE, INK);
            p.frame(2.0, 2.0, 22.0, 22.0, INK);
        }
        Caption => {
            p.boxed(4.0, 3.0, 20.0, 14.0, SKY, BLUE);
            p.label("그림 1", 1.0, 14.0, 23.0, 23.0, INK, Font::Ruler);
        }
        TextBox => {
            p.boxed(3.0, 4.0, 21.0, 20.0, PAPER, INK);
            p.label("가", 3.0, 4.0, 21.0, 20.0, BLUE, Font::Label);
        }
        PolygonEdit => {
            let points = [(4.0, 18.0), (8.0, 5.0), (20.0, 8.0), (17.0, 20.0)];
            p.poly(&points, INK, false);
            for (x, y) in points {
                p.boxed(x - 2.0, y - 2.0, x + 2.0, y + 2.0, PAPER, BLUE);
            }
        }
        Connector => {
            p.boxed(2.0, 2.0, 9.0, 9.0, PAPER, INK);
            p.boxed(15.0, 15.0, 22.0, 22.0, PAPER, INK);
            p.open(&[(9.0, 5.5), (18.5, 5.5), (18.5, 15.0)], BLUE);
        }
        ObjectLook => {
            p.boxed(3.0, 3.0, 13.0, 13.0, SKY, BLUE);
            p.boxed(10.0, 12.0, 21.0, 16.0, ORANGE, INK);
            p.thick(15.5, 16.0, 15.5, 22.0, INK, 2.0);
        }
        ObjectProperties => {
            p.boxed(3.0, 3.0, 15.0, 15.0, SKY, BLUE);
            p.boxed(9.0, 9.0, 22.0, 22.0, PAPER, INK);
            p.lines(12.0, 13.0, 19.0, 3, 3.0, INK);
        }
        ObjectNote => {
            p.boxed(2.0, 3.0, 13.0, 14.0, SKY, BLUE);
            p.lines(6.0, 17.0, 22.0, 2, 3.5, INK);
            p.lines(16.0, 6.0, 22.0, 3, 3.5, INK);
        }
        Crop => {
            p.open(&[(6.0, 2.0), (6.0, 18.0), (22.0, 18.0)], INK);
            p.open(&[(2.0, 6.0), (18.0, 6.0), (18.0, 22.0)], BLUE);
        }
        PictureReset => {
            p.boxed(2.0, 8.0, 17.0, 21.0, SKY, BLUE);
            p.open(&[(21.0, 13.0), (20.0, 5.0), (12.0, 4.0)], INK);
            p.open(&[(15.0, 1.5), (12.0, 4.0), (15.0, 7.0)], INK);
        }
        Brightness => {
            p.circle(12.0, 12.0, 4.5, YELLOW, true);
            p.circle(12.0, 12.0, 4.5, ORANGE, false);
            for (x1, y1, x2, y2) in [(12.0, 2.0, 12.0, 5.0), (12.0, 19.0, 12.0, 22.0), (2.0, 12.0, 5.0, 12.0), (19.0, 12.0, 22.0, 12.0),
                (5.0, 5.0, 7.0, 7.0), (17.0, 17.0, 19.0, 19.0), (5.0, 19.0, 7.0, 17.0), (17.0, 7.0, 19.0, 5.0)] {
                p.line(x1, y1, x2, y2, ORANGE);
            }
        }
        Contrast => {
            p.poly(&[(12.0, 3.0), (18.0, 5.5), (21.0, 12.0), (18.0, 18.5), (12.0, 21.0)], INK, true);
            p.circle(12.0, 12.0, 9.0, INK, false);
        }
        Tone => {
            p.boxed(2.0, 4.0, 12.0, 20.0, SKY, BLUE);
            p.boxed(12.0, 4.0, 22.0, 20.0, RULER_EDGE, INK);
            p.poly(&[(2.0, 20.0), (8.0, 11.0), (12.0, 16.0), (12.0, 20.0)], GREEN, true);
            p.poly(&[(12.0, 16.0), (16.0, 12.0), (22.0, 20.0), (12.0, 20.0)], INK, true);
        }
        Reflection => {
            p.boxed(4.0, 2.0, 20.0, 11.0, SKY, BLUE);
            p.line(2.0, 12.5, 22.0, 12.5, INK);
            p.frame(4.0, 14.0, 20.0, 22.0, SKY);
        }
        Glow => {
            p.frame(2.0, 2.0, 22.0, 22.0, YELLOW);
            p.frame(4.0, 4.0, 20.0, 20.0, ORANGE);
            p.boxed(7.0, 7.0, 17.0, 17.0, SKY, BLUE);
        }
        SoftEdge => {
            p.frame(3.0, 3.0, 21.0, 21.0, SEPARATOR);
            p.frame(5.0, 5.0, 19.0, 19.0, RULER_EDGE);
            p.fill(7.0, 7.0, 17.0, 17.0, SKY);
        }
        PictureMargin => {
            p.frame(2.0, 2.0, 22.0, 22.0, RED);
            p.boxed(6.0, 6.0, 18.0, 18.0, SKY, BLUE);
        }
        ReducePicture => {
            p.frame(2.0, 2.0, 22.0, 22.0, INK);
            p.boxed(3.0, 12.0, 12.0, 21.0, SKY, BLUE);
            p.line(20.0, 4.0, 14.0, 10.0, INK);
            p.open(&[(14.0, 6.0), (14.0, 10.0), (18.0, 10.0)], INK);
        }
        ReplacePicture => {
            p.boxed(2.0, 2.0, 14.0, 12.0, SKY, BLUE);
            p.boxed(10.0, 12.0, 22.0, 22.0, YELLOW, ORANGE);
            p.open(&[(17.0, 4.0), (20.0, 4.0), (20.0, 10.0)], INK);
            p.open(&[(4.0, 14.0), (4.0, 19.0), (8.0, 19.0)], INK);
        }
        Video => {
            p.boxed(2.0, 5.0, 22.0, 19.0, PAPER, INK);
            p.poly(&[(9.0, 8.0), (16.0, 12.0), (9.0, 16.0)], BLUE, true);
        }
        Sound => {
            p.poly(&[(3.0, 9.0), (7.0, 9.0), (12.0, 4.0), (12.0, 20.0), (7.0, 15.0), (3.0, 15.0)], INK, true);
            p.open(&[(15.0, 8.0), (17.0, 12.0), (15.0, 16.0)], BLUE);
            p.open(&[(18.0, 5.0), (21.0, 12.0), (18.0, 19.0)], BLUE);
        }
        RowAbove | RowBelow => {
            let (new, old) = if icon == RowAbove { (3.0, 12.0) } else { (14.0, 3.0) };
            p.boxed(3.0, old, 21.0, old + 9.0, PAPER, INK);
            p.line(12.0, old, 12.0, old + 9.0, INK);
            p.boxed(3.0, new, 21.0, new + 7.0, SKY, BLUE);
        }
        ColumnLeft | ColumnRight => {
            let (new, old) = if icon == ColumnLeft { (3.0, 12.0) } else { (14.0, 3.0) };
            p.boxed(old, 3.0, old + 9.0, 21.0, PAPER, INK);
            p.line(old, 12.0, old + 9.0, 12.0, INK);
            p.boxed(new, 3.0, new + 7.0, 21.0, SKY, BLUE);
        }
        DeleteStrip => {
            p.boxed(2.0, 3.0, 20.0, 17.0, PAPER, INK);
            p.line(2.0, 10.0, 20.0, 10.0, INK);
            p.line(11.0, 3.0, 11.0, 17.0, INK);
            p.badge_x(18.0, 18.0);
        }
        SplitCell => {
            p.boxed(2.0, 5.0, 22.0, 19.0, PAPER, INK);
            p.line(12.0, 5.0, 12.0, 19.0, BLUE);
            p.line(2.0, 12.0, 22.0, 12.0, BLUE);
        }
        MergeCell => {
            p.boxed(2.0, 5.0, 22.0, 19.0, PAPER, INK);
            p.arrow_right(4.0, 12.0, 10.0, BLUE);
            p.line(14.0, 12.0, 20.0, 12.0, BLUE);
            p.open(&[(17.0, 9.0), (14.0, 12.0), (17.0, 15.0)], BLUE);
        }
        EqualHeight => {
            p.boxed(2.0, 4.0, 15.0, 20.0, PAPER, INK);
            p.line(2.0, 12.0, 15.0, 12.0, INK);
            p.open(&[(17.0, 6.0), (19.0, 4.0), (21.0, 6.0)], BLUE);
            p.line(19.0, 4.0, 19.0, 20.0, BLUE);
            p.open(&[(17.0, 18.0), (19.0, 20.0), (21.0, 18.0)], BLUE);
        }
        EqualWidth => {
            p.boxed(4.0, 2.0, 20.0, 15.0, PAPER, INK);
            p.line(12.0, 2.0, 12.0, 15.0, INK);
            p.open(&[(6.0, 17.0), (4.0, 19.0), (6.0, 21.0)], BLUE);
            p.line(4.0, 19.0, 20.0, 19.0, BLUE);
            p.open(&[(18.0, 17.0), (20.0, 19.0), (18.0, 21.0)], BLUE);
        }
        SplitTable | JoinTable => {
            let gap = if icon == SplitTable { 3.0 } else { 0.5 };
            p.boxed(3.0, 2.0, 21.0, 12.0 - gap, PAPER, INK);
            p.boxed(3.0, 12.0 + gap, 21.0, 22.0, PAPER, INK);
            p.line(12.0, 2.0, 12.0, 12.0 - gap, INK);
            p.line(12.0, 12.0 + gap, 12.0, 22.0, INK);
            p.line(1.0, 12.0, 23.0, 12.0, BLUE);
        }
        FlipTable => {
            p.boxed(2.0, 4.0, 10.0, 20.0, SKY, BLUE);
            p.boxed(14.0, 4.0, 22.0, 20.0, PAPER, INK);
            p.line(12.0, 2.0, 12.0, 22.0, RED);
            p.line(2.0, 12.0, 10.0, 12.0, BLUE);
            p.line(14.0, 12.0, 22.0, 12.0, INK);
        }
        CellBorder => {
            p.frame(3.0, 3.0, 21.0, 21.0, BLUE);
            p.frame(4.0, 4.0, 20.0, 20.0, BLUE);
            p.line(12.0, 4.0, 12.0, 20.0, FIELD_EDGE);
            p.line(4.0, 12.0, 20.0, 12.0, FIELD_EDGE);
        }
        CellAlign => {
            p.boxed(2.0, 3.0, 22.0, 21.0, PAPER, INK);
            p.line(7.0, 9.0, 17.0, 9.0, BLUE);
            p.line(5.0, 12.0, 19.0, 12.0, BLUE);
            p.line(8.0, 15.0, 16.0, 15.0, BLUE);
        }
        DrawTable | EraseTable => {
            p.boxed(2.0, 3.0, 17.0, 17.0, PAPER, INK);
            p.line(2.0, 10.0, 17.0, 10.0, INK);
            p.line(9.5, 3.0, 9.5, 17.0, INK);
            if icon == DrawTable {
                p.thick(12.0, 21.0, 21.0, 11.0, ORANGE, 3.0);
            } else {
                p.poly(&[(12.0, 18.0), (18.0, 11.0), (22.0, 15.0), (16.0, 22.0)], RED, true);
            }
        }
        TableDesign => {
            p.boxed(2.0, 4.0, 22.0, 20.0, PAPER, BLUE);
            p.fill(2.0, 4.0, 22.0, 9.0, BLUE);
            p.fill(3.0, 13.0, 21.0, 16.5, SKY);
            p.line(9.0, 9.0, 9.0, 20.0, BLUE);
            p.line(15.0, 9.0, 15.0, 20.0, BLUE);
        }
        Formula => {
            p.boxed(2.0, 3.0, 22.0, 21.0, PAPER, INK);
            p.label("fx", 2.0, 3.0, 22.0, 21.0, BLUE, Font::GlyphItalic);
        }
        Thousands => {
            p.label("1,0", 0.0, 4.0, 24.0, 18.0, INK, Font::Label);
            p.line(4.0, 20.0, 20.0, 20.0, BLUE);
        }
        AutoFill => {
            p.boxed(3.0, 2.0, 15.0, 22.0, PAPER, INK);
            p.label("1", 3.0, 2.0, 15.0, 9.0, INK, Font::Ruler);
            p.label("2", 3.0, 8.5, 15.0, 15.5, INK, Font::Ruler);
            p.label("3", 3.0, 15.0, 15.0, 22.0, INK, Font::Ruler);
            p.line(19.0, 4.0, 19.0, 19.0, BLUE);
            p.open(&[(16.5, 16.5), (19.0, 19.0), (21.5, 16.5)], BLUE);
        }
        TableBreak => {
            p.boxed(3.0, 2.0, 21.0, 10.0, PAPER, INK);
            p.boxed(3.0, 14.0, 21.0, 22.0, PAPER, INK);
            for start in [2.0, 8.0, 14.0, 20.0] {
                p.line(start, 12.0, start + 3.0, 12.0, RED);
            }
        }
        TableSize => {
            p.boxed(2.0, 2.0, 16.0, 16.0, PAPER, INK);
            p.line(2.0, 9.0, 16.0, 9.0, INK);
            p.line(9.0, 2.0, 9.0, 16.0, INK);
            p.line(17.0, 17.0, 22.0, 22.0, BLUE);
            p.open(&[(22.0, 18.0), (22.0, 22.0), (18.0, 22.0)], BLUE);
        }
        MasterBoth => {
            p.boxed(2.0, 4.0, 11.5, 20.0, YELLOW, INK);
            p.boxed(12.5, 4.0, 22.0, 20.0, YELLOW, INK);
        }
        MasterOdd | MasterEven => {
            let left = if icon == MasterEven { YELLOW } else { PAPER };
            let right = if icon == MasterOdd { YELLOW } else { PAPER };
            p.boxed(2.0, 4.0, 11.5, 20.0, left, INK);
            p.boxed(12.5, 4.0, 22.0, 20.0, right, INK);
            let (l, r) = if icon == MasterEven { (2.0, 11.5) } else { (12.5, 22.0) };
            p.label(if icon == MasterEven { "2" } else { "1" }, l, 4.0, r, 20.0, INK, Font::Ruler);
        }
        MasterLast | MasterPage1 => {
            p.boxed(3.0, 2.0, 16.0, 18.0, PAPER, INK);
            p.boxed(8.0, 6.0, 21.0, 22.0, YELLOW, INK);
            p.label(if icon == MasterLast { "끝" } else { "n" }, 8.0, 6.0, 21.0, 22.0, INK, Font::Ruler);
        }
        PreviousItem => p.open(&[(15.0, 4.0), (7.0, 12.0), (15.0, 20.0)], BLUE),
        NextItem => p.open(&[(9.0, 4.0), (17.0, 12.0), (9.0, 20.0)], BLUE),
        DeleteItem => {
            p.page(3.0, 2.0, 17.0, 20.0, 4);
            p.badge_x(18.0, 18.0);
        }
        CloseScreen => {
            p.boxed(3.0, 3.0, 21.0, 21.0, PAPER, INK);
            p.thick(8.0, 8.0, 16.0, 16.0, RED, 1.8);
            p.thick(16.0, 8.0, 8.0, 16.0, RED, 1.8);
        }
        Link => {
            p.circle(8.0, 14.0, 5.0, INK, false);
            p.circle(16.0, 10.0, 5.0, BLUE, false);
        }
        Overlap => {
            p.boxed(3.0, 3.0, 15.0, 17.0, YELLOW, INK);
            p.frame(9.0, 7.0, 21.0, 21.0, BLUE);
        }
        Import => {
            p.boxed(3.0, 8.0, 21.0, 21.0, PAPER, INK);
            p.line(12.0, 2.0, 12.0, 15.0, BLUE);
            p.open(&[(8.0, 11.0), (12.0, 15.0), (16.0, 11.0)], BLUE);
        }
        ConvertNotes => {
            p.boxed(2.0, 3.0, 11.0, 15.0, PAPER, INK);
            p.fill(3.0, 11.0, 10.0, 14.0, GREEN);
            p.boxed(13.0, 9.0, 22.0, 21.0, PAPER, INK);
            p.label("[1]", 13.0, 9.0, 22.0, 17.0, INK, Font::Ruler);
            p.arrow_right(4.0, 19.0, 11.0, BLUE);
        }
        MemoGuide => {
            p.lines(2.0, 5.0, 10.0, 4, 4.5, INK);
            p.boxed(14.0, 4.0, 22.0, 14.0, YELLOW, ORANGE);
            p.open(&[(10.0, 18.5), (12.5, 18.5), (12.5, 9.0), (14.0, 9.0)], ORANGE);
        }
        MemoPane => {
            p.boxed(2.0, 2.0, 22.0, 22.0, PAPER, INK);
            p.boxed(2.0, 13.0, 22.0, 22.0, YELLOW, ORANGE);
            p.lines(5.0, 16.0, 19.0, 2, 3.0, INK);
        }
        PushButton => {
            p.canvas.round_outline(p.r(2.0, 6.0, 22.0, 18.0), 3.0, p.c(INK), p.w());
            p.label("확인", 2.0, 6.0, 22.0, 18.0, INK, Font::Ruler);
        }
        CheckBox => {
            p.boxed(4.0, 4.0, 20.0, 20.0, PAPER, INK);
            p.open(&[(7.0, 12.0), (11.0, 16.0), (17.0, 8.0)], BLUE);
        }
        ComboBox => {
            p.boxed(2.0, 7.0, 22.0, 17.0, PAPER, INK);
            p.line(15.0, 7.0, 15.0, 17.0, INK);
            p.open(&[(16.5, 11.0), (18.5, 13.5), (20.5, 11.0)], BLUE);
        }
        ListBox => {
            p.boxed(3.0, 3.0, 21.0, 21.0, PAPER, INK);
            p.fill(4.0, 8.0, 20.0, 12.0, SKY);
            p.lines(6.0, 6.0, 18.0, 4, 4.0, INK);
        }
        RadioButton => {
            p.circle(12.0, 12.0, 8.5, INK, false);
            p.circle(12.0, 12.0, 4.0, BLUE, true);
        }
        EditBox => {
            p.boxed(2.0, 7.0, 22.0, 17.0, PAPER, INK);
            p.label("가", 2.0, 7.0, 12.0, 17.0, INK, Font::Ruler);
            p.line(13.0, 9.0, 13.0, 15.0, BLUE);
        }
        FormScroll => {
            p.boxed(8.0, 2.0, 16.0, 22.0, PAPER, INK);
            p.fill(9.5, 9.0, 14.5, 15.0, BLUE);
            p.open(&[(10.0, 6.5), (12.0, 4.5), (14.0, 6.5)], INK);
            p.open(&[(10.0, 17.5), (12.0, 19.5), (14.0, 17.5)], INK);
        }
        FormDesign => {
            p.poly(&[(3.0, 20.0), (3.0, 4.0), (19.0, 20.0)], SKY, true);
            p.poly(&[(3.0, 20.0), (3.0, 4.0), (19.0, 20.0)], BLUE, false);
            p.thick(12.0, 11.0, 20.0, 3.0, ORANGE, 2.6);
        }
        RadioGroup => {
            for y in [6.0, 12.0, 18.0] {
                p.circle(7.0, y, 2.2, if y == 6.0 { BLUE } else { INK }, y == 6.0);
                p.line(12.0, y, 19.0, y, INK);
            }
            p.frame(2.0, 2.0, 22.0, 22.0, INK);
        }
        XmlDocument => {
            p.page(3.0, 2.0, 19.0, 22.0, 0);
            p.label("</>", 2.0, 8.0, 20.0, 19.0, BLUE, Font::Ruler);
        }
        XmlField => {
            p.open(&[(7.0, 5.0), (2.0, 12.0), (7.0, 19.0)], BLUE);
            p.open(&[(17.0, 5.0), (22.0, 12.0), (17.0, 19.0)], BLUE);
            p.line(9.0, 14.0, 15.0, 14.0, INK);
        }
        XmlGroup => {
            p.open(&[(6.0, 2.0), (2.0, 2.0), (2.0, 22.0), (6.0, 22.0)], BLUE);
            p.open(&[(18.0, 2.0), (22.0, 2.0), (22.0, 22.0), (18.0, 22.0)], BLUE);
            p.lines(7.0, 7.0, 17.0, 3, 5.0, INK);
        }
        Validate => {
            p.page(3.0, 2.0, 18.0, 22.0, 2);
            p.thick(9.0, 15.0, 13.0, 19.0, GREEN, 2.2);
            p.thick(13.0, 19.0, 22.0, 9.0, GREEN, 2.2);
        }
        Calendar => {
            p.boxed(3.0, 4.0, 21.0, 21.0, PAPER, INK);
            p.fill(3.0, 4.0, 21.0, 9.0, RED);
            p.label("31", 3.0, 9.0, 21.0, 21.0, INK, Font::Ruler);
        }
        Phrase => {
            p.boxed(2.0, 4.0, 22.0, 16.0, PAPER, INK);
            p.poly(&[(6.0, 16.0), (6.0, 21.0), (11.0, 16.0)], INK, true);
            p.lines(5.0, 8.0, 19.0, 2, 4.0, BLUE);
        }
        CharSpacing => {
            p.label("가", 0.0, 2.0, 11.0, 15.0, INK, Font::Label);
            p.label("가", 13.0, 2.0, 24.0, 15.0, INK, Font::Label);
            p.line(6.0, 19.0, 18.0, 19.0, BLUE);
            p.open(&[(8.0, 17.0), (6.0, 19.0), (8.0, 21.0)], BLUE);
            p.open(&[(16.0, 17.0), (18.0, 19.0), (16.0, 21.0)], BLUE);
        }
        CharWidth => {
            p.boxed(3.0, 4.0, 21.0, 16.0, PAPER, FIELD_EDGE);
            p.label("가", 3.0, 3.0, 21.0, 16.0, INK, Font::Glyph);
            p.arrow_right(4.0, 20.0, 20.0, BLUE);
        }
        CharBorder => {
            p.frame(4.0, 3.0, 20.0, 21.0, BLUE);
            p.label("가", 4.0, 3.0, 20.0, 21.0, INK, Font::Glyph);
        }
        ParagraphOptions => {
            p.lines(3.0, 5.0, 21.0, 3, 3.5, INK);
            p.lock(17.0, 17.0, ORANGE);
        }
        LineTabs => {
            p.arrow_right(3.0, 7.0, 13.0, BLUE);
            p.line(14.0, 4.0, 14.0, 10.0, BLUE);
            p.lines(3.0, 14.0, 21.0, 3, 3.5, INK);
        }
        StyleMadang => {
            for (l, t, colour) in [(2.0, 3.0, BLUE), (13.0, 3.0, GREEN), (2.0, 13.0, ORANGE), (13.0, 13.0, RED)] {
                p.boxed(l, t, l + 9.0, t + 8.0, PAPER, colour);
                p.fill(l + 2.0, t + 2.0, l + 7.0, t + 4.0, colour);
            }
        }
        PageCopy => {
            p.page(3.0, 2.0, 14.0, 17.0, 0);
            p.page(9.0, 6.0, 21.0, 22.0, 4);
        }
        PagePaste => {
            p.boxed(3.0, 3.0, 17.0, 20.0, YELLOW, ORANGE);
            p.boxed(7.0, 1.5, 13.0, 5.0, PAPER, INK);
            p.page(9.0, 8.0, 21.0, 22.0, 3);
        }
        Toolbars => {
            p.boxed(2.0, 3.0, 22.0, 21.0, PAPER, INK);
            p.fill(3.0, 4.0, 21.0, 10.0, SKY);
            for x in [5.0, 10.0, 15.0] {
                p.fill(x, 5.5, x + 3.0, 8.5, BLUE);
            }
        }
        Pages => {
            for (l, t) in [(3.0, 2.0), (13.0, 2.0), (3.0, 13.0), (13.0, 13.0)] {
                p.boxed(l, t, l + 8.0, t + 9.0, PAPER, INK);
            }
        }
        ZoomLock => {
            p.magnifier(9.0, 9.0, 6.0);
            p.lock(18.0, 17.0, ORANGE);
        }
        MailMerge => {
            p.boxed(2.0, 6.0, 22.0, 19.0, PAPER, INK);
            p.open(&[(2.0, 6.0), (12.0, 14.0), (22.0, 6.0)], INK);
        }
        AddIn => {
            p.boxed(4.0, 8.0, 16.0, 20.0, SKY, BLUE);
            p.circle(10.0, 7.0, 3.0, SKY, true);
            p.circle(17.0, 14.0, 3.0, SKY, true);
        }
    }
}

impl Pen<'_, '_> {
    fn align_lines(&self, rows: &[(f32, f32)]) {
        for (index, (l, r)) in rows.iter().enumerate() {
            let y = 4.0 + index as f32 * 4.0;
            self.fill(*l, y, *r, y + 1.5, INK);
        }
    }

    fn find_glass(&self) {
        self.magnifier(15.0, 13.0, 4.0);
    }
}
