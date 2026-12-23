//! 차례 and 참고 문헌 in the document in front: gathered from its paragraphs, put in as fields (or
//! text), and made again where they stand.

use super::story_tools::{blocks, body_story, Block};
use super::*;
use crate::citations::{self, Source};
use crate::contents_field::Contents;
use jueony_editor_native::story_edits::{StoryAddress, StoryEdit, StoryEditOutcome, StoryField, StoryKind, StoryLine, StoryLineTabs, StoryParagraphInfo};

/// A line's text before its page number.
fn title(line: &StoryLine) -> &str {
    line.text.rsplit_once('\t').map_or(line.text.as_str(), |(title, _)| title)
}

/// One line of text: line breaks and tabs inside a heading become blanks.
fn one_line(text: &str) -> String {
    text.trim().chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect()
}

/// A caption's text with its 표·그림·수식 번호 written out as `number`, as Hangul 2024 lists it
/// ("표 1 Sales", 12-23).
fn numbered(info: &StoryParagraphInfo, number: usize) -> String {
    let mut text = info.text.clone();
    let marks = info.controls.iter().filter(|control| ["표 번호", "그림 번호", "수식 번호"].contains(&control.label.as_str()));
    for control in marks.rev() {
        let held = text.get(control.byte..).and_then(|rest| rest.chars().next()).filter(|held| held.is_control() || held.is_whitespace() || *held == '\u{fffc}');
        if let Some(held) = held {
            text.replace_range(control.byte..control.byte + held.len_utf8(), &number.to_string());
        }
    }
    text
}

fn bibliography_lines(sources: &[Source], style: usize) -> Vec<StoryLine> {
    sources.iter().enumerate().map(|(index, source)| StoryLine { text: citations::entry(source, index + 1, style), level: 0, link: None }).collect()
}

/// The lines each list of a refresh takes.
fn lines_of(edits: &[StoryEdit]) -> Vec<&Vec<StoryLine>> {
    edits.iter().filter_map(|edit| match edit {
        StoryEdit::SetBlock { lines, .. } => Some(lines),
        _ => None,
    }).collect()
}

impl Preview {
    /// The lines `contents` gathers from the document as it is now, in Hangul's order: 제목 차례,
    /// then 표, 그림 and 수식 차례, each with its page after a tab.
    pub(crate) fn gather_contents(&self, contents: &Contents) -> Vec<StoryLine> {
        self.gather_counted(contents).0
    }

    /// [`Self::gather_contents`] with how many lines 제목, 표, 그림 and 수식 차례 each take.
    fn gather_counted(&self, contents: &Contents) -> (Vec<StoryLine>, [usize; 4]) {
        let infos = self.editor.story_paragraphs(self.version).unwrap_or_default();
        // The lists themselves are not gathered.
        let mut own = vec![false; infos.len()];
        for block in blocks(&infos).iter().filter(|block| matches!(block.control.label.as_str(), "차례" | "참고 문헌 목록")) {
            own[block.first..=block.last].fill(true);
        }
        let mut lines = self.gather_titles(contents, &infos, &own);
        let mut counts = [lines.len(), 0, 0, 0];
        for kind in (0..3).filter(|kind| contents.objects[*kind]) {
            let found = self.gather_objects(contents, &infos, kind);
            counts[kind + 1] = found.len();
            lines.extend(found);
        }
        let lines = lines.into_iter().map(|(at, mut line)| {
            let page = self.editor.caret_rect(self.version, at).map_or(1, |rect| rect.page_index + 1);
            line.text = format!("{}\t{page}", line.text);
            line
        }).collect();
        (lines, counts)
    }

