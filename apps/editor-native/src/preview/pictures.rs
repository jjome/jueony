//! 그림 넣기·바꾸기·연결·용량 줄이기, 동영상 and 그리기마당 on the shown document.

use super::{Preview, document_page, first_page};
use jueony_editor_native::picture_edits::{
    DocumentPicture, DrawingPiece, PictureEdit, PictureFile, PictureInsertion, PictureQuery, PictureStorageChange, PictureVideoInfo,
};
use jueony_editor_native::{BodyObjectAddress, DocumentError, EditReceipt, SectionPageSetup, TextPosition};

impl Preview {
    /// The one object chosen on the page, of any kind.
    pub(crate) fn chosen_object(&self) -> Option<BodyObjectAddress> {
        self.selected_ole_object().map(|ole| ole.owner).or_else(|| if self.cell_has_focus() { None } else { self.caption_target() })
    }

    /// 개체를 고른 채 넣기: lets go of a chosen object and puts the caret in its paragraph, where
    /// Hangul puts what is inserted then. Nothing chosen leaves everything as it was.
    pub(crate) fn release_object_for_insertion(&mut self) {
        let Some(owner) = self.chosen_object().or_else(|| self.boxed_owners().first().copied()) else { return };
        self.clear_pointer_object_focus();
        self.clear_box_selection();
        let caret = TextPosition { paragraph: owner.anchor, byte: 0 };
        if self.set_pointer_selection(caret, caret).is_none() {
            // A paragraph of objects only may take no pointer caret; its start still takes objects.
            self.caret = caret;
            self.selection.clear();
        }
    }

    /// Where a picture goes in and the page it goes on.
    pub(crate) fn object_insertion(&self) -> Result<(TextPosition, SectionPageSetup), DocumentError> {
        if !self.can_insert_document() {
            return Err(DocumentError::Unsupported);
        }
        Ok((self.caret, self.editor.section_page_setup(self.version, self.caret.paragraph.section)?))
    }

    fn run_picture_edit(&mut self, edit: &PictureEdit, caret: TextPosition) -> Result<(), DocumentError> {
        let version = self.editor.edit_pictures(self.version, edit)?;
        self.cancel_pending_input();
        self.clear_box_selection();
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }

    /// Puts the pictures in at the caret as one edit.
    pub(crate) fn insert_pictures(&mut self, pictures: Vec<PictureInsertion>) -> Result<(), DocumentError> {
        let (at, _) = self.object_insertion()?;
        self.run_picture_edit(&PictureEdit::Insert { at, pictures }, at)
    }

    /// 마우스로 크기 지정: the picture goes where it was dragged, anchored to the paragraph there.
    pub(crate) fn insert_dragged_picture(&mut self, mut picture: PictureInsertion, from: (f64, f64), to: (f64, f64)) -> Result<(), DocumentError> {
        self.anchor_at(from);
        let ((width, height), offset) = super::drawn_text_box::drawn_box(from, to);
        // A click without a drag keeps the picture's own size there.
        if (width, height) != super::drawn_text_box::CLICK_SIZE {
            picture.size = (width, height);
        }
        picture.inline = false;
        picture.paper_offset = Some(offset);
        self.insert_pictures(vec![picture])
    }

    fn anchor_at(&mut self, point: (f64, f64)) {
        if let Some(hit) = self.body_hit(point.0, point.1) {
            let anchor = TextPosition { paragraph: hit.paragraph, byte: 0 };
            let _ = self.set_pointer_selection(anchor, anchor);
        }
    }

    /// The picture chosen on the page.
    pub(crate) fn chosen_picture(&self) -> Option<DocumentPicture> {
        let owner = self.chosen_object()?;
        self.document_pictures().into_iter().find(|picture| picture.owner == Some(owner))
    }

    pub(crate) fn document_pictures(&self) -> Vec<DocumentPicture> {
        self.editor.document_pictures(self.version).unwrap_or_default()
    }

    /// The page a picture is on, from 1.
    pub(crate) fn picture_page(&self, picture: &DocumentPicture) -> Option<u32> {
        self.editor.caret_rect(self.version, TextPosition { paragraph: picture.anchor, byte: 0 }).ok().map(|rect| rect.page_index + 1)
    }

    /// 이동 in 그림 정보: shows the picture's page with the caret in its paragraph.
    pub(crate) fn show_picture_page(&mut self, picture: &DocumentPicture) {
        let caret = TextPosition { paragraph: picture.anchor, byte: 0 };
        let index = self.picture_page(picture).map_or(0, |page| page - 1);
        self.clear_pointer_object_focus();
        self.clear_box_selection();
        self.cell_focus = None;
        self.caret = caret;
        self.selection.clear();
        self.page = document_page(&self.editor, self.version, index).or_else(|_| first_page(&self.editor, self.version)).ok();
        if let Some(owner) = picture.owner {
            self.choose_picture_again(owner);
        }
    }

    /// A caption of `text` on the body object at `owner`, as one edit.
    pub(crate) fn caption_object(&mut self, owner: BodyObjectAddress, text: &str) -> Result<(), DocumentError> {
        let version = self.editor.create_object_caption(self.version, owner, text)?;
        let caret = self.caret;
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }

