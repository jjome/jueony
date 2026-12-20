//! HWPML documents (.hml), Hangul's one-file XML form: written from and read into a [`Flow`].
//! Colours are decimal 0xBBGGRR; paragraph lengths are kept doubled, as in HWP files.
use std::collections::HashMap;
use std::fmt::Write as _;

use roxmltree::Node;

use super::codepage;
use super::flow::*;
use super::html_write::base64;
use super::hwpx_read::{LOST_BOXES, LOST_COMMENTS, LOST_EQUATIONS, LOST_OLE, LOST_SHAPES, page_break_paragraph, push_text, readable_bullet, solve_columns};
use super::package::{XmlNode, parse_xml};

const LANGUAGES: [&str; 7] = ["Hangul", "Latin", "Hanja", "Japanese", "Other", "Symbol", "User"];
const NONE: u32 = u32::MAX;

fn bgr(color: u32) -> u32 {
    (color & 0xFF) << 16 | (color & 0xFF00) | (color >> 16 & 0xFF)
}

// ---------------------------------------------------------------- writing

#[derive(Clone, PartialEq)]
struct Shape {
    look: ParagraphLook,
    head: Option<(&'static str, usize, u8)>,
}

struct Writer<'a> {
    flow: &'a Flow,
    fonts: Vec<String>,
    borders: Vec<([Edge; 4], Option<u32>)>,
    letters: Vec<TextLook>,
    shapes: Vec<Shape>,
    tabs: Vec<Vec<TabStop>>,
    styles: Vec<(String, usize, usize)>,
    outline: Option<usize>,
    next: u32,
    notes: [u32; 2],
    depth: usize,
}

fn place<T: PartialEq>(list: &mut Vec<T>, item: T) -> usize {
    list.iter().position(|known| *known == item).unwrap_or_else(|| {
        list.push(item);
        list.len() - 1
    })
}

pub fn write(flow: &Flow) -> Vec<u8> {
    let mut writer = Writer {
        flow, fonts: Vec::new(), borders: vec![([Edge::default(); 4], None)], letters: Vec::new(), shapes: Vec::new(), tabs: vec![Vec::new()],
        styles: Vec::new(), outline: None, next: 1000, notes: [0; 2], depth: 0,
    };
    flow.each_paragraph(&mut |paragraph| {
        if let (None, Some(_), Some(mark)) = (writer.outline, paragraph.outline, &paragraph.list) {
            writer.outline = Some(mark.list);
        }
    });
    let (letter, shape) = (place(&mut writer.letters, TextLook::default()), place(&mut writer.shapes, Shape { look: ParagraphLook::default(), head: None }));
    writer.styles.push(("바탕글".into(), shape, letter));
    let mut body = String::new();
    for (index, section) in flow.sections.iter().enumerate() {
        let _ = write!(body, "<SECTION Id=\"{index}\">");
        let setup = writer.section(section);
        writer.blocks(&mut body, &section.blocks, Some(setup));
        body.push_str("</SECTION>");
    }
    let head = writer.head();
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?><HWPML Style=\"embed\" SubVersion=\"8.0.0.0\" Version=\"2.8\"><HEAD SecCnt=\"{}\"><DOCSUMMARY><TITLE>{}</TITLE></DOCSUMMARY><DOCSETTING><BEGINNUMBER Endnote=\"1\" Equation=\"1\" Footnote=\"1\" Page=\"1\" Picture=\"1\" Table=\"1\"/><CARETPOS List=\"0\" Para=\"0\" Pos=\"0\"/></DOCSETTING>{head}</HEAD><BODY>{body}</BODY><TAIL>",
        flow.sections.len(), escape(&flow.title),
    );
    if !flow.images.is_empty() {
        out.push_str("<BINDATASTORAGE>");
        for (index, image) in flow.images.iter().enumerate() {
            let _ = write!(out, "<BINDATA Compress=\"false\" Encoding=\"Base64\" Id=\"{}\" Size=\"{}\">{}</BINDATA>", index + 1, image.data.len(), base64(&image.data));
        }
        out.push_str("</BINDATASTORAGE>");
    }
    out.push_str("</TAIL></HWPML>");
    out.into_bytes()
}

fn edge_xml(name: &str, edge: &Edge) -> String {
    let kind = match edge.kind {
        EdgeKind::None => "None",
        EdgeKind::Solid => "Solid",
        EdgeKind::Dash => "Dash",
        EdgeKind::Dot => "Dot",
        EdgeKind::Double => "DoubleSlim",
    };
    let width = [10, 12, 15, 20, 25, 30, 40, 50, 60, 70, 100, 150, 200, 300, 400, 500].into_iter().min_by_key(|width: &i32| (width - edge.width).abs()).unwrap_or(12);
    format!("<{name} Color=\"{}\" Type=\"{kind}\" Width=\"{}mm\"/>", bgr(edge.color), f64::from(width) / 100.0)
}

fn languages(name: &str, value: impl Fn(usize) -> i32) -> String {
    let mut out = format!("<{name}");
    for (index, language) in LANGUAGES.iter().enumerate() {
        let _ = write!(out, " {language}=\"{}\"", value(index));
    }
    out.push_str("/>");
    out
}