    fn gather_titles(&self, contents: &Contents, infos: &[StoryParagraphInfo], own: &[bool]) -> Vec<(TextPosition, StoryLine)> {
        let styles = self.document_styles();
        let wanted: Vec<u8> = contents.styles.iter().copied()
            .chain(styles.iter().filter(|(_, name, _)| contents.style_names.contains(name)).map(|(id, _, _)| *id)).collect();
        let outlines = self.link_places().outlines;
        let mut lines = Vec::new();
        for (info, own) in infos.iter().zip(own).filter(|(info, _)| info.kind == StoryKind::Body) {
            let text = one_line(&info.text);
            if *own || text.is_empty() || info.controls.iter().any(|control| control.label == "차례 숨기기") {
                continue;
            }
            let paragraph = Paragraph { section: info.place.section, index: info.place.root };
            let outline = self.editor.paragraph_outline(self.version, paragraph).ok().and_then(|outline| outline.level);
            let by_outline = outline.filter(|level| contents.levels.is_some_and(|levels| *level < levels));
            // A style's lines go by their outline level, or by the style's place among the chosen.
            let by_style = wanted.iter().position(|id| *id == info.style).map(|order| outline.unwrap_or(order.min(6) as u8));
            let by_code = contents.codes && info.controls.iter().any(|control| control.label == "제목 차례 표시");
            let Some(level) = by_outline.or(by_style).or(by_code.then_some(0)) else { continue };
            let place = outlines.iter().find(|place| place.position.paragraph == paragraph);
            // The tree shows a heading with its number, as Hangul's 차례 does.
            let number = place.and_then(|place| place.label.trim().strip_suffix(text.as_str())).map(str::trim).filter(|number| !number.is_empty());
            let link = place.and_then(|place| place.target.as_ref()).filter(|_| contents.link).map(|target| format!("?{target};0;1;0;"));
            let text = number.map_or_else(|| text.clone(), |number| format!("{number} {text}"));
            lines.push((TextPosition { paragraph, byte: 0 }, StoryLine { text, level, link }));
        }
        lines
    }

    /// 표 (0), 그림 (1) or 수식 (2) 차례: each object's caption, or its kind and number where it has
    /// none.
    fn gather_objects(&self, contents: &Contents, infos: &[StoryParagraphInfo], kind: usize) -> Vec<(TextPosition, StoryLine)> {
        let labels = [&["표"][..], &["그림", "연결된 그림"][..], &["수식"][..]][kind];
        let places = self.link_places();
        let branch = [&places.tables, &places.pictures, &places.equations][kind];
        let mut lines = Vec::new();
        for (index, info) in infos.iter().enumerate().filter(|(_, info)| info.place.master.is_none()) {
            for control in info.controls.iter().filter(|control| labels.contains(&control.label.as_str())) {
                let depth = info.place.steps.len();
                // What the object holds comes right after its paragraph, one step deeper.
                let caption: Vec<String> = infos[index + 1..].iter()
                    .take_while(|inner| inner.place.root == info.place.root && inner.place.section == info.place.section && inner.place.steps.len() > depth)
                    .filter(|inner| inner.kind == StoryKind::Caption && inner.place.steps.len() == depth + 1
                        && inner.place.steps[..depth] == info.place.steps[..] && inner.place.steps[depth].0 == control.slot)
                    .map(|inner| one_line(&numbered(inner, lines.len() + 1))).filter(|text| !text.is_empty()).collect();
                // Hangul 2024 (12-23) lists an object without a caption as its kind and number with a
                // space after them ("표 1 ").
                let text = if caption.is_empty() { format!("{} {} ", labels[0], lines.len() + 1) } else { caption.join(" ") };
                let paragraph = Paragraph { section: info.place.section, index: info.place.root };
                let at = TextPosition { paragraph, byte: if info.kind == StoryKind::Body { control.byte } else { 0 } };
                let link = branch.iter().find(|place| place.position == at).and_then(|place| place.target.as_ref())
                    .filter(|_| contents.link).map(|target| format!("?{target};0;{};0;", kind + 2));
                lines.push((at, StoryLine { text, level: 0, link }));
            }
        }
        lines
    }

