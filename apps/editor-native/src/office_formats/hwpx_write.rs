//! A [`Flow`] written as an HWPX package.
use std::fmt::Write as _;

use super::flow::*;
use super::package::PackageWriter;

const NAMES: &str = concat!(
    r#" xmlns:ha="http://www.hancom.co.kr/hwpml/2011/app" xmlns:hp="http://www.hancom.co.kr/hwpml/2011/paragraph""#,
    r#" xmlns:hp10="http://www.hancom.co.kr/hwpml/2016/paragraph" xmlns:hs="http://www.hancom.co.kr/hwpml/2011/section""#,
    r#" xmlns:hc="http://www.hancom.co.kr/hwpml/2011/core" xmlns:hh="http://www.hancom.co.kr/hwpml/2011/head""#,
    r#" xmlns:hhs="http://www.hancom.co.kr/hwpml/2011/history" xmlns:hm="http://www.hancom.co.kr/hwpml/2011/master-page""#,
    r#" xmlns:hpf="http://www.hancom.co.kr/schema/2011/hpf" xmlns:dc="http://purl.org/dc/elements/1.1/""#,
    r#" xmlns:opf="http://www.idpf.org/2007/opf/" xmlns:ooxmlchart="http://www.hancom.co.kr/hwpml/2016/ooxmlchart""#,
    r#" xmlns:hwpunitchar="http://www.hancom.co.kr/hwpml/2016/HwpUnitChar" xmlns:epub="http://www.idpf.org/2007/ops""#,
    r#" xmlns:config="urn:oasis:names:tc:opendocument:xmlns:config:1.0""#,
);
const DECLARATION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes" ?>"#;
const SUB_LIST: &str = r#"linkListIDRef="0" linkListNextIDRef="0" textWidth="0" textHeight="0" hasTextRef="0" hasNumRef="0""#;

#[derive(Clone, PartialEq)]
struct ParagraphKey {
    look: ParagraphLook,
    /// OUTLINE, NUMBER or BULLET, the list's id and the level.
    head: Option<(&'static str, usize, u8)>,
}

#[derive(Default)]
struct Writer<'a> {
    lists: &'a [ListDefinition],
    images: &'a [FlowImage],
    fonts: Vec<String>,
    borders: Vec<([Edge; 4], Option<u32>)>,
    letters: Vec<TextLook>,
    paragraphs: Vec<ParagraphKey>,
    tabs: Vec<Vec<TabStop>>,
    styles: Vec<(String, usize, usize, Option<u8>)>,
    next_id: u32,
    notes: [u32; 2],
    page: PageSetup,
    depth: usize,
    /// Which list the outline levels follow.
    outline: Option<usize>,
    open_links: Vec<u32>,
    /// The memos begun so far: their numbers in the flow and their fields' ids.
    memos: Vec<(u32, u32)>,
    in_memo: bool,
}