impl Writer<'_> {
    fn head(&mut self) -> String {
        let looks = self.letters.clone();
        let fonts: Vec<(usize, usize)> = looks.iter().map(|look| (place(&mut self.fonts, look.font.clone()), place(&mut self.fonts, look.latin_font.clone()))).collect();
        let boxed: Vec<usize> = self.shapes.iter().map(|shape| place(&mut self.borders, (shape.look.borders, shape.look.fill)) + 1).collect();
        let tabs: Vec<usize> = self.shapes.iter().map(|shape| place(&mut self.tabs, shape.look.tabs.clone())).collect();
        let mut out = String::from("<MAPPINGTABLE>");
        if !self.flow.images.is_empty() {
            let _ = write!(out, "<BINDATALIST Count=\"{}\">", self.flow.images.len());
            for (index, image) in self.flow.images.iter().enumerate() {
                let _ = write!(out, "<BINITEM BinData=\"{}\" Format=\"{}\" Type=\"Embedding\"/>", index + 1, escape(&image.extension));
            }
            out.push_str("</BINDATALIST>");
        }
        out.push_str("<FACENAMELIST>");
        for language in LANGUAGES {
            let _ = write!(out, "<FONTFACE Count=\"{}\" Lang=\"{language}\">", self.fonts.len());
            for (index, font) in self.fonts.iter().enumerate() {
                let _ = write!(out, "<FONT Id=\"{index}\" Name=\"{}\" Type=\"ttf\"/>", escape(font));
            }
            out.push_str("</FONTFACE>");
        }
        let _ = write!(out, "</FACENAMELIST><BORDERFILLLIST Count=\"{}\">", self.borders.len());
        for (index, (edges, fill)) in self.borders.iter().enumerate() {
            let _ = write!(out, "<BORDERFILL BackSlash=\"0\" BreakCellSeparateLine=\"0\" CenterLine=\"0\" CounterBackSlash=\"0\" CounterSlash=\"0\" CrookedSlash=\"0\" Id=\"{}\" Shadow=\"false\" Slash=\"0\" ThreeD=\"false\">", index + 1);
            for (name, edge) in ["LEFTBORDER", "RIGHTBORDER", "TOPBORDER", "BOTTOMBORDER"].into_iter().zip(edges) {
                out.push_str(&edge_xml(name, edge));
            }
            if let Some(fill) = fill {
                let _ = write!(out, "<FILLBRUSH><WINDOWBRUSH Alpha=\"0\" FaceColor=\"{}\" HatchColor=\"0\"/></FILLBRUSH>", bgr(*fill));
            }
            out.push_str("</BORDERFILL>");
        }
        let _ = write!(out, "</BORDERFILLLIST><CHARSHAPELIST Count=\"{}\">", looks.len());
        for (index, (look, (hangul, latin))) in looks.iter().zip(&fonts).enumerate() {
            let _ = write!(out, "<CHARSHAPE BorderFillId=\"1\" Height=\"{}\" Id=\"{index}\" ShadeColor=\"{}\" SymMark=\"0\" TextColor=\"{}\" UseFontSpace=\"false\" UseKerning=\"false\">",
                look.size, look.shade.map_or(NONE, bgr), bgr(look.color));
            out.push_str(&languages("FONTID", |index| if index == 1 || index == 4 { *latin as i32 } else { *hangul as i32 }));
            for (name, value) in [("RATIO", look.ratio), ("CHARSPACING", look.spacing), ("RELSIZE", 100), ("CHAROFFSET", look.offset)] {
                out.push_str(&languages(name, |_| value));
            }
            for (on, name) in [(look.italic, "ITALIC"), (look.bold, "BOLD")] {
                if on {
                    let _ = write!(out, "<{name}/>");
                }
            }
            let shape = match look.underline {
                Underline::None => "",
                Underline::Single => "Solid",
                Underline::Double => "DoubleSlim",
                Underline::Dotted => "Dot",
                Underline::Dashed => "Dash",
                Underline::Wave => "Wave",
            };
            if !shape.is_empty() {
                let _ = write!(out, "<UNDERLINE Color=\"{}\" Shape=\"{shape}\" Type=\"Bottom\"/>", bgr(look.underline_color.unwrap_or(look.color)));
            }
            if look.strike {
                let _ = write!(out, "<STRIKEOUT Color=\"{}\" Shape=\"Solid\" Type=\"Continuous\"/>", bgr(look.color));
            }
            for (on, xml) in [
                (look.outline, "<OUTLINE Type=\"Solid\"/>"), (look.shadow, "<SHADOW Alpha=\"0\" Color=\"11711154\" OffsetX=\"10\" OffsetY=\"10\" Type=\"Drop\"/>"),
                (look.emboss, "<EMBOSS/>"), (look.engrave, "<ENGRAVE/>"), (look.superscript, "<SUPERSCRIPT/>"), (look.subscript, "<SUBSCRIPT/>"),
            ] {
                if on {
                    out.push_str(xml);
                }
            }
            out.push_str("</CHARSHAPE>");
        }
        let _ = write!(out, "</CHARSHAPELIST><TABDEFLIST Count=\"{}\">", self.tabs.len());
        for (index, stops) in self.tabs.iter().enumerate() {
            let _ = write!(out, "<TABDEF AutoTabLeft=\"false\" AutoTabRight=\"false\" Id=\"{index}\">");
            for stop in stops {
                let kind = match stop.kind {
                    TabKind::Left => "Left",
                    TabKind::Right => "Right",
                    TabKind::Center => "Center",
                    TabKind::Decimal => "Decimal",
                };
                let _ = write!(out, "<TABITEM Leader=\"{}\" Pos=\"{}\" Type=\"{kind}\"/>", if stop.dotted { "Dot" } else { "None" }, stop.position * 2);
            }
            out.push_str("</TABDEF>");
        }
        out.push_str("</TABDEFLIST>");
        self.lists(&mut out);
        let _ = write!(out, "<PARASHAPELIST Count=\"{}\">", self.shapes.len());
        for (index, shape) in self.shapes.iter().enumerate() {
            let look = &shape.look;
            let align = match look.align {
                Align::Justify => "Justify",
                Align::Left => "Left",
                Align::Center => "Center",
                Align::Right => "Right",
                Align::Distribute => "Distribute",
            };
            let (kind, list, level) = shape.head.unwrap_or(("None", 0, 0));
            let (spacing, value) = match look.line {
                LineSpacing::Percent(value) => ("Percent", value),
                LineSpacing::Fixed(value) => ("Fixed", value * 2),
                LineSpacing::AtLeast(value) => ("AtLeast", value * 2),
                LineSpacing::Between(value) => ("BetweenLines", value * 2),
            };
            let _ = write!(out,
                "<PARASHAPE Align=\"{align}\" AutoSpaceEAsianEng=\"false\" AutoSpaceEAsianNum=\"false\" BreakLatinWord=\"KeepWord\" BreakNonLatinWord=\"true\" Condense=\"0\" FontLineHeight=\"false\" Heading=\"{list}\" HeadingType=\"{kind}\" Id=\"{index}\" KeepLines=\"{}\" KeepWithNext=\"{}\" Level=\"{level}\" LineWrap=\"Break\" PageBreakBefore=\"{}\" SnapToGrid=\"true\" TabDef=\"{}\" VerAlign=\"Baseline\" WidowOrphan=\"{}\"><PARAMARGIN Indent=\"{}\" Left=\"{}\" LineSpacing=\"{value}\" LineSpacingType=\"{spacing}\" Next=\"{}\" Prev=\"{}\" Right=\"{}\"/><PARABORDER BorderFill=\"{}\" Connect=\"false\" IgnoreMargin=\"false\"/></PARASHAPE>",
                look.keep_lines, look.keep_with_next, look.page_break_before, tabs[index], look.widow_control,
                look.indent * 2, look.left * 2, look.after * 2, look.before * 2, look.right * 2, boxed[index],
            );
        }
        let _ = write!(out, "</PARASHAPELIST><STYLELIST Count=\"{}\">", self.styles.len());
        for (index, (name, shape, letter)) in self.styles.iter().enumerate() {
            let _ = write!(out, "<STYLE CharShape=\"{letter}\" EngName=\"{}\" Id=\"{index}\" LangId=\"1042\" LockForm=\"0\" Name=\"{}\" NextStyle=\"{index}\" ParaShape=\"{shape}\" Type=\"Para\"/>",
                if index == 0 { "Normal" } else { "" }, escape(name));
        }
        out.push_str("</STYLELIST></MAPPINGTABLE>");
        out
    }

    fn lists(&self, out: &mut String) {
        if self.flow.lists.is_empty() {
            return;
        }
        let _ = write!(out, "<NUMBERINGLIST Count=\"{}\">", self.flow.lists.len());
        for (index, list) in self.flow.lists.iter().enumerate() {
            let _ = write!(out, "<NUMBERING Id=\"{}\" Start=\"0\">", index + 1);
            for place in 0..7usize {
                let (format, pattern, start) = list.levels.get(place).filter(|level| level.bullet.is_none())
                    .map_or(("Digit".to_owned(), String::new(), 1), |level| (camel(&level.format), escape(&level.pattern), level.start));
                let _ = write!(out, "<PARAHEAD Alignment=\"Left\" AutoIndent=\"true\" Level=\"{}\" NumFormat=\"{format}\" Start=\"{start}\" TextOffset=\"50\" TextOffsetType=\"percent\" UseInstWidth=\"true\" WidthAdjust=\"0\">{pattern}</PARAHEAD>", place + 1);
            }
            out.push_str("</NUMBERING>");
        }
        let _ = write!(out, "</NUMBERINGLIST><BULLETLIST Count=\"{}\">", self.flow.lists.len());
        for (index, list) in self.flow.lists.iter().enumerate() {
            let mark = list.levels.iter().find_map(|level| level.bullet).unwrap_or('●');
            let _ = write!(out, "<BULLET Char=\"{}\" Id=\"{}\"><PARAHEAD Alignment=\"Left\" AutoIndent=\"true\" Level=\"1\" TextOffset=\"50\" TextOffsetType=\"percent\" UseInstWidth=\"false\" WidthAdjust=\"0\"/></BULLET>", escape(&mark.to_string()), index + 1);
        }
        out.push_str("</BULLETLIST>");
    }

    fn section(&mut self, section: &FlowSection) -> String {
        let page = &section.page;
        let (top, bottom) = (page.header.clamp(0, page.top.max(0)), page.footer.clamp(0, page.bottom.max(0)));
        let mut out = format!(
            "<SECDEF CharGrid=\"0\" FirstBorder=\"false\" FirstFill=\"false\" LineGrid=\"0\" OutlineShape=\"{}\" SpaceColumns=\"1134\" TabStop=\"8000\" TextDirection=\"0\" TextVerticalWidthHead=\"0\"><STARTNUMBER Equation=\"0\" Figure=\"0\" Page=\"{}\" PageStartsOn=\"Both\" Table=\"0\"/><HIDE Border=\"false\" EmptyLine=\"false\" Fill=\"false\" Footer=\"false\" Header=\"false\" MasterPage=\"false\" PageNumPos=\"false\"/><PAGEDEF GutterType=\"LeftOnly\" Height=\"{}\" Landscape=\"{}\" Width=\"{}\"><PAGEMARGIN Bottom=\"{bottom}\" Footer=\"{}\" Gutter=\"0\" Header=\"{}\" Left=\"{}\" Right=\"{}\" Top=\"{top}\"/></PAGEDEF></SECDEF><COLDEF Count=\"{}\" Layout=\"Left\" SameGap=\"{}\" SameSize=\"true\" Type=\"Newspaper\"/>",
            self.outline.map_or(1, |list| list + 1), section.first_page_number.unwrap_or(0), page.width.max(page.height), u8::from(page.landscape()),
            page.width.min(page.height), page.bottom - bottom, page.top - top, page.left, page.right, page.columns.max(1), page.column_gap,
        );
        for (tag, list) in [("HEADER", &section.headers), ("FOOTER", &section.footers)] {
            for (kind, blocks) in list {
                let kind = match kind {
                    PageKind::Both => "Both",
                    PageKind::Even => "Even",
                    PageKind::Odd => "Odd",
                };
                let _ = write!(out, "<{tag} ApplyPageType=\"{kind}\" SeriesNum=\"1\">");
                self.para_list(&mut out, blocks, if tag == "HEADER" { "Top" } else { "Bottom" }, None);
                let _ = write!(out, "</{tag}>");
            }
        }
        out
    }

    fn para_list(&mut self, out: &mut String, blocks: &[Block], align: &str, setup: Option<String>) {
        let _ = write!(out, "<PARALIST LineWrap=\"Break\" LinkListID=\"0\" LinkListIDNext=\"0\" TextDirection=\"0\" VertAlign=\"{align}\">");
        self.blocks(out, blocks, setup);
        out.push_str("</PARALIST>");
    }

    fn blocks(&mut self, out: &mut String, blocks: &[Block], mut setup: Option<String>) {
        self.depth += 1;
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => self.paragraph(out, paragraph, setup.take()),
                Block::Table(table) => {
                    let shape = place(&mut self.shapes, Shape { look: ParagraphLook { align: if table.align == Align::Justify { Align::Left } else { table.align }, ..ParagraphLook::default() }, head: None });
                    let _ = write!(out, "<P ColumnBreak=\"false\" PageBreak=\"false\" ParaShape=\"{shape}\" Style=\"0\"><TEXT CharShape=\"0\">{}", setup.take().unwrap_or_default());
                    self.table(out, table);
                    out.push_str("<CHAR/></TEXT></P>");
                }
            }
        }
        if blocks.is_empty() {
            self.paragraph(out, &FlowParagraph::default(), setup);
        }
        self.depth -= 1;
    }

    fn paragraph(&mut self, out: &mut String, paragraph: &FlowParagraph, setup: Option<String>) {
        let head = match (&paragraph.list, paragraph.outline) {
            (Some(mark), Some(level)) if self.outline == Some(mark.list) => Some(("Outline", 0, level)),
            (Some(mark), _) => {
                let bullet = self.flow.lists.get(mark.list).and_then(|list| list.level(mark.level)).is_some_and(|level| level.bullet.is_some());
                Some((if bullet { "Bullet" } else { "Number" }, mark.list + 1, mark.level.min(6)))
            }
            _ => None,
        };
        let shape = place(&mut self.shapes, Shape { look: paragraph.style.clone(), head });
        let look = place(&mut self.letters, paragraph.look.clone());
        let name = paragraph.style_name.trim();
        let style = if name.is_empty() { 0 } else {
            self.styles.iter().position(|(known, ..)| known == name).unwrap_or_else(|| {
                self.styles.push((name.to_owned(), shape, look));
                self.styles.len() - 1
            })
        };
        let _ = write!(out, "<P ColumnBreak=\"{}\" PageBreak=\"{}\" ParaShape=\"{shape}\" Style=\"{style}\">", paragraph.column_break, paragraph.page_break);
        if setup.is_some() || paragraph.inlines.is_empty() {
            let _ = write!(out, "<TEXT CharShape=\"{look}\">{}<CHAR/></TEXT>", setup.unwrap_or_default());
        }
        let mut links: Vec<u32> = Vec::new();
        for inline in &paragraph.inlines {
            let shape = match inline {
                Inline::Text(_, look) | Inline::Tab(look) | Inline::LineBreak(look) | Inline::PageNumber(look) | Inline::PageCount(look) | Inline::Note { look, .. } =>
                    place(&mut self.letters, look.clone()),
                _ => look,
            };
            let _ = write!(out, "<TEXT CharShape=\"{shape}\">");
            match inline {
                Inline::Text(text, _) => {
                    out.push_str("<CHAR>");
                    for letter in text.chars() {
                        match letter {
                            '\t' => out.push_str("<TAB/>"),
                            '\n' => out.push_str("<LINEBREAK/>"),
                            '\u{A0}' => out.push_str("<NBSPACE/>"),
                            letter => out.push_str(&escape(letter.encode_utf8(&mut [0; 4]))),
                        }
                    }
                    out.push_str("</CHAR>");
                }
                Inline::Tab(_) => out.push_str("<CHAR><TAB/></CHAR>"),
                Inline::LineBreak(_) => out.push_str("<CHAR><LINEBREAK/></CHAR>"),
                Inline::Picture(picture) => self.picture(out, picture),
                Inline::LinkStart(target) => {
                    self.next += 1;
                    links.push(self.next);
                    let (command, _) = super::hwpx_write::link_command(target);
                    let _ = write!(out, "<FIELDBEGIN Command=\"{}\" Editable=\"false\" InstId=\"{}\" Name=\"\" Type=\"Hyperlink\"/>", escape(&command), self.next);
                }
                Inline::LinkEnd => {
                    if links.pop().is_some() {
                        out.push_str("<FIELDEND Type=\"Hyperlink\"/>");
                    }
                }
                Inline::Note { end, blocks, .. } => {
                    let (tag, kind) = if *end { ("ENDNOTE", "Endnote") } else { ("FOOTNOTE", "Footnote") };
                    self.notes[usize::from(*end)] += 1;
                    let mark = auto_number(kind, self.notes[usize::from(*end)], ")");
                    let _ = write!(out, "<{tag}>");
                    self.para_list(out, blocks, "Top", Some(mark));
                    let _ = write!(out, "</{tag}>");
                }
                Inline::PageNumber(_) => out.push_str(&auto_number("Page", 1, "")),
                Inline::PageCount(_) => out.push_str(&auto_number("TotalPage", 1, "")),
                Inline::Bookmark(name) => { let _ = write!(out, "<BOOKMARK Name=\"{}\"/>", escape(name)); }
                // The window says that memos are left out.
                Inline::MemoStart(_) | Inline::MemoEnd(_) => out.push_str("<CHAR/>"),
            }
            out.push_str("</TEXT>");
        }
        for _ in links {
            let _ = write!(out, "<TEXT CharShape=\"{look}\"><FIELDEND Type=\"Hyperlink\"/></TEXT>");
        }
        out.push_str("</P>");
    }

    fn shape_object(&mut self, kind: &str, size: (i32, i32), place: Option<PicturePlace>, tall: Option<Align>) -> String {
        self.next += 1;
        let wrap = match place.map(|place| place.wrap) {
            Some(Wrap::Square) => "Square",
            Some(Wrap::Behind) => "BehindText",
            Some(Wrap::InFront) => "InFrontOfText",
            _ => "TopAndBottom",
        };
        let in_line = place.is_none() && tall.is_none();
        let (across, down) = if place.is_some_and(|place| place.from_paper) { ("Paper", "Paper") } else { ("Column", "Para") };
        let align = match tall {
            Some(Align::Center) => "Center",
            Some(Align::Right) => "Right",
            _ => "Left",
        };
        format!(
            "<SHAPEOBJECT InstId=\"{0}\" Lock=\"false\" NumberingType=\"{kind}\" TextFlow=\"BothSides\" TextWrap=\"{wrap}\" ZOrder=\"{0}\"><SIZE Height=\"{1}\" HeightRelTo=\"Absolute\" Protect=\"false\" Width=\"{2}\" WidthRelTo=\"Absolute\"/><POSITION AffectLSpacing=\"false\" AllowOverlap=\"false\" FlowWithText=\"true\" HoldAnchorAndSO=\"false\" HorzAlign=\"{align}\" HorzOffset=\"{3}\" HorzRelTo=\"{across}\" TreatAsChar=\"{in_line}\" VertAlign=\"Top\" VertOffset=\"{4}\" VertRelTo=\"{down}\"/><OUTSIDEMARGIN Bottom=\"0\" Left=\"0\" Right=\"0\" Top=\"0\"/></SHAPEOBJECT>",
            self.next, size.1, size.0, place.map_or(0, |place| place.x.max(0)), place.map_or(0, |place| place.y.max(0)),
        )
    }

    fn picture(&mut self, out: &mut String, picture: &FlowPicture) {
        let Some(image) = self.flow.images.get(picture.image) else { return };
        let (width, height) = (picture.width.max(100), picture.height.max(100));
        let pixels = image_size(&image.data).unwrap_or(((width / 75).max(1) as u32, (height / 75).max(1) as u32));
        let whole = (i64::from(pixels.0.min(1_000_000)) * 75, i64::from(pixels.1.min(1_000_000)) * 75);
        let [left, right, top, bottom] = picture.crop.map(i64::from);
        // Hangul 2024 stops reading the document at a picture without its turning and its matrices.
        const SAME: &str = "<TRANSMATRIX E1=\"1.000000\" E2=\"0.000000\" E3=\"0.000000\" E4=\"0.000000\" E5=\"1.000000\" E6=\"0.000000\"/>\
            <SCAMATRIX E1=\"1.000000\" E2=\"0.000000\" E3=\"0.000000\" E4=\"0.000000\" E5=\"1.000000\" E6=\"0.000000\"/>\
            <ROTMATRIX E1=\"1.000000\" E2=\"0.000000\" E3=\"0.000000\" E4=\"0.000000\" E5=\"1.000000\" E6=\"0.000000\"/>";
        out.push_str("<PICTURE Reverse=\"false\">");
        let object = self.shape_object("Figure", (width, height), picture.place, None);
        out.push_str(&object);
        let _ = write!(out,
            "<SHAPECOMPONENT CurHeight=\"{height}\" CurWidth=\"{width}\" GroupLevel=\"0\" HorzFlip=\"false\" OriHeight=\"{height}\" OriWidth=\"{width}\" VertFlip=\"false\" XPos=\"0\" YPos=\"0\"><ROTATIONINFO Angle=\"0\" CenterX=\"{}\" CenterY=\"{}\" Rotate=\"1\"/><RENDERINGINFO>{SAME}</RENDERINGINFO></SHAPECOMPONENT><IMAGERECT X0=\"0\" X1=\"{width}\" X2=\"{width}\" X3=\"0\" Y0=\"0\" Y1=\"0\" Y2=\"{height}\" Y3=\"{height}\"/><IMAGECLIP Bottom=\"{}\" Left=\"{}\" Right=\"{}\" Top=\"{}\"/><INSIDEMARGIN Bottom=\"0\" Left=\"0\" Right=\"0\" Top=\"0\"/><IMAGE Alpha=\"0\" BinItem=\"{}\" Bright=\"0\" Contrast=\"0\" Effect=\"RealPic\"/></PICTURE>",
            width / 2, height / 2, whole.1 * (1000 - bottom) / 1000, whole.0 * left / 1000, whole.0 * (1000 - right) / 1000, whole.1 * top / 1000, picture.image + 1,
        );
    }

    fn table(&mut self, out: &mut String, table: &FlowTable) {
        let mut table = table.clone();
        table.fill_gaps();
        let frame = place(&mut self.borders, ([Edge::solid(12, 0); 4], None)) + 1;
        let heights: Vec<i32> = (0..table.rows).map(|row| {
            let text = table.cells.iter().filter(|cell| cell.row == row && cell.row_span <= 1)
                .map(|cell| super::hwpx_write::blocks_height(&cell.blocks, (table.cell_width(cell) - cell.margins[0] - cell.margins[1]).max(500)) + cell.margins[2] + cell.margins[3]).max();
            table.row_height(row).max(text.unwrap_or(0)).max(282)
        }).collect();
        let height: i32 = heights.iter().sum();
        let tall = (self.depth <= 1 && height > 20_000).then_some(table.align);
        let _ = write!(out, "<TABLE BorderFill=\"{frame}\" CellSpacing=\"0\" ColCount=\"{}\" PageBreak=\"Cell\" RepeatHeader=\"{}\" RowCount=\"{}\">", table.columns.len(), table.repeat_header, table.rows);
        let mut object = self.shape_object("Table", (table.width(), height), None, tall);
        if !table.caption.is_empty() {
            let mut caption = format!("<CAPTION FullSize=\"false\" Gap=\"850\" LastWidth=\"{}\" Side=\"{}\" Width=\"8504\">", table.width(), if table.caption_above { "Top" } else { "Bottom" });
            self.para_list(&mut caption, &table.caption, "Top", None);
            caption.push_str("</CAPTION></SHAPEOBJECT>");
            object = object.replacen("</SHAPEOBJECT>", &caption, 1);
        }
        out.push_str(&object);
        out.push_str("<INSIDEMARGIN Bottom=\"141\" Left=\"510\" Right=\"510\" Top=\"141\"/>");
        for row in 0..table.rows {
            out.push_str("<ROW>");
            for cell in table.row_cells(row) {
                let border = place(&mut self.borders, (cell.borders, cell.fill)) + 1;
                let end = (usize::from(row) + usize::from(cell.row_span.max(1))).min(heights.len());
                let _ = write!(out, "<CELL BorderFill=\"{border}\" ColAddr=\"{}\" ColSpan=\"{}\" Dirty=\"false\" Editable=\"false\" HasMargin=\"true\" Header=\"{}\" Height=\"{}\" Protect=\"false\" RowAddr=\"{row}\" RowSpan=\"{}\" Width=\"{}\"><CELLMARGIN Bottom=\"{}\" Left=\"{}\" Right=\"{}\" Top=\"{}\"/>",
                    cell.column, cell.column_span.max(1), cell.header, heights[usize::from(row)..end].iter().sum::<i32>(), cell.row_span.max(1), table.cell_width(cell),
                    cell.margins[3], cell.margins[0], cell.margins[1], cell.margins[2]);
                let vertical = match cell.vertical {
                    CellAlign::Top => "Top",
                    CellAlign::Center => "Center",
                    CellAlign::Bottom => "Bottom",
                };
                self.para_list(out, &cell.blocks, vertical, None);
                out.push_str("</CELL>");
            }
            out.push_str("</ROW>");
        }
        out.push_str("</TABLE>");
    }
}