    /// How a list's lines are set: the page number at the right edge.
    fn contents_tabs(&self, contents: &Contents, section: usize) -> StoryLineTabs {
        let right = self.editor.section_page_setup(self.version, section).ok().map(|setup| {
            let paper = match setup.orientation {
                jueony_editor_native::PageOrientation::Portrait => setup.paper_width.0,
                _ => setup.paper_height.0,
            };
            paper.saturating_sub(setup.margins.left.0 + setup.margins.right.0 + setup.margins.gutter.0)
        });
        StoryLineTabs {
            auto_right: contents.auto_tab, right: right.filter(|_| !contents.auto_tab).map(|right| (right, contents.leader)), contents_styles: true,
        }
    }

    /// Reads with the document at `version`, then goes back to the one in front.
    fn reading_at<T>(&mut self, version: DocumentVersion, read: impl FnOnce(&Self) -> T) -> T {
        let before = std::mem::replace(&mut self.version, version);
        let found = read(self);
        self.version = before;
        found
    }

    /// 차례 만들기 at the caret, as a field or as text. The pages are those the document has with the
    /// list in it. Returns how many lines went in.
    pub(crate) fn make_contents(&mut self, contents: &Contents, as_field: bool) -> Result<usize, DocumentError> {
        let (start, at) = self.body_insertion()?;
        let (lines, counts) = self.gather_counted(contents);
        if lines.is_empty() {
            return Ok(0);
        }
        let tabs = self.contents_tabs(contents, at.paragraph.section);
        let field = as_field.then(|| StoryField::Contents { command: contents.command() });
        let titled = contents.levels.is_some() || !contents.styles.is_empty() || !contents.style_names.is_empty() || contents.codes;
        let chosen = [titled, contents.objects[0], contents.objects[1], contents.objects[2]];
        let edit = |lines: Vec<StoryLine>| {
            let lines = if as_field { lines } else { headed(lines, counts, chosen) };
            StoryEdit::InsertBlock { at: (body_story(at.paragraph), at.byte), field: field.clone(), lines, tabs }
        };
        let (mut version, mut outcome) = self.editor.apply_story_edit(start, &edit(lines.clone()))?;
        // The list moves what comes after it, so its pages are read again with it there.
        let now = self.reading_at(version, |preview| preview.gather_contents(contents));
        let settled = settle(&lines, now);
        if settled != lines {
            let back = self.editor.undo(version)?;
            (version, outcome) = self.editor.apply_story_edit(back, &edit(settled))?;
        }
        self.finish_block(version, at, outcome);
        Ok(lines.len())
    }

    /// The caret goes to the paragraph below a list just put in.
    fn finish_block(&mut self, version: DocumentVersion, at: TextPosition, outcome: StoryEditOutcome) {
        self.cancel_pending_input();
        let caret = outcome.after.map_or(at, |(place, byte)| TextPosition { paragraph: Paragraph { section: place.section, index: place.root }, byte });
        self.apply_edit(Ok(EditReceipt { version, caret }));
    }

    /// 차례 새로 고침 for the list the caret stands in, or every list with `all`. A document with one
    /// list refreshes it from anywhere. None when there is no list to refresh.
    pub(crate) fn refresh_contents_fields(&mut self, all: bool) -> Result<Option<usize>, DocumentError> {
        let edits = self.contents_refresh(all)?;
        if edits.is_empty() {
            return Ok(None);
        }
        let count = lines_of(&edits).iter().map(|lines| lines.len()).sum();
        let start = self.version;
        let (mut version, _) = self.editor.apply_story_edit(start, &StoryEdit::Many(edits.clone()))?;
        if version == start {
            return Ok(Some(count));
        }
        // A list that grew or shrank moves the pages after it: they are read again with it there.
        let again = self.reading_at(version, |preview| preview.contents_refresh(all)).unwrap_or_default();
        if again.len() == edits.len() && lines_of(&again) != lines_of(&edits) {
            let settled = edits.into_iter().zip(again).map(|(edit, again)| match (edit, again) {
                (StoryEdit::SetBlock { at, command, .. }, StoryEdit::SetBlock { lines, .. }) => StoryEdit::SetBlock { at, command, lines },
                (edit, _) => edit,
            }).collect();
            let back = self.editor.undo(version)?;
            version = self.editor.apply_story_edit(back, &StoryEdit::Many(settled))?.0;
        }
        self.after_story_edit(version);
        Ok(Some(count))
    }

