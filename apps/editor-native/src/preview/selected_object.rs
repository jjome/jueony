//! The selected object: one answer to "what object is chosen" for every command that works on
//! objects, wherever the object is (the body, a cell, a text box, a note) and whichever way it
//! was chosen.
//!
//! * [`Preview::selected_object`] gives its [`ObjectPath`], kind and box on the shown page.
//! * [`Preview::select_object`] chooses one by its path.
use super::*;
use jueony_editor_native::{CommentParagraph, HiddenCommentAddress, ObjectPath, PageObject, PageObjectKind, PageRect};

/// An equation to change, and the caret beside it when none was clicked.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EquationTarget {
    pub(crate) version: DocumentVersion,
    pub(crate) path: ObjectPath,
    pub(crate) script: String,
    place: Option<(CommentParagraph, usize)>,
}

/// Whether `path` leads to the text box `known` of a body table's cell.
fn is_cell_box(known: &jueony_editor_native::CellTextBoxAddress, path: &ObjectPath) -> bool {
    known.table.anchor == path.anchor && known.control == path.control
        && path.steps[..] == [jueony_editor_native::ObjectStep { control: known.table.control, cell: known.cell, paragraph: known.paragraph }]
}

impl Preview {
    /// The one object chosen on the shown page; `None` with none or several chosen.
    pub(crate) fn selected_object(&self) -> Option<PageObject> {
        let page = self.page()?;
        let path = self.focused_object_path(page.index)?;
        page.drawings.objects.iter().find(|object| object.path == path).cloned()
            .or_else(|| {
                // An object the page shows outside its drawing list: its box from 개체 선택's list.
                let owner = path.body_owner()?;
                let bounds = self.box_page_objects().into_iter().find(|(known, _)| *known == owner)?.1;
                Some(PageObject { owner, kind: PageObjectKind::Shape, path, bounds })
            })
    }

    pub(super) fn focused_object_path(&self, page: u32) -> Option<ObjectPath> {
        if let Some((version, index, path, caret)) = &self.object_focus {
            if *version == self.version && *index == page && *caret == self.caret && !self.has_body_span() {
                return Some(path.clone());
            }
        }
        if self.has_box_selection() {
            let [owner] = self.boxed_owners()[..] else { return None };
            if owner.is_inner() {
                return self.page()?.drawings.objects.iter().find(|object| object.owner == owner).map(|object| object.path.clone());
            }
            return Some(ObjectPath::body(owner));
        }
        let focus = |chosen: Option<(DocumentVersion, u32, BodyObjectAddress)>| {
            chosen.filter(|(version, index, _)| *version == self.version && *index == page).map(|(_, _, owner)| owner)
        };
        focus(self.equation_focus)
            .or_else(|| focus(self.picture_focus))
            .or_else(|| self.selected_ole_object().map(|ole| ole.owner))
            .or_else(|| focus(self.text_box_focus))
            .or_else(|| self.selected_rectangle().map(|(rectangle, _)| rectangle.owner))
            .map(ObjectPath::body)
            .or_else(|| {
                let (version, index, owner) = self.cell_text_box_focus?;
                let table = ObjectPath::body(owner.table);
                (version == self.version && index == page).then(|| ObjectPath {
                    steps: vec![jueony_editor_native::ObjectStep { control: table.control, cell: owner.cell, paragraph: owner.paragraph }],
                    control: owner.control, ..table
                })
            })
    }

    /// The address of the one object chosen by a click that the body's own choices do not hold: one
    /// in a cell, a text box or a note.
    pub(super) fn chosen_inner_object(&self) -> Option<BodyObjectAddress> {
        if self.object_focus.is_none() && self.cell_text_box_focus.is_none() {
            return None;
        }
        let page = self.page()?;
        let path = self.focused_object_path(page.index)?;
        page.drawings.objects.iter().find(|object| object.path == path).map(|object| object.owner)
    }

    /// Chooses the inner object at `owner` again, as a click on it does. False when the shown page
    /// does not hold it.
    pub(super) fn choose_inner_object(&mut self, owner: BodyObjectAddress) -> bool {
        let Some(page) = self.page().filter(|_| owner.is_inner()) else { return false };
        let index = page.index;
        let Some(path) = page.drawings.objects.iter().find(|object| object.owner == owner).map(|object| object.path.clone()) else { return false };
        let text_box = page.cell_text_boxes.iter().map(|item| item.owner).find(|known| is_cell_box(known, &path));
        if !self.select_object(&path) {
            return false;
        }
        if let Some(text_box) = text_box {
            self.object_focus = None;
            self.cell_text_box_focus = Some((self.version, index, text_box));
        }
        true
    }