fn auto_number(kind: &str, number: u32, suffix: &str) -> String {
    format!("<AUTONUM Number=\"{number}\" NumberType=\"{kind}\"><AUTONUMFORMAT PrefixChar=\"\" SuffixChar=\"{suffix}\" Superscript=\"false\" Type=\"Digit\" UserChar=\"\"/></AUTONUM>")
}

/// HWPX's CIRCLED_DIGIT is HWPML's CircledDigit.
fn camel(name: &str) -> String {
    name.split('_').map(|part| {
        let mut letters = part.chars();
        letters.next().map_or_else(String::new, |first| first.to_string() + &letters.as_str().to_ascii_lowercase())
    }).collect()
}

fn upper(name: &str) -> String {
    let mut out = String::new();
    for (index, letter) in name.chars().enumerate() {
        if letter.is_ascii_uppercase() && index > 0 {
            out.push('_');
        }
        out.push(letter.to_ascii_uppercase());
    }
    out
}

// ---------------------------------------------------------------- reading

#[derive(Default)]
struct Reader<'a, 'input> {
    flow: Flow,
    fonts: HashMap<(String, String), String>,
    borders: HashMap<String, ([Edge; 4], Option<u32>)>,
    letters: HashMap<String, TextLook>,
    shapes: HashMap<String, (ParagraphLook, Option<(String, String, u8)>)>,
    styles: HashMap<String, String>,
    tabs: HashMap<String, Vec<TabStop>>,
    numberings: HashMap<String, usize>,
    bullets: HashMap<String, usize>,
    /// BINITEM's place, from 1 → its stored data and format.
    items: Vec<(String, String)>,
    stored: HashMap<String, Node<'a, 'input>>,
    pictures: HashMap<usize, Option<usize>>,
    counter: ListCounter,
    outline: String,
    section: FlowSection,
    links: Vec<bool>,
    depth: usize,
}