    /// The edits that gather the lists again, the last list first so each place still holds.
    fn contents_refresh(&self, all: bool) -> Result<Vec<StoryEdit>, DocumentError> {
        let infos = self.editor.story_paragraphs(self.version)?;
        let mut lists: Vec<Block> = blocks(&infos).into_iter().filter(|block| block.control.label == "차례").collect();
        if !all && lists.len() > 1 {
            let here = self.caret_story().and_then(|(place, _)| infos.iter().position(|info| info.place == place));
            lists.retain(|block| here.is_some_and(|here| block.first <= here && here <= block.last));
        }
        let mut edits = Vec::new();
        for block in lists.iter().rev() {
            let contents = Contents::parse(&block.control.command).ok_or(DocumentError::Unsupported)?;
            let lines = self.gather_contents(&contents);
            if !lines.is_empty() {
                edits.push(StoryEdit::SetBlock { at: (infos[block.first].place.clone(), block.control.slot), command: None, lines });
            }
        }
        Ok(edits)
    }

    /// The document's citations in order: where each is, and its source.
    fn citation_fields(infos: &[StoryParagraphInfo]) -> Vec<(usize, usize, Source)> {
        infos.iter().enumerate().flat_map(|(index, info)| {
            info.controls.iter().filter(|control| control.label == "인용")
                .filter_map(move |control| citations::field_source(&control.command).map(|(source, _)| (index, control.slot, source)))
        }).collect()
    }

    /// The sources the document cites, in the order they come first.
    pub(crate) fn cited_sources(&self) -> Vec<Source> {
        let infos = self.editor.story_paragraphs(self.version).unwrap_or_default();
        let mut sources: Vec<Source> = Vec::new();
        for (_, _, source) in Self::citation_fields(&infos) {
            if sources.iter().all(|known| known.tag != source.tag) {
                sources.push(source);
            }
        }
        sources
    }

    /// The style the document's citations and list are in.
    pub(crate) fn citation_style(&self) -> Option<usize> {
        let infos = self.editor.story_paragraphs(self.version).ok()?;
        infos.iter().flat_map(|info| &info.controls).find_map(|control| match control.label.as_str() {
            "인용" => citations::field_source(&control.command).map(|(_, style)| style),
            "참고 문헌 목록" => citations::list_style(&control.command),
            _ => None,
        })
    }

    /// 인용: cites `source` at the caret.
    pub(crate) fn insert_citation(&mut self, source: &Source, style: usize) -> Result<(), DocumentError> {
        if !self.can_insert_mail_merge_field() {
            return Err(DocumentError::Unsupported);
        }
        let at = self.caret_story().ok_or(DocumentError::Unsupported)?;
        let sources = self.cited_sources();
        let number = sources.iter().position(|known| known.tag == source.tag).unwrap_or(sources.len()) + 1;
        let shown = citations::citation(source, number, style);
        let field = StoryField::Citation { command: citations::field_command(source, style) };
        let length = shown.len();
        self.put_at_caret(&StoryEdit::InsertField { at, field, shown }, length)
    }

    /// 참고 문헌 목록 at the caret: the sources the document cites, or all of `saved` when it cites none.
    pub(crate) fn insert_bibliography(&mut self, saved: &[Source], style: usize) -> Result<usize, DocumentError> {
        let (start, at) = self.body_insertion()?;
        let cited = self.cited_sources();
        let lines = bibliography_lines(if cited.is_empty() { saved } else { &cited }, style);
        if lines.is_empty() {
            return Ok(0);
        }
        let count = lines.len();
        let field = Some(StoryField::Bibliography { command: citations::list_command(style) });
        let edit = StoryEdit::InsertBlock { at: (body_story(at.paragraph), at.byte), field, lines, tabs: StoryLineTabs::default() };
        let (version, outcome) = self.editor.apply_story_edit(start, &edit)?;
        self.finish_block(version, at, outcome);
        Ok(count)
    }