    /// The text place under a point of the shown page: in a cell, a merged cell or a nested cell,
    /// or in the body.
    pub(crate) fn text_place_at(&self, x: f64, y: f64) -> Option<(CommentParagraph, usize)> {
        use jueony_editor_native::StoryParagraph;
        if let Some(caret) = self.cell_hit(x, y) {
            return Some((CommentParagraph::Story(StoryParagraph::Cell(caret.paragraph)), caret.byte));
        }
        if let Some((path, location, _)) = self.nested_cell_hit(x, y) {
            if let Some((address, byte)) = body_style_selection::nested_text_position(&path, location) {
                return Some((CommentParagraph::NestedCell(address), byte));
            }
            if let jueony_editor_native::view_preferences::CellViewLocation::Caret { cell, paragraph, byte } = location {
                let cell = CellParagraph { table: path.root(), row: cell.row, column: cell.column, paragraph: paragraph as usize };
                return Some((CommentParagraph::Story(StoryParagraph::Cell(cell)), byte as usize));
            }
        }
        if let Some(region) = self.page()?.table_cell_at(x, y).or_else(|| self.page()?.merged_cell_at(x, y)) {
            let cell = CellParagraph { table: region.table, row: region.row, column: region.column, paragraph: 0 };
            return Some((CommentParagraph::Story(StoryParagraph::Cell(cell)), 0));
        }
        self.body_hit(x, y).map(|at| (CommentParagraph::Body(at.paragraph), at.byte))
    }