    pub(crate) fn picture_bytes(&self, asset: u16) -> Option<Vec<u8>> {
        self.editor.picture_query(self.version, PictureQuery::Asset(asset)).ok()
    }

    /// 그림 바꾸기 on the chosen picture, which keeps its frame and stays chosen.
    pub(crate) fn replace_chosen_picture(&mut self, owner: BodyObjectAddress, file: PictureFile) -> Result<(), DocumentError> {
        let caret = self.caret;
        self.run_picture_edit(&PictureEdit::Replace { owner, file }, caret)?;
        self.choose_picture_again(owner);
        Ok(())
    }

    pub(crate) fn choose_picture_again(&mut self, owner: BodyObjectAddress) {
        self.picture_focus = self.page().filter(|page| page.pictures.iter().any(|picture| picture.owner == Some(owner)))
            .map(|page| (self.version, page.index, owner));
    }

    /// Embeds, links or resamples pictures as one edit; a chosen picture stays chosen.
    pub(crate) fn change_picture_storage(&mut self, changes: Vec<PictureStorageChange>) -> Result<(), DocumentError> {
        let (caret, chosen) = (self.caret, self.chosen_object());
        self.run_picture_edit(&PictureEdit::Storage(changes), caret)?;
        if let Some(owner) = chosen {
            self.choose_picture_again(owner);
        }
        Ok(())
    }

    /// 연결 그림 새로 고침: reads every linked picture's file again. Not an edit.
    pub(crate) fn refresh_linked_pictures(&mut self) -> Result<(usize, Vec<String>), DocumentError> {
        self.read_linked_pictures(true)
    }

    fn read_linked_pictures(&mut self, again: bool) -> Result<(usize, Vec<String>), DocumentError> {
        let folder = self.file_path().and_then(|path| path.parent()).map(std::path::Path::to_path_buf);
        let outcome = self.editor.refresh_linked_pictures(self.version, folder.as_deref(), again)?;
        if outcome.0 > 0 {
            let index = self.page().map_or(0, |page| page.index);
            self.page = document_page(&self.editor, self.version, index).or_else(|_| first_page(&self.editor, self.version)).ok();
        }
        Ok(outcome)
    }

    /// After opening a file: linked pictures not at their path are looked for beside the document,
    /// as Hangul does.
    pub(super) fn read_pictures_beside_document(&mut self) {
        let _ = self.read_linked_pictures(false);
    }

    /// 그리기마당에 등록: the chosen object alone, as an HWPX.
    pub(crate) fn chosen_piece(&self) -> Option<Vec<u8>> {
        self.editor.picture_query(self.version, PictureQuery::Piece(self.chosen_object()?)).ok()
    }

    /// 그림 파일로 저장: the chosen object as an SVG.
    pub(crate) fn chosen_object_svg(&self) -> Option<Vec<u8>> {
        self.editor.picture_query(self.version, PictureQuery::Svg(self.chosen_object()?)).ok()
    }

    /// Paper offset of something put in without a drag: just under the caret's line.
    fn offset_under_caret(&self) -> (u32, u32) {
        let unit = |dips: f64| (dips.max(0.0) * 75.0).round() as u32;
        self.editor.caret_rect(self.version, self.caret).map_or((8504, 8504), |caret| (unit(caret.x), unit(caret.y + caret.height + 4.0)))
    }

    /// 그리기마당 넣기 of a registered piece, under the caret's line or where it was clicked.
    pub(crate) fn insert_piece(&mut self, bytes: Vec<u8>, point: Option<(f64, f64)>) -> Result<(), DocumentError> {
        if let Some(point) = point {
            self.anchor_at(point);
        }
        let (at, _) = self.object_insertion()?;
        let offset = point.map_or_else(|| self.offset_under_caret(), |point| super::drawn_text_box::drawn_box(point, point).1);
        self.run_picture_edit(&PictureEdit::Piece { at, bytes, paper_offset: Some(offset) }, at)
    }

    /// 그리기마당 넣기 of one of Jueony's own outlines, at the size dragged or its usual one.
    pub(crate) fn insert_drawing(&mut self, mut piece: DrawingPiece, drag: Option<((f64, f64), (f64, f64))>) -> Result<(), DocumentError> {
        if let Some((from, _)) = drag {
            self.anchor_at(from);
        }
        let (at, _) = self.object_insertion()?;
        match drag {
            Some((from, to)) => {
                let (size, offset) = super::drawn_text_box::drawn_box(from, to);
                if size != super::drawn_text_box::CLICK_SIZE {
                    piece.size = size;
                }
                piece.paper_offset = offset;
            }
            None => piece.paper_offset = self.offset_under_caret(),
        }
        self.run_picture_edit(&PictureEdit::Drawing { at, piece }, at)
    }

    /// The video of the chosen picture.
    pub(crate) fn chosen_video(&self) -> Option<PictureVideoInfo> {
        self.chosen_picture()?.video
    }
}