pub fn write(flow: &Flow) -> Option<Vec<u8>> {
    let mut writer = Writer { lists: &flow.lists, images: &flow.images, next_id: 1000, notes: [0, 0], ..Writer::default() };
    writer.border([Edge::default(); 4], None);
    writer.tabs.push(Vec::new());
    flow.each_paragraph(&mut |paragraph| {
        if let (None, Some(_), Some(mark)) = (writer.outline, paragraph.outline, &paragraph.list) {
            writer.outline = Some(mark.list);
        }
    });
    let base = flow.sections.iter().flat_map(|section| &section.blocks).find_map(|block| match block {
        Block::Paragraph(paragraph) if paragraph.outline.is_none() && !paragraph.is_empty() => Some(paragraph.look.clone()),
        _ => None,
    }).unwrap_or_default();
    let plain = TextLook { bold: false, italic: false, underline: Underline::None, color: 0, shade: None, ..base };
    let (letter, paragraph) = (writer.letter(&plain), writer.shape(&ParagraphLook::default(), None));
    writer.styles.push(("바탕글".into(), paragraph, letter, None));

    let empty = [FlowSection { blocks: vec![Block::Paragraph(FlowParagraph::default())], ..FlowSection::default() }];
    let sections = if flow.sections.is_empty() { &empty[..] } else { &flow.sections[..] };
    let bodies: Vec<String> = sections.iter().map(|section| writer.section(section)).collect();
    let head = writer.head(bodies.len());

    let mut package = PackageWriter::new(Some("application/hwp+zip"));
    package.add("version.xml", format!(
        r#"{DECLARATION}<hv:HCFVersion xmlns:hv="http://www.hancom.co.kr/hwpml/2011/version" tagetApplication="WORDPROCESSOR" major="5" minor="1" micro="0" buildNumber="1" os="1" xmlVersion="1.5" application="Jueony" appVersion="1, 0, 0, 0 WIN32LEWindows_10"/>"#
    ).as_bytes());
    package.add("Contents/header.xml", head.as_bytes());
    let mut items = String::from(r#"<opf:item id="header" href="Contents/header.xml" media-type="application/xml"/>"#);
    let mut spine = String::from(r#"<opf:itemref idref="header" linear="yes"/>"#);
    for (index, body) in bodies.iter().enumerate() {
        package.add(&format!("Contents/section{index}.xml"), body.as_bytes());
        let _ = write!(items, r#"<opf:item id="section{index}" href="Contents/section{index}.xml" media-type="application/xml"/>"#);
        let _ = write!(spine, r#"<opf:itemref idref="section{index}" linear="yes"/>"#);
    }
    for (index, image) in flow.images.iter().enumerate() {
        let path = format!("BinData/image{}.{}", index + 1, image.extension);
        package.add_picture(&path, &image.data);
        let _ = write!(items, r#"<opf:item id="image{}" href="{path}" media-type="{}" isEmbeded="1"/>"#, index + 1, media_type(&image.extension));
    }
    items.push_str(r#"<opf:item id="settings" href="settings.xml" media-type="application/xml"/>"#);
    package.add("settings.xml", format!(
        r#"{DECLARATION}<ha:HWPApplicationSetting xmlns:ha="http://www.hancom.co.kr/hwpml/2011/app" xmlns:config="urn:oasis:names:tc:opendocument:xmlns:config:1.0"><ha:CaretPosition listIDRef="0" paraIDRef="0" pos="0"/></ha:HWPApplicationSetting>"#
    ).as_bytes());
    let mut preview = String::new();
    for block in sections.iter().flat_map(|section| &section.blocks) {
        if let Block::Paragraph(paragraph) = block {
            preview.push_str(&paragraph.text());
            preview.push_str("\r\n");
        }
        if preview.len() > 2000 {
            break;
        }
    }
    package.add("Preview/PrvText.txt", preview.as_bytes());
    package.add("Contents/content.hpf", format!(
        r#"{DECLARATION}<opf:package{NAMES} version="" unique-identifier="" id=""><opf:metadata><opf:title>{}</opf:title><opf:language>ko</opf:language><opf:meta name="creator" content="text"/><opf:meta name="subject" content="text"/><opf:meta name="description" content="text"/><opf:meta name="CreatedDate" content="text"/><opf:meta name="ModifiedDate" content="text"/><opf:meta name="date" content="text"/><opf:meta name="keyword" content="text"/></opf:metadata><opf:manifest>{items}</opf:manifest><opf:spine>{spine}</opf:spine></opf:package>"#,
        escape(&flow.title),
    ).as_bytes());
    package.add("META-INF/container.xml", format!(
        r#"{DECLARATION}<ocf:container xmlns:ocf="urn:oasis:names:tc:opendocument:xmlns:container" xmlns:hpf="http://www.hancom.co.kr/schema/2011/hpf"><ocf:rootfiles><ocf:rootfile full-path="Contents/content.hpf" media-type="application/hwpml-package+xml"/><ocf:rootfile full-path="Preview/PrvText.txt" media-type="text/plain"/></ocf:rootfiles></ocf:container>"#
    ).as_bytes());
    package.add("META-INF/manifest.xml", format!(
        r#"{DECLARATION}<odf:manifest xmlns:odf="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"/>"#
    ).as_bytes());
    package.finish()
}

pub fn media_type(extension: &str) -> &'static str {
    match extension {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "wmf" => "image/x-wmf",
        "emf" => "image/x-emf",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

fn place<T: PartialEq>(list: &mut Vec<T>, item: T) -> usize {
    match list.iter().position(|known| *known == item) {
        Some(index) => index,
        None => {
            list.push(item);
            list.len() - 1
        }
    }
}

fn hwpx_color(color: Option<u32>) -> String {
    color.map_or_else(|| "none".to_owned(), |color| format!("#{}", hex_color(color)))
}

impl Writer<'_> {
    fn id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    fn font(&mut self, name: &str) -> usize {
        let name = if name.trim().is_empty() { "함초롬바탕" } else { name.trim() };
        place(&mut self.fonts, name.to_owned())
    }

    /// The border's id, from 1 as HWPX counts them.
    fn border(&mut self, edges: [Edge; 4], fill: Option<u32>) -> usize {
        place(&mut self.borders, (edges, fill)) + 1
    }

    fn letter(&mut self, look: &TextLook) -> usize {
        place(&mut self.letters, look.clone())
    }

    fn shape(&mut self, look: &ParagraphLook, head: Option<(&'static str, usize, u8)>) -> usize {
        place(&mut self.paragraphs, ParagraphKey { look: look.clone(), head })
    }

    fn paragraph_shape(&mut self, paragraph: &FlowParagraph) -> usize {
        let head = match (&paragraph.list, paragraph.outline) {
            (Some(mark), Some(level)) if self.outline == Some(mark.list) => Some(("OUTLINE", 0, level)),
            (Some(mark), _) => {
                let bullet = self.lists.get(mark.list).and_then(|list| list.level(mark.level)).is_some_and(|level| level.bullet.is_some());
                Some(if bullet { ("BULLET", self.bullet_id(mark.list, mark.level), 0) } else { ("NUMBER", mark.list + 1, mark.level) })
            }
            (None, Some(level)) if self.outline.is_none() => Some(("OUTLINE", 0, level)),
            _ => None,
        };
        self.shape(&paragraph.style, head)
    }

    /// Bullets are one list each in HWPX: list and level together make the id.
    fn bullet_id(&self, list: usize, level: u8) -> usize {
        let before: usize = self.lists[..list].iter().map(|list| list.levels.len().max(1)).sum();
        before + usize::from(level).min(self.lists[list].levels.len().saturating_sub(1)) + 1
    }

    fn style(&mut self, paragraph: &FlowParagraph, shape: usize) -> usize {
        let name = paragraph.style_name.trim();
        let name = match (name, paragraph.outline) {
            ("", Some(level)) => format!("개요 {}", level + 1),
            ("", None) => return 0,
            (name, _) => name.to_owned(),
        };
        if let Some(index) = self.styles.iter().position(|(known, ..)| *known == name) {
            return index;
        }
        if self.styles.len() >= 200 {
            return 0;
        }
        let letter = self.letter(&paragraph.look);
        self.styles.push((name, shape, letter, paragraph.outline));
        self.styles.len() - 1
    }

    fn section(&mut self, section: &FlowSection) -> String {
        self.page = section.page.clone();
        let page = &section.page;
        let (narrow, long) = (page.width.min(page.height), page.width.max(page.height));
        let (top, bottom) = (page.header.clamp(0, page.top.max(0)), page.footer.clamp(0, page.bottom.max(0)));
        let mut setup = String::new();
        let _ = write!(setup,
            r#"<hp:secPr id="" textDirection="HORIZONTAL" spaceColumns="1134" tabStop="8000" tabStopVal="4000" tabStopUnit="HWPUNIT" outlineShapeIDRef="{}" memoShapeIDRef="0" textVerticalWidthHead="0" masterPageCnt="0"><hp:grid lineGrid="0" charGrid="0" wonggojiFormat="0"/><hp:startNum pageStartsOn="BOTH" page="{}" pic="0" tbl="0" equation="0"/><hp:visibility hideFirstHeader="0" hideFirstFooter="0" hideFirstMasterPage="0" border="SHOW_ALL" fill="SHOW_ALL" hideFirstPageNum="0" hideFirstEmptyLine="0" showLineNumber="0"/><hp:lineNumberShape restartType="0" countBy="0" distance="0" startNumber="0"/><hp:pagePr landscape="{}" width="{narrow}" height="{long}" gutterType="LEFT_ONLY"><hp:margin header="{}" footer="{}" gutter="0" left="{}" right="{}" top="{top}" bottom="{bottom}"/></hp:pagePr>"#,
            self.outline.unwrap_or(self.lists.len()) + 1, section.first_page_number.unwrap_or(0),
            if page.landscape() { "NARROWLY" } else { "WIDELY" },
            (page.top - top).max(0), (page.bottom - bottom).max(0), page.left.max(0), page.right.max(0),
        );
        setup.push_str(concat!(
            r##"<hp:footNotePr><hp:autoNumFormat type="DIGIT" userChar="" prefixChar="" suffixChar=")" supscript="0"/><hp:noteLine length="-1" type="SOLID" width="0.12 mm" color="#000000"/><hp:noteSpacing betweenNotes="283" belowLine="567" aboveLine="850"/><hp:numbering type="CONTINUOUS" newNum="1"/><hp:placement place="EACH_COLUMN" beneathText="0"/></hp:footNotePr>"##,
            r##"<hp:endNotePr><hp:autoNumFormat type="DIGIT" userChar="" prefixChar="" suffixChar=")" supscript="0"/><hp:noteLine length="14692344" type="SOLID" width="0.12 mm" color="#000000"/><hp:noteSpacing betweenNotes="0" belowLine="567" aboveLine="850"/><hp:numbering type="CONTINUOUS" newNum="1"/><hp:placement place="END_OF_DOCUMENT" beneathText="0"/></hp:endNotePr>"##,
        ));
        for kind in ["BOTH", "EVEN", "ODD"] {
            let _ = write!(setup, r#"<hp:pageBorderFill type="{kind}" borderFillIDRef="1" textBorder="PAPER" headerInside="0" footerInside="0" fillArea="PAPER"><hp:offset left="1417" right="1417" top="1417" bottom="1417"/></hp:pageBorderFill>"#);
        }
        let _ = write!(setup,
            r#"</hp:secPr><hp:ctrl><hp:colPr id="" type="NEWSPAPER" layout="LEFT" colCount="{}" sameSz="1" sameGap="{}"/></hp:ctrl>"#,
            page.columns.max(1), page.column_gap.max(0),
        );
        for (tag, list) in [("header", &section.headers), ("footer", &section.footers)] {
            for (kind, blocks) in list {
                let kind = match kind { PageKind::Both => "BOTH", PageKind::Even => "EVEN", PageKind::Odd => "ODD" };
                let height = if tag == "header" { page.top - top } else { page.bottom - bottom };
                let align = if tag == "header" { "TOP" } else { "BOTTOM" };
                let id = self.id();
                let inside = self.blocks(blocks, None);
                let _ = write!(setup,
                    r#"<hp:ctrl><hp:{tag} id="{id}" applyPageType="{kind}"><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="{align}" linkListIDRef="0" linkListNextIDRef="0" textWidth="{}" textHeight="{}" hasTextRef="0" hasNumRef="0">{inside}</hp:subList></hp:{tag}></hp:ctrl>"#,
                    page.text_width(), height.max(0),
                );
            }
        }
        let body = self.blocks(&section.blocks, Some(setup));
        format!("{DECLARATION}<hs:sec{NAMES}>{body}</hs:sec>")
    }

    /// The paragraphs of `blocks`; `setup` goes into the first one, before its text.
    fn blocks(&mut self, blocks: &[Block], mut setup: Option<String>) -> String {
        let mut out = String::new();
        self.depth += 1;
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => self.paragraph(&mut out, paragraph, setup.take()),
                Block::Table(table) => self.table_paragraph(&mut out, table, setup.take()),
            }
        }
        // Every text area has a paragraph, and one after a closing table can be typed in.
        if blocks.is_empty() || (self.depth == 1 && matches!(blocks.last(), Some(Block::Table(_)))) {
            self.paragraph(&mut out, &FlowParagraph::default(), setup.take());
        }
        self.depth -= 1;
        out
    }

    fn open(&mut self, out: &mut String, shape: usize, style: usize, page_break: bool, column_break: bool) {
        let id = self.id();
        let _ = write!(out,
            r#"<hp:p id="{id}" paraPrIDRef="{shape}" styleIDRef="{style}" pageBreak="{}" columnBreak="{}" merged="0">"#,
            u8::from(page_break), u8::from(column_break),
        );
    }

    fn paragraph(&mut self, out: &mut String, paragraph: &FlowParagraph, setup: Option<String>) {
        let shape = self.paragraph_shape(paragraph);
        let style = self.style(paragraph, shape);
        let look = self.letter(&paragraph.look);
        self.open(out, shape, style, paragraph.page_break && setup.is_none(), paragraph.column_break);
        if let Some(setup) = setup {
            let _ = write!(out, r#"<hp:run charPrIDRef="{look}">{setup}</hp:run>"#);
        }
        self.inlines(out, &paragraph.inlines, look);
        out.push_str("</hp:p>");
    }

    fn inlines(&mut self, out: &mut String, inlines: &[Inline], look: usize) {
        let mut open: Option<usize> = None;
        let mut in_text = false;
        let mut links = Vec::new();
        // Moves to a run of letters `wanted`, inside or outside its text element.
        let move_to = |out: &mut String, open: &mut Option<usize>, in_text: &mut bool, wanted: usize, text: bool| {
            if *open != Some(wanted) {
                if *in_text {
                    out.push_str("</hp:t>");
                    *in_text = false;
                }
                if open.is_some() {
                    out.push_str("</hp:run>");
                }
                let _ = write!(out, r#"<hp:run charPrIDRef="{wanted}">"#);
                *open = Some(wanted);
            }
            if text != *in_text {
                out.push_str(if text { "<hp:t>" } else { "</hp:t>" });
                *in_text = text;
            }
        };
        for inline in inlines {
            match inline {
                Inline::Text(text, letters) => {
                    let wanted = self.letter(letters);
                    move_to(out, &mut open, &mut in_text, wanted, true);
                    for letter in text.chars() {
                        match letter {
                            '\t' => out.push_str(r#"<hp:tab width="0" leader="0" type="1"/>"#),
                            '\n' => out.push_str("<hp:lineBreak/>"),
                            '\u{A0}' => out.push_str("<hp:nbSpace/>"),
                            letter => out.push_str(&escape(letter.encode_utf8(&mut [0; 4]))),
                        }
                    }
                }
                Inline::Tab(letters) => {
                    let wanted = self.letter(letters);
                    move_to(out, &mut open, &mut in_text, wanted, true);
                    out.push_str(r#"<hp:tab width="0" leader="0" type="1"/>"#);
                }
                Inline::LineBreak(letters) => {
                    let wanted = self.letter(letters);
                    move_to(out, &mut open, &mut in_text, wanted, true);
                    out.push_str("<hp:lineBreak/>");
                }
                Inline::Picture(picture) => {
                    let wanted = open.unwrap_or(look);
                    move_to(out, &mut open, &mut in_text, wanted, false);
                    self.picture(out, picture);
                }
                Inline::LinkStart(target) => {
                    let wanted = open.unwrap_or(look);
                    move_to(out, &mut open, &mut in_text, wanted, false);
                    let id = self.id();
                    links.push(id);
                    let (command, kind) = link_command(target);
                    let _ = write!(out,
                        r#"<hp:ctrl><hp:fieldBegin id="{id}" type="HYPERLINK" name="" editable="0" dirty="0" zorder="-1" fieldid="{id}"><hp:parameters cnt="6" name=""><hp:integerParam name="Prop">0</hp:integerParam><hp:stringParam name="Command">{}</hp:stringParam><hp:stringParam name="Path">{}</hp:stringParam><hp:stringParam name="Category">{kind}</hp:stringParam><hp:stringParam name="TargetType">HWPHYPERLINK_TARGET_BOOKMARK</hp:stringParam><hp:stringParam name="DocOpenType">HWPHYPERLINK_JUMP_CURRENTTAB</hp:stringParam></hp:parameters></hp:fieldBegin></hp:ctrl>"#,
                        escape(&command), escape(target),
                    );
                }
                Inline::LinkEnd => {
                    if let Some(id) = links.pop() {
                        let wanted = open.unwrap_or(look);
                        move_to(out, &mut open, &mut in_text, wanted, false);
                        let _ = write!(out, r#"<hp:ctrl><hp:fieldEnd beginIDRef="{id}" fieldid="{id}"/></hp:ctrl>"#);
                    }
                }
                Inline::Note { end, blocks, look: letters } => {
                    let wanted = self.letter(letters);
                    move_to(out, &mut open, &mut in_text, wanted, false);
                    self.note(out, *end, blocks);
                }
                Inline::PageNumber(letters) | Inline::PageCount(letters) => {
                    let wanted = self.letter(letters);
                    move_to(out, &mut open, &mut in_text, wanted, false);
                    let kind = if matches!(inline, Inline::PageNumber(_)) { "PAGE" } else { "TOTAL_PAGE" };
                    let _ = write!(out, r#"<hp:ctrl><hp:autoNum num="1" numType="{kind}"><hp:autoNumFormat type="DIGIT" userChar="" prefixChar="" suffixChar="" supscript="0"/></hp:autoNum></hp:ctrl>"#);
                }
                Inline::Bookmark(name) => {
                    let wanted = open.unwrap_or(look);
                    move_to(out, &mut open, &mut in_text, wanted, false);
                    let _ = write!(out, r#"<hp:ctrl><hp:bookmark name="{}"/></hp:ctrl>"#, escape(name));
                }
                Inline::MemoStart(memo) if !self.in_memo => {
                    let wanted = open.unwrap_or(look);
                    move_to(out, &mut open, &mut in_text, wanted, false);
                    self.memo(out, memo);
                }
                Inline::MemoStart(_) => {}
                Inline::MemoEnd(number) => {
                    if let Some(at) = self.memos.iter().position(|(known, _)| known == number) {
                        let (_, id) = self.memos.remove(at);
                        let wanted = open.unwrap_or(look);
                        move_to(out, &mut open, &mut in_text, wanted, false);
                        let _ = write!(out, r#"<hp:ctrl><hp:fieldEnd beginIDRef="{id}" fieldid="{MEMO_FIELD}"/></hp:ctrl>"#);
                    }
                }
            }
        }
        let wanted = open.unwrap_or(look);
        while let Some(id) = links.pop() {
            move_to(out, &mut open, &mut in_text, wanted, false);
            let _ = write!(out, r#"<hp:ctrl><hp:fieldEnd beginIDRef="{id}" fieldid="{id}"/></hp:ctrl>"#);
        }
        if open.is_none() {
            let _ = write!(out, r#"<hp:run charPrIDRef="{look}"><hp:t></hp:t></hp:run>"#);
            return;
        }
        out.push_str(if in_text { "</hp:t></hp:run>" } else { "</hp:run>" });
    }

    /// The start of a memo's field, which holds the memo.
    fn memo(&mut self, out: &mut String, memo: &FlowMemo) {
        let id = self.id();
        self.memos.push((memo.id, id));
        self.in_memo = true;
        let inside = self.blocks(&memo.blocks, None);
        self.in_memo = false;
        let author: String = memo.author.chars().filter(|letter| !letter.is_control() && !matches!(letter, '/' | '\\' | ';')).take(128).collect();
        let author = escape(&author);
        let number = memo.id;
        let time = file_time(&memo.date);
        let (low, high) = time.map_or((0, 0), |time| (time & 0xFFFF_FFFF, time >> 32));
        let created = if time.is_some() { format!(r#"<hp:stringParam name="CreateDateTime">{}</hp:stringParam>"#, escape(&memo.date)) } else { String::new() };
        let _ = write!(out,
            r#"<hp:ctrl><hp:fieldBegin id="{id}" type="MEMO" name="" editable="1" dirty="1" zorder="-1" fieldid="{MEMO_FIELD}"><hp:parameters cnt="{}" name=""><hp:integerParam name="Prop">0</hp:integerParam><hp:stringParam name="Command">MEMO/65535/{number}/{low}/{high}/{author}/\;;</hp:stringParam><hp:stringParam name="ID">memo{number}</hp:stringParam><hp:integerParam name="Number">{number}</hp:integerParam><hp:stringParam name="Author">{author}</hp:stringParam><hp:stringParam name="MemoShapeIDRef">65535</hp:stringParam>{created}</hp:parameters><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" {SUB_LIST}>{inside}</hp:subList></hp:fieldBegin></hp:ctrl>"#,
            6 + usize::from(time.is_some()),
        );
    }

    fn note(&mut self, out: &mut String, end: bool, blocks: &[Block]) {
        self.notes[usize::from(end)] += 1;
        let number = self.notes[usize::from(end)];
        let (tag, kind) = if end { ("endNote", "ENDNOTE") } else { ("footNote", "FOOTNOTE") };
        let id = self.id();
        let mark = format!(
            r#"<hp:ctrl><hp:autoNum num="{number}" numType="{kind}"><hp:autoNumFormat type="DIGIT" userChar="" prefixChar="" suffixChar=")" supscript="0"/></hp:autoNum></hp:ctrl>"#
        );
        let mut inside = String::new();
        let mut setup = Some(mark);
        self.depth += 1;
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => {
                    let mut paragraph = paragraph.clone();
                    // The number and the text are a space apart, as Hangul writes them.
                    if setup.is_some() && !paragraph.text().starts_with(' ') {
                        paragraph.inlines.insert(0, Inline::Text(" ".into(), paragraph.look.clone()));
                    }
                    paragraph.list = None;
                    self.paragraph(&mut inside, &paragraph, setup.take());
                }
                Block::Table(table) => self.table_paragraph(&mut inside, table, setup.take()),
            }
        }
        if setup.is_some() {
            self.paragraph(&mut inside, &FlowParagraph { look: TextLook { size: 900, ..TextLook::default() }, ..FlowParagraph::default() }, setup);
        }
        self.depth -= 1;
        let _ = write!(out,
            r#"<hp:ctrl><hp:{tag} number="{number}" suffixChar="41" instId="{id}"><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" {SUB_LIST}>{inside}</hp:subList></hp:{tag}></hp:ctrl>"#
        );
    }

    fn picture(&mut self, out: &mut String, picture: &FlowPicture) {
        let Some(image) = self.images.get(picture.image) else { return };
        let (id, instance) = (self.id(), self.id());
        let (width, height) = (picture.width.max(100), picture.height.max(100));
        let pixels = image_size(&image.data).unwrap_or(((width / 75).max(1) as u32, (height / 75).max(1) as u32));
        let whole = (i64::from(pixels.0.clamp(1, 1_000_000)) * 75, i64::from(pixels.1.clamp(1, 1_000_000)) * 75);
        let [left, right, top, bottom] = picture.crop.map(i64::from);
        let wrap = match picture.place.map(|place| place.wrap) {
            Some(Wrap::Square) => "SQUARE",
            Some(Wrap::Behind) => "BEHIND_TEXT",
            Some(Wrap::InFront) => "IN_FRONT_OF_TEXT",
            _ => "TOP_AND_BOTTOM",
        };
        let _ = write!(out,
            r#"<hp:pic id="{id}" zOrder="{}" numberingType="PICTURE" textWrap="{wrap}" textFlow="BOTH_SIDES" lock="0" dropcapstyle="None" href="{}" groupLevel="0" instid="{instance}" reverse="0"><hp:offset x="0" y="0"/><hp:orgSz width="{width}" height="{height}"/><hp:curSz width="{width}" height="{height}"/><hp:flip horizontal="0" vertical="0"/><hp:rotationInfo angle="0" centerX="{}" centerY="{}" rotateimage="1"/><hp:renderingInfo><hc:transMatrix e1="1" e2="0" e3="0" e4="0" e5="1" e6="0"/><hc:scaMatrix e1="1" e2="0" e3="0" e4="0" e5="1" e6="0"/><hc:rotMatrix e1="1" e2="0" e3="0" e4="0" e5="1" e6="0"/></hp:renderingInfo>"#,
            id % 10_000, picture.link.as_deref().map(|target| escape(&link_command(target).0)).unwrap_or_default(), width / 2, height / 2,
        );
        let _ = write!(out,
            r#"<hp:imgRect><hc:pt0 x="0" y="0"/><hc:pt1 x="{width}" y="0"/><hc:pt2 x="{width}" y="{height}"/><hc:pt3 x="0" y="{height}"/></hp:imgRect><hp:imgClip left="{}" right="{}" top="{}" bottom="{}"/><hp:inMargin left="0" right="0" top="0" bottom="0"/><hp:imgDim dimwidth="{}" dimheight="{}"/><hc:img binaryItemIDRef="image{}" bright="0" contrast="0" effect="REAL_PIC" alpha="0"/><hp:effects/><hp:sz width="{width}" widthRelTo="ABSOLUTE" height="{height}" heightRelTo="ABSOLUTE" protect="0"/>"#,
            whole.0 * left / 1000, whole.0 * (1000 - right) / 1000, whole.1 * top / 1000, whole.1 * (1000 - bottom) / 1000,
            whole.0, whole.1, picture.image + 1,
        );
        match picture.place {
            Some(place) => {
                let (vertical, horizontal) = if place.from_paper { ("PAPER", "PAPER") } else { ("PARA", "COLUMN") };
                let _ = write!(out,
                    r#"<hp:pos treatAsChar="0" affectLSpacing="0" flowWithText="{}" allowOverlap="{}" holdAnchorAndSO="0" vertRelTo="{vertical}" horzRelTo="{horizontal}" vertAlign="TOP" horzAlign="LEFT" vertOffset="{}" horzOffset="{}"/>"#,
                    u8::from(!place.from_paper), u8::from(matches!(place.wrap, Wrap::Behind | Wrap::InFront)), place.y.max(0), place.x.max(0),
                );
            }
            None => out.push_str(r#"<hp:pos treatAsChar="1" affectLSpacing="0" flowWithText="1" allowOverlap="0" holdAnchorAndSO="0" vertRelTo="PARA" horzRelTo="PARA" vertAlign="TOP" horzAlign="LEFT" vertOffset="0" horzOffset="0"/>"#),
        }
        out.push_str(r#"<hp:outMargin left="0" right="0" top="0" bottom="0"/>"#);
        if !picture.description.is_empty() {
            let _ = write!(out, "<hp:shapeComment>{}</hp:shapeComment>", escape(&picture.description));
        }
        out.push_str("</hp:pic>");
    }

    fn table_paragraph(&mut self, out: &mut String, table: &FlowTable, setup: Option<String>) {
        let align = if table.align == Align::Justify { Align::Left } else { table.align };
        let shape = self.shape(&ParagraphLook { align, ..ParagraphLook::default() }, None);
        let letter = self.letter(&TextLook::default());
        self.open(out, shape, 0, false, false);
        if let Some(setup) = setup {
            let _ = write!(out, r#"<hp:run charPrIDRef="{letter}">{setup}</hp:run>"#);
        }
        let _ = write!(out, r#"<hp:run charPrIDRef="{letter}">"#);
        self.table(out, table, align);
        out.push_str("<hp:t></hp:t></hp:run></hp:p>");
    }

    fn table(&mut self, out: &mut String, table: &FlowTable, align: Align) {
        let mut table = table.clone();
        table.columns.iter_mut().for_each(|width| *width = (*width).max(200));
        if table.columns.is_empty() {
            table.columns.push(self.page.column_width());
        }
        table.rows = table.rows.max(1);
        table.fill_gaps();
        let heights: Vec<i32> = (0..table.rows).map(|row| estimated_height(&table, row)).collect();
        let height: i32 = heights.iter().sum();
        // A table kept in its line cannot go on to the next page, so a tall one stands on its own.
        let body = (self.page.height - self.page.top - self.page.bottom).max(7200);
        let in_line = self.depth > 1 || height < body / 3;
        let (id, frame) = (self.id(), self.border([Edge::solid(12, 0); 4], None));
        let width = table.width();
        let _ = write!(out,
            r#"<hp:tbl id="{id}" zOrder="{}" numberingType="TABLE" textWrap="TOP_AND_BOTTOM" textFlow="BOTH_SIDES" lock="0" dropcapstyle="None" pageBreak="CELL" repeatHeader="{}" rowCnt="{}" colCnt="{}" cellSpacing="0" borderFillIDRef="{frame}" noAdjust="0"><hp:sz width="{width}" widthRelTo="ABSOLUTE" height="{height}" heightRelTo="ABSOLUTE" protect="0"/>"#,
            id % 10_000, u8::from(table.repeat_header), table.rows, table.columns.len(),
        );
        let horizontal = match align { Align::Center => "CENTER", Align::Right => "RIGHT", _ => "LEFT" };
        if in_line {
            out.push_str(r#"<hp:pos treatAsChar="1" affectLSpacing="0" flowWithText="1" allowOverlap="0" holdAnchorAndSO="0" vertRelTo="PARA" horzRelTo="PARA" vertAlign="TOP" horzAlign="LEFT" vertOffset="0" horzOffset="0"/>"#);
        } else {
            let _ = write!(out, r#"<hp:pos treatAsChar="0" affectLSpacing="0" flowWithText="1" allowOverlap="0" holdAnchorAndSO="0" vertRelTo="PARA" horzRelTo="COLUMN" vertAlign="TOP" horzAlign="{horizontal}" vertOffset="0" horzOffset="0"/>"#);
        }
        out.push_str(r#"<hp:outMargin left="140" right="140" top="140" bottom="140"/>"#);
        if !table.caption.is_empty() {
            let inside = self.blocks(&table.caption, None);
            let _ = write!(out,
                r#"<hp:caption side="{}" fullSz="0" width="8504" gap="850" lastWidth="{width}"><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="TOP" {SUB_LIST}>{inside}</hp:subList></hp:caption>"#,
                if table.caption_above { "TOP" } else { "BOTTOM" },
            );
        }
        out.push_str(r#"<hp:inMargin left="510" right="510" top="141" bottom="141"/>"#);
        for row in 0..table.rows {
            out.push_str("<hp:tr>");
            for cell in table.row_cells(row) {
                let border = self.border(cell.borders, cell.fill);
                let vertical = match cell.vertical { CellAlign::Top => "TOP", CellAlign::Center => "CENTER", CellAlign::Bottom => "BOTTOM" };
                let inside = self.blocks(&cell.blocks, None);
                let end = usize::from(row).saturating_add(usize::from(cell.row_span.max(1))).min(heights.len());
                let _ = write!(out,
                    r#"<hp:tc name="" header="{}" hasMargin="1" protect="0" editable="0" dirty="0" borderFillIDRef="{border}"><hp:subList id="" textDirection="HORIZONTAL" lineWrap="BREAK" vertAlign="{vertical}" {SUB_LIST}>{inside}</hp:subList><hp:cellAddr colAddr="{}" rowAddr="{row}"/><hp:cellSpan colSpan="{}" rowSpan="{}"/><hp:cellSz width="{}" height="{}"/><hp:cellMargin left="{}" right="{}" top="{}" bottom="{}"/></hp:tc>"#,
                    u8::from(cell.header), cell.column, cell.column_span.max(1), cell.row_span.max(1), table.cell_width(cell),
                    heights[usize::from(row)..end].iter().sum::<i32>().max(cell.height),
                    cell.margins[0].max(0), cell.margins[1].max(0), cell.margins[2].max(0), cell.margins[3].max(0),
                );
            }
            out.push_str("</hp:tr>");
        }
        out.push_str("</hp:tbl>");
    }

    fn head(&mut self, sections: usize) -> String {
        let mut out = String::new();
        let looks = self.letters.clone();
        let fonts: Vec<(usize, usize)> = looks.iter().map(|look| (self.font(&look.font), self.font(&look.latin_font))).collect();
        let boxed: Vec<usize> = self.paragraphs.clone().iter().map(|key| self.border(key.look.borders, key.look.fill)).collect();
        let tabs: Vec<usize> = self.paragraphs.iter().map(|key| place(&mut self.tabs, key.look.tabs.clone())).collect();
        let _ = write!(out, r#"{DECLARATION}<hh:head{NAMES} version="1.4" secCnt="{sections}"><hh:beginNum page="1" footnote="1" endnote="1" pic="1" tbl="1" equation="1"/><hh:refList><hh:fontfaces itemCnt="7">"#);
        for language in ["HANGUL", "LATIN", "HANJA", "JAPANESE", "OTHER", "SYMBOL", "USER"] {
            let _ = write!(out, r#"<hh:fontface lang="{language}" fontCnt="{}">"#, self.fonts.len());
            for (index, font) in self.fonts.iter().enumerate() {
                let _ = write!(out, r#"<hh:font id="{index}" face="{}" type="TTF" isEmbedded="0"/>"#, escape(font));
            }
            out.push_str("</hh:fontface>");
        }
        let _ = write!(out, r#"</hh:fontfaces><hh:borderFills itemCnt="{}">"#, self.borders.len());
        for (index, (edges, fill)) in self.borders.iter().enumerate() {
            let _ = write!(out, r#"<hh:borderFill id="{}" threeD="0" shadow="0" centerLine="NONE" breakCellSeparateLine="0"><hh:slash type="NONE" Crooked="0" isCounter="0"/><hh:backSlash type="NONE" Crooked="0" isCounter="0"/>"#, index + 1);
            for (name, edge) in ["leftBorder", "rightBorder", "topBorder", "bottomBorder"].into_iter().zip(edges) {
                let kind = match edge.kind {
                    EdgeKind::None => "NONE", EdgeKind::Solid => "SOLID", EdgeKind::Dash => "DASH", EdgeKind::Dot => "DOT", EdgeKind::Double => "DOUBLE_SLIM",
                };
                let _ = write!(out, r##"<hh:{name} type="{kind}" width="{}" color="#{}"/>"##, border_width(edge), hex_color(edge.color));
            }
            out.push_str(r##"<hh:diagonal type="SOLID" width="0.1 mm" color="#000000"/>"##);
            if let Some(fill) = fill {
                let _ = write!(out, r##"<hc:fillBrush><hc:winBrush faceColor="#{}" hatchColor="#000000" alpha="0"/></hc:fillBrush>"##, hex_color(*fill));
            }
            out.push_str("</hh:borderFill>");
        }
        let _ = write!(out, r#"</hh:borderFills><hh:charProperties itemCnt="{}">"#, looks.len());
        for (index, (look, (hangul, latin))) in looks.iter().zip(&fonts).enumerate() {
            letters(&mut out, index, look, *hangul, *latin);
        }
        let _ = write!(out, r#"</hh:charProperties><hh:tabProperties itemCnt="{}">"#, self.tabs.len());
        for (index, stops) in self.tabs.iter().enumerate() {
            let _ = write!(out, r#"<hh:tabPr id="{index}" autoTabLeft="0" autoTabRight="0">"#);
            for stop in stops {
                let kind = match stop.kind { TabKind::Left => "LEFT", TabKind::Right => "RIGHT", TabKind::Center => "CENTER", TabKind::Decimal => "DECIMAL" };
                let leader = if stop.dotted { "DOT" } else { "NONE" };
                let _ = write!(out,
                    r#"<hp:switch><hp:case hp:required-namespace="http://www.hancom.co.kr/hwpml/2016/HwpUnitChar"><hh:tabItem pos="{}" type="{kind}" leader="{leader}" unit="HWPUNIT"/></hp:case><hp:default><hh:tabItem pos="{}" type="{kind}" leader="{leader}"/></hp:default></hp:switch>"#,
                    stop.position, stop.position * 2,
                );
            }
            out.push_str("</hh:tabPr>");
        }
        out.push_str("</hh:tabProperties>");
        self.lists_head(&mut out);
        let _ = write!(out, r#"<hh:paraProperties itemCnt="{}">"#, self.paragraphs.len());
        for (index, key) in self.paragraphs.iter().enumerate() {
            paragraph_property(&mut out, index, key, tabs[index], boxed[index]);
        }
        let _ = write!(out, r#"</hh:paraProperties><hh:styles itemCnt="{}">"#, self.styles.len());
        for (index, (name, paragraph, letter, outline)) in self.styles.iter().enumerate() {
            let english = match (index, outline) {
                (0, _) => "Normal".to_owned(),
                (_, Some(level)) => format!("Outline {}", level + 1),
                _ => String::new(),
            };
            let _ = write!(out, r#"<hh:style id="{index}" type="PARA" name="{}" engName="{english}" paraPrIDRef="{paragraph}" charPrIDRef="{letter}" nextStyleIDRef="{index}" langID="1042" lockForm="0"/>"#, escape(name));
        }
        out.push_str(r#"</hh:styles></hh:refList><hh:compatibleDocument targetProgram="HWP201X"><hh:layoutCompatibility/></hh:compatibleDocument><hh:docOption><hh:linkinfo path="" pageInherit="0" footnoteInherit="0"/></hh:docOption><hh:trackchageConfig flags="56"/></hh:head>"#);
        out
    }

    fn lists_head(&self, out: &mut String) {
        // The last one has no marks: headings without numbers follow it.
        let lists: Vec<ListDefinition> = self.lists.iter().cloned().chain([ListDefinition::default()]).collect();
        let _ = write!(out, r#"<hh:numberings itemCnt="{}">"#, lists.len());
        for (index, list) in lists.iter().enumerate() {
            let _ = write!(out, r#"<hh:numbering id="{}" start="0">"#, index + 1);
            for level in 0..10usize {
                // A bullet list still has a numbering under its id, so the ids stay in step.
                let shown = list.levels.get(level).filter(|level| level.bullet.is_none());
                let (format, pattern, start) = shown.map_or(("DIGIT", String::new(), 1), |level| (level.format.as_str(), escape(&level.pattern), level.start));
                let _ = write!(out,
                    r#"<hh:paraHead start="{start}" level="{}" align="LEFT" useInstWidth="1" autoIndent="1" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="{format}" charPrIDRef="4294967295" checkable="0">{pattern}</hh:paraHead>"#,
                    level + 1,
                );
            }
            out.push_str("</hh:numbering>");
        }
        out.push_str("</hh:numberings>");
        if self.lists.iter().any(|list| list.levels.iter().any(|level| level.bullet.is_some())) {
            let count: usize = self.lists.iter().map(|list| list.levels.len().max(1)).sum();
            let _ = write!(out, r#"<hh:bullets itemCnt="{count}">"#);
            for (index, list) in self.lists.iter().enumerate() {
                for level in 0..list.levels.len().max(1) {
                    let mark = list.levels.get(level).and_then(|level| level.bullet).unwrap_or('●');
                    let _ = write!(out,
                        r#"<hh:bullet id="{}" char="{}" useImage="0"><hh:paraHead level="0" align="LEFT" useInstWidth="0" autoIndent="1" widthAdjust="0" textOffsetType="PERCENT" textOffset="50" numFormat="DIGIT" charPrIDRef="4294967295" checkable="0"/></hh:bullet>"#,
                        self.bullet_id(index, level as u8), escape(&mark.to_string()),
                    );
                }
            }
            out.push_str("</hh:bullets>");
        }
    }
}

/// Hangul's border widths, the nearest to the edge's own.
fn border_width(edge: &Edge) -> &'static str {
    const WIDTHS: [(i32, &str); 16] = [
        (10, "0.1 mm"), (12, "0.12 mm"), (15, "0.15 mm"), (20, "0.2 mm"), (25, "0.25 mm"), (30, "0.3 mm"), (40, "0.4 mm"), (50, "0.5 mm"),
        (60, "0.6 mm"), (70, "0.7 mm"), (100, "1.0 mm"), (150, "1.5 mm"), (200, "2.0 mm"), (300, "3.0 mm"), (400, "4.0 mm"), (500, "5.0 mm"),
    ];
    WIDTHS.iter().min_by_key(|(width, _)| (width - edge.width).abs()).map_or("0.12 mm", |(_, name)| name)
}

fn letters(out: &mut String, index: usize, look: &TextLook, hangul: usize, latin: usize) {
    let _ = write!(out,
        r##"<hh:charPr id="{index}" height="{}" textColor="#{}" shadeColor="{}" useFontSpace="0" useKerning="0" symMark="NONE" borderFillIDRef="1"><hh:fontRef hangul="{hangul}" latin="{latin}" hanja="{hangul}" japanese="{hangul}" other="{latin}" symbol="{hangul}" user="{hangul}"/>"##,
        look.size.clamp(100, 409_600), hex_color(look.color), hwpx_color(look.shade),
    );
    for (name, value) in [("ratio", look.ratio.clamp(50, 200)), ("spacing", look.spacing.clamp(-50, 50)), ("relSz", 100), ("offset", look.offset.clamp(-100, 100))] {
        let _ = write!(out, r#"<hh:{name} hangul="{value}" latin="{value}" hanja="{value}" japanese="{value}" other="{value}" symbol="{value}" user="{value}"/>"#);
    }
    if look.italic {
        out.push_str("<hh:italic/>");
    }
    if look.bold {
        out.push_str("<hh:bold/>");
    }
    let (kind, shape) = match look.underline {
        Underline::None => ("NONE", "SOLID"), Underline::Single => ("BOTTOM", "SOLID"), Underline::Double => ("BOTTOM", "DOUBLE_SLIM"),
        Underline::Dotted => ("BOTTOM", "DOT"), Underline::Dashed => ("BOTTOM", "DASH"), Underline::Wave => ("BOTTOM", "WAVE"),
    };
    let line = hex_color(look.underline_color.unwrap_or(look.color));
    let _ = write!(out,
        r##"<hh:underline type="{kind}" shape="{shape}" color="#{line}"/><hh:strikeout shape="{}" color="#{}"/><hh:outline type="{}"/><hh:shadow type="{}" color="#B2B2B2" offsetX="10" offsetY="10"/>"##,
        if look.strike { "SOLID" } else { "NONE" }, hex_color(look.color),
        if look.outline { "SOLID" } else { "NONE" }, if look.shadow { "DROP" } else { "NONE" },
    );
    for (shown, name) in [(look.emboss, "emboss"), (look.engrave, "engrave"), (look.superscript, "supscript"), (look.subscript, "subscript")] {
        if shown {
            let _ = write!(out, "<hh:{name}/>");
        }
    }
    out.push_str("</hh:charPr>");
}

fn paragraph_property(out: &mut String, index: usize, key: &ParagraphKey, tabs: usize, border: usize) {
    let look = &key.look;
    let align = match look.align {
        Align::Justify => "JUSTIFY", Align::Left => "LEFT", Align::Center => "CENTER", Align::Right => "RIGHT", Align::Distribute => "DISTRIBUTE",
    };
    let (head, list, level) = key.head.unwrap_or(("NONE", 0, 0));
    let flag = u8::from;
    let _ = write!(out, r#"<hh:paraPr id="{index}" tabPrIDRef="{tabs}" condense="0" fontLineHeight="0" snapToGrid="1" suppressLineNumbers="0" checked="0"><hh:align horizontal="{align}" vertical="BASELINE"/>"#);
    if level > 6 {
        let _ = write!(out, r#"<hp:switch><hp:case hp:required-namespace="http://www.hancom.co.kr/hwpml/2016/paragraph"><hh:heading type="{head}" idRef="{list}" level="{level}"/></hp:case><hp:default><hh:heading type="NONE" idRef="0" level="0"/></hp:default></hp:switch>"#);
    } else {
        let _ = write!(out, r#"<hh:heading type="{head}" idRef="{list}" level="{level}"/>"#);
    }
    let _ = write!(out,
        r#"<hh:breakSetting breakLatinWord="KEEP_WORD" breakNonLatinWord="KEEP_WORD" widowOrphan="{}" keepWithNext="{}" keepLines="{}" pageBreakBefore="{}" lineWrap="BREAK"/><hh:autoSpacing eAsianEng="0" eAsianNum="0"/>"#,
        flag(look.widow_control), flag(look.keep_with_next), flag(look.keep_lines), flag(look.page_break_before),
    );
    let (kind, value, scale) = match look.line {
        LineSpacing::Percent(value) => ("PERCENT", value.clamp(10, 500), 1),
        LineSpacing::Fixed(value) => ("FIXED", value.max(100), 2),
        LineSpacing::AtLeast(value) => ("AT_LEAST", value.max(0), 2),
        LineSpacing::Between(value) => ("BETWEEN_LINES", value.max(0), 2),
    };
    out.push_str(r#"<hp:switch><hp:case hp:required-namespace="http://www.hancom.co.kr/hwpml/2016/HwpUnitChar">"#);
    for (factor, scale, close) in [(1, 1, "</hp:case><hp:default>"), (2, scale, "</hp:default></hp:switch>")] {
        let _ = write!(out,
            r#"<hh:margin><hc:intent value="{}" unit="HWPUNIT"/><hc:left value="{}" unit="HWPUNIT"/><hc:right value="{}" unit="HWPUNIT"/><hc:prev value="{}" unit="HWPUNIT"/><hc:next value="{}" unit="HWPUNIT"/></hh:margin><hh:lineSpacing type="{kind}" value="{}" unit="HWPUNIT"/>{close}"#,
            look.indent * factor, look.left * factor, look.right * factor, look.before * factor, look.after * factor, value * scale,
        );
    }
    let _ = write!(out, r#"<hh:border borderFillIDRef="{border}" offsetLeft="0" offsetRight="0" offsetTop="0" offsetBottom="0" connect="0" ignoreMargin="0"/></hh:paraPr>"#);
}

/// What Hangul writes as every memo's `fieldid`: `%%me`.
const MEMO_FIELD: u32 = 0x2525_6D65;

/// "2026-12-21T09:30:00Z" in the units Windows counts time in, from 1601.
fn file_time(date: &str) -> Option<u64> {
    let mut parts = date.split(|letter: char| !letter.is_ascii_digit()).map(|part| part.parse::<i64>().ok());
    let mut next = || parts.next().flatten();
    let (year, month, day) = (next()?, next()?, next()?);
    let (hour, minute, second) = (next().unwrap_or(0), next().unwrap_or(0), next().unwrap_or(0));
    if !(1990..2200).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    // Days from 1601, whose 400-year turn ends as each year's February does.
    let (shifted, place) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = shifted * 365 + shifted / 4 - shifted / 100 + shifted / 400 + (153 * place + 2) / 5 + day - 1 - 584_694;
    u64::try_from((days * 86_400 + hour * 3600 + minute * 60 + second) * 10_000_000).ok()
}

/// Hangul's link command for `target`, and the name of its kind.
pub fn link_command(target: &str) -> (String, &'static str) {
    let escaped = |text: &str, letters: &[char]| text.chars().flat_map(|letter| {
        letters.contains(&letter).then_some('\\').into_iter().chain([letter])
    }).collect::<String>();
    if let Some(name) = target.strip_prefix('#') {
        return (format!("?{};0;0;0;", escaped(name, &['\\', ':', ';', '?', '#', '|'])), "HWPHYPERLINK_TYPE_HWP");
    }
    if target.to_ascii_lowercase().starts_with("mailto:") {
        return (format!("{};2;0;0;", escaped(target, &['\\', ':', ';', '?', '|'])), "HWPHYPERLINK_TYPE_EMAIL");
    }
    if target.contains("://") || target.starts_with("www.") {
        return (format!("{};1;0;0;", escaped(target, &['\\', ':', ';', '?', '#', '|'])), "HWPHYPERLINK_TYPE_URL");
    }
    (format!("{};3;0;0;", escaped(target, &[':', ';', '?', '#', '|'])), "HWPHYPERLINK_TYPE_EX")
}

/// About how tall `row` comes out: its cells' own heights, or the lines their text needs.
fn estimated_height(table: &FlowTable, row: u16) -> i32 {
    let text = |cell: &FlowCell| {
        let room = (table.cell_width(cell) - cell.margins[0] - cell.margins[1]).max(500);
        blocks_height(&cell.blocks, room) + cell.margins[2] + cell.margins[3]
    };
    table.cells.iter().filter(|cell| cell.row == row && cell.row_span <= 1)
        .map(|cell| cell.height.max(text(cell))).max().unwrap_or(0).max(282)
}

pub fn blocks_height(blocks: &[Block], room: i32) -> i32 {
    blocks.iter().map(|block| match block {
        Block::Paragraph(paragraph) => {
            let size = paragraph.size();
            let width: i32 = paragraph.text().chars().map(|letter| if letter.is_ascii() { size / 2 } else { size }).sum();
            let lines = width / (room - paragraph.style.left - paragraph.style.right).max(size) + 1
                + paragraph.inlines.iter().filter(|inline| matches!(inline, Inline::LineBreak(_))).count() as i32;
            let line = match paragraph.style.line {
                LineSpacing::Percent(percent) => size * percent / 100,
                LineSpacing::Fixed(height) => height,
                LineSpacing::AtLeast(height) => height.max(size),
                LineSpacing::Between(gap) => size + gap,
            };
            let pictures: i32 = paragraph.inlines.iter().map(|inline| match inline {
                Inline::Picture(picture) if picture.place.is_none() => picture.height,
                _ => 0,
            }).sum();
            lines * line + pictures + paragraph.style.before + paragraph.style.after
        }
        Block::Table(table) => (0..table.rows).map(|row| estimated_height(table, row)).sum(),
    }).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_memo_is_read_back_with_its_author_time_and_range() {
        assert_eq!(file_time("2026-12-21T09:30:00Z"), Some(134_423_190_000_000_000));
        assert_eq!(file_time("언제"), None);
        let look = TextLook::default();
        let said = Block::Paragraph(FlowParagraph { inlines: vec![Inline::Text("메모 글".into(), look.clone())], ..FlowParagraph::default() });
        let memo = FlowMemo { id: 1, author: "홍/길동".into(), date: "2026-12-21T09:30:00Z".into(), blocks: vec![said] };
        let paragraph = FlowParagraph {
            inlines: vec![Inline::Text("앞".into(), look.clone()), Inline::MemoStart(memo), Inline::Text("가운데".into(), look.clone()), Inline::MemoEnd(1), Inline::Text("뒤".into(), look)],
            ..FlowParagraph::default()
        };
        let flow = Flow { sections: vec![FlowSection { blocks: vec![Block::Paragraph(paragraph)], ..FlowSection::default() }], ..Flow::default() };
        let read = super::super::hwpx_read::read(&write(&flow).unwrap()).unwrap();
        let Block::Paragraph(paragraph) = &read.sections[0].blocks[0] else { panic!("a paragraph") };
        let [Inline::Text(before, _), Inline::MemoStart(memo), Inline::Text(inside, _), Inline::MemoEnd(1), Inline::Text(after, _)] = &paragraph.inlines[..] else {
            panic!("{:?}", paragraph.inlines)
        };
        assert_eq!((before.as_str(), inside.as_str(), after.as_str()), ("앞", "가운데", "뒤"));
        assert_eq!((memo.author.as_str(), memo.date.as_str()), ("홍길동", "2026-12-21T09:30:00Z"));
        let Block::Paragraph(said) = &memo.blocks[0] else { panic!("the memo's paragraph") };
        assert_eq!(said.text(), "메모 글");
    }
}