pub fn is_hml(bytes: &[u8]) -> bool {
    let head = match bytes {
        [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..] => codepage::decode_unicode(&bytes[..bytes.len().min(4096) & !1]).unwrap_or_default(),
        _ => String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).into_owned(),
    };
    head.contains("<HWPML")
}

pub fn read(bytes: &[u8]) -> Option<Flow> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_ascii_lowercase();
    let declared = head.split("encoding=").nth(1).and_then(|rest| codepage::page_of(rest.trim_start_matches(['"', '\'']).split(['"', '\'']).next()?));
    let text = codepage::decode_any(bytes, declared);
    let document = parse_xml(text.trim_start_matches('\u{FEFF}'))?;
    let root = document.root_element();
    if !root.called("HWPML") {
        return None;
    }
    let mut reader = Reader::default();
    reader.flow.title = root.find("TITLE").and_then(|title| title.text()).unwrap_or_default().trim().to_owned();
    for node in root.child("TAIL").into_iter().flat_map(|tail| tail.descendants()).filter(|node| node.called("BINDATA")) {
        reader.stored.insert(node.attr("Id").unwrap_or_default().to_owned(), node);
    }
    for node in root.child("HEAD")?.descendants().filter(|node| node.is_element()) {
        reader.mapping(node);
    }
    for section in root.child("BODY")?.each("SECTION") {
        reader.section = FlowSection::default();
        let mut blocks = Vec::new();
        for paragraph in section.each("P") {
            reader.paragraph(paragraph, &mut blocks);
        }
        let mut done = std::mem::take(&mut reader.section);
        done.blocks = blocks;
        reader.flow.sections.push(done);
    }
    Some(reader.flow)
}