    /// Chooses the object at `path` on the shown page, as a click on it does. False when it is
    /// not there.
    pub(crate) fn select_object(&mut self, path: &ObjectPath) -> bool {
        let Some(page) = self.page() else { return false };
        let index = page.index;
        let Some(object) = page.drawings.objects.iter().find(|object| object.path == *path).cloned() else { return false };
        self.clear_pointer_object_focus();
        let caret = TextPosition { paragraph: path.anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_none() {
            return false;
        }
        match (path.body_owner(), object.kind) {
            (Some(owner), PageObjectKind::Equation) => self.equation_focus = Some((self.version, index, owner)),
            (Some(owner), PageObjectKind::Picture) => self.picture_focus = Some((self.version, index, owner)),
            (Some(owner), PageObjectKind::TextBox) => self.text_box_focus = Some((self.version, index, owner)),
            (Some(owner), PageObjectKind::Ole) => self.ole_focus = Some((self.version, index, owner, self.caret)),
            (Some(owner), _) if self.choose_objects(&[owner]) > 0 => {}
            _ => self.object_focus = Some((self.version, index, path.clone(), self.caret)),
        }
        true
    }

    /// A click on an object that is not directly in the body (in a cell, a text box or a note),
    /// or on a body chart or text art: it is chosen. A shape over text leaves the click to the
    /// text. False when no such object is there.
    pub(super) fn choose_inner_object_at(&mut self, x: f64, y: f64) -> bool {
        let Some(page) = self.page() else { return false };
        let over_text = page.text.iter().enumerate().any(|(index, run)| {
            let bounds = run.bounds;
            !page.drawings.paints_run(index) && !run.text.trim().is_empty()
                && x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
        });
        let found = page.drawings.object_at(x, y, |object| match object.kind {
            // A text box in a body table's cell is chosen with its own editing, after this.
            PageObjectKind::TextBox => !object.path.steps.is_empty() && !over_text
                && !page.cell_text_boxes.iter().any(|item| is_cell_box(&item.owner, &object.path)),
            PageObjectKind::Table | PageObjectKind::Form => false,
            PageObjectKind::Chart | PageObjectKind::TextArt => true,
            PageObjectKind::Equation | PageObjectKind::Picture | PageObjectKind::Ole | PageObjectKind::Group => !object.path.steps.is_empty(),
            PageObjectKind::Rectangle | PageObjectKind::Shape => !object.path.steps.is_empty() && !over_text,
        }).cloned();
        let Some(object) = found else { return false };
        if !self.select_object(&object.path) {
            return false;
        }
        self.show_notice(match object.kind {
            PageObjectKind::Equation => "수식을 선택했습니다.",
            PageObjectKind::Picture => "그림을 선택했습니다.",
            PageObjectKind::Group => "묶음 개체를 선택했습니다.",
            PageObjectKind::Rectangle => "사각형을 선택했습니다.",
            PageObjectKind::Chart => "차트를 선택했습니다.",
            PageObjectKind::TextArt => "글맵시를 선택했습니다.",
            PageObjectKind::TextBox => "글상자를 선택했습니다.",
            _ => "개체를 선택했습니다.",
        });
        true
    }

    /// The box of an object chosen by [`Self::select_object`] that no other choice frames.
    pub(crate) fn inner_object_bounds(&self) -> Option<PageRect> {
        self.object_focus.as_ref()?;
        let page = self.page()?;
        let (version, index, path, caret) = self.object_focus.as_ref()?;
        (*version == self.version && *index == page.index && *caret == self.caret && !self.has_body_span()).then_some(())?;
        page.drawings.objects.iter().find(|object| object.path == *path).map(|object| object.bounds)
    }

    /// Where the caret is, in the body or in a cell, nested cell, merged cell or text box.
    pub(crate) fn caret_place(&self) -> Result<(CommentParagraph, usize), DocumentError> {
        match self.hidden_comment_place() {
            Some(place) => place,
            None => Ok((CommentParagraph::Body(self.caret.paragraph), self.caret.byte)),
        }
    }

    /// The equation 수식 고치기 works on: the chosen one, or the one right at the caret.
    pub(crate) fn equation_target(&self) -> Option<EquationTarget> {
        let (path, place) = match self.selected_object() {
            Some(object) if object.kind == PageObjectKind::Equation => (object.path, None),
            Some(_) => return None,
            None => {
                let (place, byte) = self.caret_place().ok()?;
                let path = self.editor.equations_at(self.version, &place, byte).into_iter().next_back()?;
                (path, Some((place, byte)))
            }
        };
        let script = self.editor.equation_script(self.version, &path)?;
        Some(EquationTarget { version: self.version, path, script, place })
    }

    /// The equation right at `byte` of `place`.
    pub(crate) fn equation_beside(&self, place: &CommentParagraph, byte: usize) -> Option<EquationTarget> {
        let path = self.editor.equations_at(self.version, place, byte).into_iter().next_back()?;
        let script = self.editor.equation_script(self.version, &path)?;
        Some(EquationTarget { version: self.version, path, script, place: Some((place.clone(), byte)) })
    }

    /// The chosen or neighbouring equation takes `script`, or goes away with `None`, as one undo
    /// step. A chosen one stays chosen; the caret stays where it was.
    pub(crate) fn change_equation(&mut self, target: &EquationTarget, script: Option<&str>) -> Result<bool, DocumentError> {
        if self.version != target.version || self.content_read_only() {
            return Err(DocumentError::StaleVersion);
        }
        let _source = self.hold_text_box_edit_source(target.version)?;
        self.editor.check_document_edit_policy(target.version)?;
        let updated = self.editor.set_equation_script(target.version, &target.path, script)?;
        if updated == target.version {
            return Ok(false);
        }
        self.cancel_pending_input();
        match &target.place {
            Some((paragraph, byte)) => {
                let here = HiddenCommentAddress { paragraph: paragraph.clone(), control: 0, byte: *byte };
                self.return_to_hidden_comment(&here, updated);
            }
            None => {
                self.refresh_story_page(updated);
                self.clear_pointer_object_focus();
                if script.is_some() {
                    self.select_object(&target.path);
                }
            }
        }
        Ok(true)
    }

    /// Where 수식 편집기 puts a new equation: the caret anywhere text goes.
    pub(crate) fn equation_place(&self) -> Option<(DocumentVersion, CommentParagraph, usize)> {
        if self.block_selection_active() || self.content_read_only() || self.has_rectangle_focus()
            || self.has_picture_focus() || self.equation_focus.is_some() || self.inner_object_bounds().is_some()
            || self.has_box_selection() || self.editor.check_document_edit_policy(self.version).is_err()
        {
            return None;
        }
        let (place, byte) = self.caret_place().ok()?;
        Some((self.version, place, byte))
    }

    /// A new equation at `byte` of `place`, as one undo step; the caret stays there.
    pub(crate) fn insert_equation_at(
        &mut self, version: DocumentVersion, place: CommentParagraph, byte: usize, script: &str,
    ) -> Result<(), DocumentError> {
        if version != self.version {
            return Err(DocumentError::StaleVersion);
        }
        let _source = self.hold_text_box_edit_source(version)?;
        let (updated, control) = self.editor.insert_equation_in(version, &place, byte, script)?;
        self.cancel_pending_input();
        self.return_to_hidden_comment(&HiddenCommentAddress { paragraph: place, control, byte }, updated);
        Ok(())
    }
}