    /// 참고 문헌 새로 고침 and a change of style: every citation and list shows its source as `saved`
    /// has it now (or as the document keeps it) in `style`. Returns how many changed.
    pub(crate) fn refresh_citations(&mut self, saved: &[Source], style: usize) -> Result<usize, DocumentError> {
        let infos = self.editor.story_paragraphs(self.version)?;
        let mut order: Vec<Source> = Vec::new();
        let mut fields: Vec<(StoryAddress, usize, String, Option<String>)> = Vec::new();
        for (index, slot, source) in Self::citation_fields(&infos) {
            let source = saved.iter().find(|known| known.tag == source.tag).cloned().unwrap_or(source);
            let number = order.iter().position(|known| known.tag == source.tag).unwrap_or(order.len()) + 1;
            if number > order.len() {
                order.push(source.clone());
            }
            let info = &infos[index];
            let Some(control) = info.controls.iter().find(|control| control.slot == slot) else { continue };
            let now = control.text.clone().and_then(|text| info.text.get(text));
            let (shown, command) = (citations::citation(&source, number, style), citations::field_command(&source, style));
            if now != Some(shown.as_str()) || control.command != command {
                fields.push((info.place.clone(), slot, shown, Some(command)));
            }
        }
        let lines = bibliography_lines(if order.is_empty() { saved } else { &order }, style);
        let command = citations::list_command(style);
        let mut changed = fields.len();
        // Citations keep every paragraph where it is, so they go before the lists change the count.
        let mut edits = Vec::new();
        if !fields.is_empty() {
            edits.push(StoryEdit::SetFields { fields });
        }
        for block in blocks(&infos).iter().rev().filter(|block| block.control.label == "참고 문헌 목록") {
            let now: Vec<&str> = infos[block.first..=block.last].iter()
                .filter(|info| info.place.steps.len() == infos[block.first].place.steps.len()).map(|info| info.text.as_str()).collect();
            let same = now.len() == lines.len() && now.iter().zip(&lines).all(|(now, line)| *now == line.text) && block.control.command == command;
            if !same && !lines.is_empty() {
                changed += 1;
                edits.push(StoryEdit::SetBlock {
                    at: (infos[block.first].place.clone(), block.control.slot), command: Some(command.clone()), lines: lines.clone(),
                });
            }
        }
        if !edits.is_empty() {
            self.change_story(&StoryEdit::Many(edits))?;
        }
        Ok(changed)
    }
}

/// `lines` with the pages `now` gives the same titles; `now` may hold more lines (a list put in as
/// text can be gathered itself).
/// 문자열로 넣기 as Hangul 2024 sets it (12-23): each chosen list under its own heading line
/// (`<제목 차례>`, `<표 차례>`, …) in the 차례 제목 style, with an empty line before each of 표,
/// 그림 and 수식 차례.
/// Level 255 is a heading and 254 an empty line for the engine.
fn headed(lines: Vec<StoryLine>, counts: [usize; 4], chosen: [bool; 4]) -> Vec<StoryLine> {
    let mut lines = lines.into_iter();
    let mut out = Vec::new();
    for (kind, name) in ["<제목 차례>", "<표 차례>", "<그림 차례>", "<수식 차례>"].into_iter().enumerate().filter(|(kind, _)| chosen[*kind]) {
        // An empty line stands before every 표, 그림 and 수식 차례 heading, the first one too.
        if kind > 0 {
            out.push(StoryLine { text: String::new(), level: 254, link: None });
        }
        out.push(StoryLine { text: name.to_owned(), level: 255, link: None });
        out.extend(lines.by_ref().take(counts[kind]));
    }
    out.extend(lines);
    out
}

fn settle(lines: &[StoryLine], now: Vec<StoryLine>) -> Vec<StoryLine> {
    let mut now = now.into_iter();
    let mut settled = Vec::with_capacity(lines.len());
    for line in lines {
        let Some(found) = now.by_ref().find(|found| title(found) == title(line)) else { return lines.to_vec() };
        settled.push(StoryLine { text: found.text, ..line.clone() });
    }
    settled
}