fn color(node: Node<'_, '_>, name: &str) -> Option<u32> {
    let value: u32 = node.attr(name)?.trim().parse().ok()?;
    (value <= 0xFF_FFFF).then(|| bgr(value))
}

fn flag(node: Node<'_, '_>, name: &str) -> bool {
    matches!(node.attr(name), Some("true" | "1"))
}

impl<'a, 'input: 'a> Reader<'a, 'input> {
    fn mapping(&mut self, node: Node<'a, 'input>) {
        let id = || node.attr("Id").unwrap_or_default().to_owned();
        match node.tag_name().name() {
            "BINITEM" => self.items.push((node.attr("BinData").unwrap_or_default().to_owned(), node.attr("Format").unwrap_or_default().to_ascii_lowercase())),
            "FONTFACE" => {
                for font in node.each("FONT") {
                    self.fonts.insert((node.attr("Lang").unwrap_or_default().to_owned(), font.attr("Id").unwrap_or_default().to_owned()), font.attr("Name").unwrap_or_default().to_owned());
                }
            }
            "BORDERFILL" => {
                let edges = ["LEFTBORDER", "RIGHTBORDER", "TOPBORDER", "BOTTOMBORDER"].map(|name| node.child(name).map_or(Edge::default(), |line| Edge {
                    kind: match line.attr("Type").unwrap_or("Solid") {
                        "None" => EdgeKind::None,
                        "Dash" | "LongDash" | "DashDot" | "DashDotDot" => EdgeKind::Dash,
                        "Dot" | "Circle" => EdgeKind::Dot,
                        "DoubleSlim" | "SlimThick" | "ThickSlim" | "SlimThickSlim" => EdgeKind::Double,
                        _ => EdgeKind::Solid,
                    },
                    width: line.attr("Width").and_then(|width| width.trim_end_matches("mm").trim().parse::<f64>().ok()).map_or(12, |width| (width * 100.0).round() as i32),
                    color: color(line, "Color").unwrap_or(0),
                }));
                let fill = node.find("WINDOWBRUSH").and_then(|brush| color(brush, "FaceColor"));
                self.borders.insert(id(), (edges, fill));
            }
            "CHARSHAPE" => {
                let language = |name: &str, language: &str| node.child(name).and_then(|child| child.attr(language));
                let value = |name: &str, usual: i32| node.child(name).and_then(|child| child.number("Hangul")).unwrap_or(usual);
                let font = |name: &str| language("FONTID", name).and_then(|id| self.fonts.get(&(name.to_owned(), id.to_owned()))).cloned();
                let hangul = font("Hangul").unwrap_or_else(|| TextLook::default().font);
                let on = |name: &str| node.child(name).is_some();
                let look = TextLook {
                    latin_font: font("Latin").unwrap_or_else(|| hangul.clone()), font: hangul, size: node.number("Height").unwrap_or(1000).max(100),
                    bold: on("BOLD"), italic: on("ITALIC"),
                    underline: node.child("UNDERLINE").filter(|line| !matches!(line.attr("Type"), Some("None" | "Top"))).map_or(Underline::None, |line| match line.attr("Shape") {
                        Some("DoubleSlim") => Underline::Double,
                        Some("Dot" | "Circle") => Underline::Dotted,
                        Some("Dash" | "LongDash" | "DashDot" | "DashDotDot") => Underline::Dashed,
                        Some("Wave" | "DoubleWave") => Underline::Wave,
                        _ => Underline::Single,
                    }),
                    underline_color: node.child("UNDERLINE").and_then(|line| color(line, "Color")), strike: node.child("STRIKEOUT").is_some_and(|line| line.attr("Type") != Some("None")),
                    superscript: on("SUPERSCRIPT"), subscript: on("SUBSCRIPT"), color: color(node, "TextColor").unwrap_or(0), shade: color(node, "ShadeColor"),
                    spacing: value("CHARSPACING", 0), ratio: value("RATIO", 100), offset: value("CHAROFFSET", 0),
                    outline: node.child("OUTLINE").is_some_and(|line| line.attr("Type") != Some("None")),
                    shadow: node.child("SHADOW").is_some_and(|line| line.attr("Type") != Some("None")), emboss: on("EMBOSS"), engrave: on("ENGRAVE"),
                };
                self.letters.insert(id(), look);
            }
            "TABDEF" => {
                let stops = node.each("TABITEM").into_iter().filter_map(|stop| Some(TabStop {
                    position: stop.number("Pos")? / 2,
                    kind: match stop.attr("Type") {
                        Some("Right") => TabKind::Right,
                        Some("Center") => TabKind::Center,
                        Some("Decimal") => TabKind::Decimal,
                        _ => TabKind::Left,
                    },
                    dotted: stop.attr("Leader").is_some_and(|leader| leader != "None"),
                })).collect();
                self.tabs.insert(id(), stops);
            }
            "NUMBERING" => {
                let levels = node.each("PARAHEAD").into_iter().map(|head| ListLevel::number(
                    &upper(head.attr("NumFormat").unwrap_or("Digit")), head.text().unwrap_or_default(), head.number("Start").unwrap_or(1).max(0) as u32)).collect();
                let index = self.flow.add_list(ListDefinition { levels });
                self.numberings.insert(id(), index);
            }
            "BULLET" => {
                let mark = node.attr("Char").and_then(|mark| mark.chars().next()).map_or('●', readable_bullet);
                let index = self.flow.add_list(ListDefinition { levels: vec![ListLevel::bullet(mark)] });
                self.bullets.insert(id(), index);
            }
            "PARASHAPE" => {
                let mut look = ParagraphLook {
                    align: match node.attr("Align") {
                        Some("Left") => Align::Left,
                        Some("Right") => Align::Right,
                        Some("Center") => Align::Center,
                        Some("Distribute" | "DistributeSpace") => Align::Distribute,
                        _ => Align::Justify,
                    },
                    keep_with_next: flag(node, "KeepWithNext"), keep_lines: flag(node, "KeepLines"), widow_control: flag(node, "WidowOrphan"),
                    page_break_before: flag(node, "PageBreakBefore"), tabs: node.attr("TabDef").and_then(|id| self.tabs.get(id)).cloned().unwrap_or_default(),
                    ..ParagraphLook::default()
                };
                if let Some(margin) = node.child("PARAMARGIN") {
                    let side = |name: &str| margin.number(name).unwrap_or(0) / 2;
                    (look.left, look.right, look.indent, look.before, look.after) = (side("Left"), side("Right"), side("Indent"), side("Prev"), side("Next"));
                    look.line = match margin.attr("LineSpacingType") {
                        Some("Fixed") => LineSpacing::Fixed(side("LineSpacing")),
                        Some("AtLeast") => LineSpacing::AtLeast(side("LineSpacing")),
                        Some("BetweenLines") => LineSpacing::Between(side("LineSpacing")),
                        _ => LineSpacing::Percent(margin.number("LineSpacing").unwrap_or(160)),
                    };
                }
                if let Some((edges, fill)) = node.child("PARABORDER").and_then(|border| self.borders.get(border.attr("BorderFill")?)) {
                    (look.borders, look.fill) = (*edges, *fill);
                }
                let head = node.attr("HeadingType").filter(|kind| *kind != "None")
                    .map(|kind| (kind.to_owned(), node.attr("Heading").unwrap_or_default().to_owned(), node.number("Level").unwrap_or(0).clamp(0, 9) as u8));
                self.shapes.insert(id(), (look, head));
            }
            "STYLE" if node.attr("Type") != Some("Char") => { self.styles.insert(id(), node.attr("Name").unwrap_or_default().to_owned()); }
            _ => {}
        }
    }

    fn para_list(&mut self, owner: Node<'a, 'input>) -> Vec<Block> {
        let mut blocks = Vec::new();
        if self.depth > 40 {
            return blocks;
        }
        self.depth += 1;
        for paragraph in owner.child("PARALIST").into_iter().flat_map(|list| list.each("P")) {
            self.paragraph(paragraph, &mut blocks);
        }
        self.depth -= 1;
        blocks
    }

    fn paragraph(&mut self, node: Node<'a, 'input>, blocks: &mut Vec<Block>) {
        let (style, head) = node.attr("ParaShape").and_then(|id| self.shapes.get(id)).cloned().unwrap_or_default();
        let texts = node.each("TEXT");
        if self.depth == 0 {
            for text in &texts {
                if let Some(setup) = text.child("SECDEF") {
                    self.page_setup(setup);
                }
            }
        }
        let mut paragraph = FlowParagraph {
            style, style_name: node.attr("Style").and_then(|id| self.styles.get(id)).cloned().unwrap_or_default(), page_break: flag(node, "PageBreak"),
            column_break: flag(node, "ColumnBreak"), look: texts.first().and_then(|text| self.letters.get(text.attr("CharShape")?)).cloned().unwrap_or_default(), ..FlowParagraph::default()
        };
        if let Some((kind, id, level)) = head {
            let list = match kind.as_str() {
                "Number" => self.numberings.get(&id),
                "Bullet" => self.bullets.get(&id),
                _ => {
                    paragraph.outline = Some(level);
                    self.numberings.get(&self.outline)
                }
            }.copied();
            if let Some(index) = list {
                let (marker, number) = self.counter.next(index, &self.flow.lists[index], level);
                if !marker.is_empty() {
                    paragraph.list = Some(ListMark { list: index, level, marker, number });
                }
            }
        }
        let mut held = false;
        for text in texts {
            let look = text.attr("CharShape").and_then(|id| self.letters.get(id)).cloned().unwrap_or_default();
            for child in text.children().filter(Node::is_element) {
                let Some((mut table, in_line)) = self.run(child, &look, &mut paragraph.inlines) else { continue };
                held = true;
                if !paragraph.is_empty() && in_line {
                    let rest = FlowParagraph { inlines: Vec::new(), page_break: false, column_break: false, list: None, ..paragraph.clone() };
                    blocks.push(Block::Paragraph(std::mem::replace(&mut paragraph, rest)));
                }
                if in_line && table.align == Align::Justify {
                    table.align = paragraph.style.align;
                }
                if std::mem::take(&mut paragraph.page_break) {
                    blocks.push(Block::Paragraph(page_break_paragraph()));
                }
                blocks.push(Block::Table(table));
            }
        }
        if !held || !paragraph.is_empty() {
            blocks.push(Block::Paragraph(paragraph));
        }
    }

    fn page_setup(&mut self, node: Node<'_, '_>) {
        self.outline = node.attr("OutlineShape").unwrap_or_default().to_owned();
        self.section.first_page_number = node.child("STARTNUMBER").and_then(|start| start.number("Page")).filter(|page| *page > 0).map(|page| page as u32);
        let Some(paper) = node.child("PAGEDEF") else { return };
        let page = &mut self.section.page;
        page.width = paper.number("Width").unwrap_or(page.width);
        page.height = paper.number("Height").unwrap_or(page.height);
        if flag(paper, "Landscape") && page.width < page.height {
            std::mem::swap(&mut page.width, &mut page.height);
        }
        if let Some(margin) = paper.child("PAGEMARGIN") {
            let side = |name: &str| margin.number(name).unwrap_or(0);
            (page.left, page.right) = (side("Left") + side("Gutter"), side("Right"));
            (page.header, page.top) = (side("Top"), side("Top") + side("Header"));
            (page.footer, page.bottom) = (side("Bottom"), side("Bottom") + side("Footer"));
        }
    }

    fn run(&mut self, node: Node<'a, 'input>, look: &TextLook, inlines: &mut Vec<Inline>) -> Option<(FlowTable, bool)> {
        match node.tag_name().name() {
            "CHAR" => {
                for child in node.children() {
                    if child.is_text() {
                        push_text(inlines, child.text().unwrap_or_default(), look.clone());
                        continue;
                    }
                    match child.tag_name().name() {
                        "TAB" => inlines.push(Inline::Tab(look.clone())),
                        "LINEBREAK" => inlines.push(Inline::LineBreak(look.clone())),
                        "NBSPACE" => push_text(inlines, "\u{A0}", look.clone()),
                        "FWSPACE" => push_text(inlines, "\u{2002}", look.clone()),
                        "HYPEN" | "HYPHEN" => push_text(inlines, "\u{AD}", look.clone()),
                        _ => {}
                    }
                }
            }
            "TABLE" => {
                let in_line = node.find("POSITION").is_none_or(|position| flag(position, "TreatAsChar"));
                return Some((self.table(node), in_line));
            }
            "PICTURE" => {
                let item = node.child("IMAGE").and_then(|image| image.number("BinItem"))?;
                let index = self.image(usize::try_from(item).ok()?.checked_sub(1)?)?;
                let object = node.child("SHAPEOBJECT");
                let size = |name: &str| object.and_then(|object| object.child("SIZE")).and_then(|size| size.number(name)).filter(|size| *size > 0).unwrap_or(7200);
                let position = object.and_then(|object| object.child("POSITION")).filter(|position| !flag(*position, "TreatAsChar"));
                let place = position.map(|position| PicturePlace {
                    x: position.number("HorzOffset").unwrap_or(0), y: position.number("VertOffset").unwrap_or(0),
                    from_paper: position.attr("HorzRelTo") == Some("Paper") && position.attr("VertRelTo") == Some("Paper"),
                    wrap: match object.and_then(|object| object.attr("TextWrap")) {
                        Some("TopAndBottom") => Wrap::TopAndBottom,
                        Some("BehindText") => Wrap::Behind,
                        Some("InFrontOfText") => Wrap::InFront,
                        _ => Wrap::Square,
                    },
                });
                inlines.push(Inline::Picture(FlowPicture { image: index, width: size("Width"), height: size("Height"), place, ..FlowPicture::default() }));
            }
            "COLDEF" if self.depth == 0 => {
                self.section.page.columns = node.number("Count").unwrap_or(1).clamp(1, 45) as u16;
                self.section.page.column_gap = node.number("SameGap").unwrap_or(0).max(0);
            }
            "HEADER" | "FOOTER" => {
                let kind = match node.attr("ApplyPageType") {
                    Some("Even") => PageKind::Even,
                    Some("Odd") => PageKind::Odd,
                    _ => PageKind::Both,
                };
                let blocks = self.para_list(node);
                let list = if node.called("HEADER") { &mut self.section.headers } else { &mut self.section.footers };
                if !list.iter().any(|(known, _)| *known == kind) {
                    list.push((kind, blocks));
                }
            }
            "FOOTNOTE" | "ENDNOTE" => {
                let blocks = self.para_list(node);
                inlines.push(Inline::Note { end: node.called("ENDNOTE"), blocks, look: look.clone() });
            }
            "AUTONUM" => match node.attr("NumberType") {
                Some("Page") => inlines.push(Inline::PageNumber(look.clone())),
                Some("TotalPage") => inlines.push(Inline::PageCount(look.clone())),
                Some("Footnote" | "Endnote") => {}
                _ => push_text(inlines, node.attr("Number").unwrap_or("1"), look.clone()),
            },
            "PAGENUM" => {
                let position = node.attr("Pos").unwrap_or("BottomCenter");
                let align = if position.ends_with("Center") { Align::Center } else if position.ends_with("Left") || position.starts_with("Inside") { Align::Left } else { Align::Right };
                let paragraph = Block::Paragraph(FlowParagraph {
                    style: ParagraphLook { align, ..ParagraphLook::default() }, inlines: vec![Inline::PageNumber(look.clone())], look: look.clone(), ..FlowParagraph::default()
                });
                let list = if position.contains("Top") { &mut self.section.headers } else { &mut self.section.footers };
                if list.is_empty() {
                    list.push((PageKind::Both, Vec::new()));
                }
                for (_, blocks) in list {
                    blocks.push(paragraph.clone());
                }
            }
            "NEWNUM" if node.attr("NumberType") == Some("Page") => self.section.first_page_number = node.number("Number").map(|number| number.max(1) as u32),
            "BOOKMARK" => inlines.extend(node.attr("Name").map(|name| Inline::Bookmark(name.to_owned()))),
            "FIELDBEGIN" => {
                let target = node.attr("Command").filter(|_| node.attr("Type") == Some("Hyperlink")).map(super::hwpx_read::link_target).filter(|target| !target.is_empty());
                self.links.push(target.is_some());
                inlines.extend(target.map(Inline::LinkStart));
            }
            "FIELDEND" => {
                if self.links.pop() == Some(true) {
                    inlines.push(Inline::LinkEnd);
                }
            }
            "EQUATION" => {
                self.flow.losses.insert(LOST_EQUATIONS);
                push_text(inlines, node.child("SCRIPT").and_then(|script| script.text()).unwrap_or_default().trim(), TextLook { italic: true, ..look.clone() });
            }
            "OLE" => { self.flow.losses.insert(LOST_OLE); }
            "HIDDENCOMMENT" => { self.flow.losses.insert(LOST_COMMENTS); }
            "RECTANGLE" | "ELLIPSE" | "POLYGON" | "CURVE" | "ARC" | "LINE" | "CONTAINER" | "TEXTART" => {
                let Some(text) = node.descendants().find(|node| node.called("DRAWTEXT")) else {
                    self.flow.losses.insert(LOST_SHAPES);
                    return None;
                };
                self.flow.losses.insert(LOST_BOXES);
                let width = node.find("SIZE").and_then(|size| size.number("Width")).unwrap_or(14_173).clamp(1417, self.section.page.text_width());
                let cell = FlowCell { row_span: 1, column_span: 1, borders: [Edge::solid(12, 0); 4], margins: [283; 4], blocks: self.para_list(text), ..FlowCell::default() };
                return Some((FlowTable { columns: vec![width], rows: 1, cells: vec![cell], align: Align::Left, ..FlowTable::default() }, false));
            }
            _ => {}
        }
        None
    }

    fn image(&mut self, item: usize) -> Option<usize> {
        if let Some(known) = self.pictures.get(&item) {
            return *known;
        }
        let (stored, format) = self.items.get(item)?.clone();
        let image = self.stored.get(&stored).and_then(|node| {
            let text = node.text()?;
            let mut data = super::html_write::from_base64(text)?;
            if flag(*node, "Compress") {
                data = miniz_oxide::inflate::decompress_to_vec_with_limit(&data, 256 * 1024 * 1024)
                    .or_else(|_| miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&data, 256 * 1024 * 1024)).ok()?;
            }
            (!data.is_empty()).then_some(data)
        }).map(|data| {
            let extension = image_extension(&data).map_or(format, str::to_owned);
            self.flow.add_image(data, &extension)
        });
        self.pictures.insert(item, image);
        image
    }

    fn table(&mut self, node: Node<'a, 'input>) -> FlowTable {
        const SIDES: [&str; 4] = ["Left", "Right", "Top", "Bottom"];
        let mut table = FlowTable {
            rows: node.number("RowCount").unwrap_or(0).clamp(0, 65_000) as u16, repeat_header: flag(node, "RepeatHeader"),
            page_break: node.attr("PageBreak").is_some_and(|value| value != "None"), ..FlowTable::default()
        };
        if let Some(position) = node.child("SHAPEOBJECT").and_then(|object| object.child("POSITION")).filter(|position| !flag(*position, "TreatAsChar")) {
            table.align = match position.attr("HorzAlign") {
                Some("Center") => Align::Center,
                Some("Right") => Align::Right,
                _ => Align::Left,
            };
        }
        let inner = SIDES.map(|side| node.child("INSIDEMARGIN").and_then(|margin| margin.number(side)).unwrap_or(141));
        let mut widths = Vec::new();
        for cell in node.each("ROW").into_iter().flat_map(|row| row.each("CELL")) {
            let number = |name: &str, least: i32| cell.number(name).unwrap_or(least).max(least);
            let (borders, fill) = cell.attr("BorderFill").and_then(|id| self.borders.get(id)).copied().unwrap_or_default();
            let margins = if flag(cell, "HasMargin") || cell.attr("HasMargin").is_none() {
                SIDES.map(|side| cell.child("CELLMARGIN").and_then(|margin| margin.number(side)).unwrap_or(141).max(0))
            } else {
                inner
            };
            let read = FlowCell {
                row: number("RowAddr", 0) as u16, column: number("ColAddr", 0) as u16, row_span: number("RowSpan", 1) as u16, column_span: number("ColSpan", 1) as u16,
                height: number("Height", 0), borders, fill, margins, header: flag(cell, "Header"),
                vertical: match cell.child("PARALIST").and_then(|list| list.attr("VertAlign")) {
                    Some("Center") => CellAlign::Center,
                    Some("Bottom") => CellAlign::Bottom,
                    _ => CellAlign::Top,
                },
                blocks: self.para_list(cell),
            };
            widths.push((usize::from(read.column), usize::from(read.column_span), number("Width", 0)));
            table.cells.push(read);
        }
        table.columns = solve_columns(node.number("ColCount").unwrap_or(0).clamp(0, 4096) as usize, &widths);
        if let Some(caption) = node.child("SHAPEOBJECT").and_then(|object| object.child("CAPTION")) {
            table.caption_above = caption.attr("Side") == Some("Top");
            table.caption = self.para_list(caption);
        }
        table
    }
}

#[cfg(test)]
#[test]
fn a_picture_has_what_hangul_needs_to_read_on() {
    let data = super::images::encode_png(1, 1, png::ColorType::Rgb, &[70, 130, 180]).unwrap();
    let picture = FlowPicture {
        image: 0, width: 3000, height: 3000, description: String::new(), link: None, place: None, crop: [0; 4],
    };
    let paragraph = FlowParagraph { inlines: vec![Inline::Picture(picture)], ..Default::default() };
    let flow = Flow {
        sections: vec![FlowSection { blocks: vec![Block::Paragraph(paragraph)], ..Default::default() }],
        images: vec![FlowImage { data, extension: "png".into() }], ..Default::default()
    };
    let text = String::from_utf8(write(&flow)).unwrap();
    let component = text.split("<SHAPECOMPONENT").nth(1).and_then(|rest| rest.split("</SHAPECOMPONENT>").next()).unwrap();
    for part in ["<ROTATIONINFO", "<TRANSMATRIX", "<SCAMATRIX", "<ROTMATRIX"] {
        assert!(component.contains(part), "{part}");
    }
}
