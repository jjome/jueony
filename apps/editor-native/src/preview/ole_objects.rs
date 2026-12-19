//! OLE objects chosen with the pointer: the program that made one edits it (두 번 누르기, 개체 >
//! 편집), and 개체 속성 sizes it.
use super::*;

impl Preview {
    /// The OLE object chosen with the pointer, while that choice stands: the same version, page
    /// and caret, and no block.
    pub(crate) fn selected_ole_object(&self) -> Option<jueony_editor_native::PageOleObject> {
        let (version, page_index, owner, caret) = self.ole_focus?;
        let page = self.page()?;
        if version != self.version || page_index != page.index || caret != self.caret || self.has_body_span() {
            return None;
        }
        page.ole_objects.iter().find(|ole| ole.owner == owner).copied()
    }

    /// The chosen OLE object with its storage, size and display.
    pub(crate) fn selected_ole_storage(&self) -> Option<jueony_editor_native::BodyOleObject> {
        let selected = self.selected_ole_object()?;
        self.editor.body_ole_objects(self.version).ok()?.into_iter().find(|object| object.owner == selected.owner)
    }

    /// Every OLE object directly in the body.
    pub(crate) fn body_ole_objects(&self) -> Vec<jueony_editor_native::BodyOleObject> {
        self.editor.body_ole_objects(self.version).unwrap_or_default()
    }

    fn refresh_ole_page(&mut self, owner: BodyObjectAddress, updated: DocumentVersion) {
        self.refresh_story_page(updated);
        let caret = self.caret;
        self.ole_focus = self.page().filter(|page| page.ole_objects.iter().any(|ole| ole.owner == owner))
            .map(|page| (updated, page.index, owner, caret));
    }

    /// OLE 개체 고치기: the object at `owner` keeps the storage its program saved, at
    /// `width`×`height` HWP units, and stays chosen.
    pub(crate) fn replace_ole_object(&mut self, owner: BodyObjectAddress, storage: &[u8], width: u32, height: u32) -> Result<(), DocumentError> {
        let updated = self.editor.replace_ole_object(self.version, owner, storage, width, height)?;
        self.cancel_pending_input();
        self.refresh_ole_page(owner, updated);
        Ok(())
    }

    /// 원본 변경 and 연결 끊기: the object keeps its size and takes `storage`, linked or embedded.
    pub(crate) fn relink_ole_object(
        &mut self, object: &jueony_editor_native::BodyOleObject, storage: &[u8], icon: bool, link: bool,
    ) -> Result<(), DocumentError> {
        let updated = self.editor.relink_ole_object(self.version, object.owner, storage, object.width, object.height, icon, link)?;
        self.cancel_pending_input();
        self.refresh_ole_page(object.owner, updated);
        Ok(())
    }

    /// The 개체 속성 of the chosen OLE object, with its owner.
    pub(crate) fn selected_ole_frame(&self) -> Option<(BodyObjectAddress, jueony_editor_native::OleFrame)> {
        let selected = self.selected_ole_object()?;
        let frame = self.editor.ole_object_frame(self.version, selected.owner).ok()?;
        Some((selected.owner, frame))
    }

    /// 개체 속성's 설정: the object at `owner` takes `frame` and stays chosen.
    pub(crate) fn set_ole_object_frame(&mut self, owner: BodyObjectAddress, frame: &jueony_editor_native::OleFrame) -> Result<bool, DocumentError> {
        let updated = self.editor.set_ole_object_frame(self.version, owner, frame)?;
        if updated == self.version {
            return Ok(false);
        }
        self.cancel_pending_input();
        self.refresh_ole_page(owner, updated);
        Ok(true)
    }

    /// 개체 속성: the object at `owner` takes `width`×`height` HWP units and stays chosen.
    pub(crate) fn resize_ole_object(&mut self, owner: BodyObjectAddress, width: u32, height: u32) -> Result<(), DocumentError> {
        let updated = self.editor.resize_ole_object(self.version, owner, width, height)?;
        self.cancel_pending_input();
        self.refresh_ole_page(owner, updated);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview_with_object(name: &str, icon: bool) -> (Preview, crate::ole_insert::OleEmbedding) {
        let folder = std::env::temp_dir().join(format!("jueony-ole-objects-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("embedded.txt");
        std::fs::write(&path, "개체").unwrap();
        let embedded = crate::ole_insert::embed_file(&path, icon);
        let _ = std::fs::remove_dir_all(&folder);
        let embedded = embedded.unwrap();
        let mut preview = Preview::new().unwrap();
        for ch in "앞뒤".chars() {
            assert!(preview.insert_character(ch));
        }
        preview.caret.byte = "앞".len();
        assert_eq!(preview.insert_ole_object(&embedded.storage, embedded.width, embedded.height, icon, embedded.link), Ok(()));
        (preview, embedded)
    }

    /// Clicks the middle of the page's only OLE object.
    fn choose_object(preview: &mut Preview) -> jueony_editor_native::PageOleObject {
        let ole = *preview.page().expect("a page").ole_objects.first().expect("the object on the page");
        let (x, y) = (ole.bounds.x + ole.bounds.width / 2.0, ole.bounds.y + ole.bounds.height / 2.0);
        assert!(preview.begin_text_drag(x, y).is_some());
        ole
    }

    /// Writes an HWP holding a bitmap linked through Paint, for opening in Hangul. Runs only when
    /// JUEONY_OLE_LINK_SAMPLE names the output file.
    #[test]
    fn write_a_linked_object_sample_for_hangul() {
        let Some(out) = std::env::var_os("JUEONY_OLE_LINK_SAMPLE") else { return };
        let out = std::path::PathBuf::from(out);
        let path = out.with_extension("bmp");
        std::fs::write(&path, crate::ole_insert::tests::bitmap(0, 128, 0)).unwrap();
        let linked = crate::ole_insert::link_file(&path).unwrap();
        let mut preview = Preview::new().unwrap();
        for ch in "연결".chars() {
            assert!(preview.insert_character(ch));
        }
        assert_eq!(preview.insert_ole_object(&linked.storage, linked.width, linked.height, false, true), Ok(()));
        let bytes = preview.editor.encode_document(preview.version, jueony_editor_native::DocumentFormat::Hwp).unwrap();
        std::fs::write(&out, bytes).unwrap();
    }

    #[test]
    fn the_property_dialog_frame_changes_the_chosen_object() {
        let (mut preview, _) = preview_with_object("frame", false);
        let ole = choose_object(&mut preview);
        let (owner, frame) = preview.selected_ole_frame().expect("its 개체 속성");
        assert_eq!(owner, ole.owner);
        let edited = jueony_editor_native::OleFrame {
            locked: true, numbering: 1, description: "설명".to_owned(), margin: [100, 100, 200, 200], ..frame.clone()
        };
        assert_eq!(preview.set_ole_object_frame(owner, &edited), Ok(true));
        assert_eq!(preview.selected_ole_frame().map(|(_, frame)| frame), Some(edited.clone()), "still chosen, with the new frame");
        assert_eq!(preview.set_ole_object_frame(owner, &edited), Ok(false), "the same frame again changes nothing");
    }

    #[test]
    fn a_click_chooses_the_object_and_moving_the_caret_lets_it_go() {
        let (mut preview, embedded) = preview_with_object("click", false);
        let ole = choose_object(&mut preview);
        assert_eq!(preview.selected_ole_object(), Some(ole));
        let stored = preview.selected_ole_storage().expect("its storage");
        assert_eq!((stored.storage == embedded.storage, stored.width, stored.height, stored.icon), (true, embedded.width, embedded.height, false));
        preview.caret.byte = "앞뒤".len();
        assert_eq!(preview.selected_ole_object(), None, "the caret moved away");
    }

    #[test]
    fn an_edited_object_keeps_its_new_storage_and_size_and_stays_chosen() {
        let (mut preview, embedded) = preview_with_object("edit", false);
        let ole = choose_object(&mut preview);
        // What the program saved: here the same object loaded, saved and drawn again.
        let changed = crate::ole_insert::refresh(&embedded.storage).unwrap();
        preview.replace_ole_object(ole.owner, &changed.storage, embedded.width * 2, embedded.height * 2).unwrap();
        assert!(preview.selected_ole_object().is_some(), "still chosen");
        let stored = preview.selected_ole_storage().unwrap();
        assert_eq!((stored.storage == changed.storage, stored.width, stored.height), (true, embedded.width * 2, embedded.height * 2));
        preview.resize_ole_object(ole.owner, 5000, 3000).unwrap();
        let stored = preview.selected_ole_storage().unwrap();
        assert_eq!((stored.width, stored.height), (5000, 3000));
        // Both saves keep the program's storage and the size 개체 속성 gave.
        for format in [jueony_editor_native::DocumentFormat::Hwp, jueony_editor_native::DocumentFormat::Hwpx] {
            let bytes = preview.editor.encode_document(preview.version, format).unwrap();
            let reopened = Preview::new_reviewed_document_copy(&bytes, format).unwrap();
            let objects = reopened.editor.body_ole_objects(reopened.version).unwrap();
            assert_eq!((objects.len(), objects[0].width, objects[0].storage == changed.storage), (1, 5000, true), "{format:?}");
        }
    }

    #[test]
    fn an_object_put_in_as_an_icon_is_kept_as_one() {
        let (preview, embedded) = preview_with_object("icon", true);
        let objects = preview.editor.body_ole_objects(preview.version).unwrap();
        assert_eq!((objects.len(), objects[0].icon, objects[0].storage == embedded.storage), (1, true, true));
        let page = preview.page().unwrap();
        assert!(page.pictures.iter().any(|picture| picture.owner.is_none() && picture.png.starts_with(&[0x89, b'P', b'N', b'G'])),
            "the icon drawn on the page");
        let bytes = preview.editor.encode_document(preview.version, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
        let reopened = Preview::new_reviewed_document_copy(&bytes, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
        assert!(reopened.editor.body_ole_objects(reopened.version).unwrap()[0].icon);
    }

    #[test]
    fn a_linked_object_stays_linked_and_names_its_file_after_saving() {
        let folder = std::env::temp_dir().join(format!("jueony-ole-objects-link-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("linked.txt");
        std::fs::write(&path, "연결").unwrap();
        let linked = crate::ole_insert::link_file(&path);
        let linked = linked.unwrap();
        let mut preview = Preview::new().unwrap();
        for ch in "앞뒤".chars() {
            assert!(preview.insert_character(ch));
        }
        preview.caret.byte = "앞".len();
        assert_eq!(preview.insert_ole_object(&linked.storage, linked.width, linked.height, linked.icon, linked.link), Ok(()));
        for format in [jueony_editor_native::DocumentFormat::Hwp, jueony_editor_native::DocumentFormat::Hwpx] {
            let bytes = preview.editor.encode_document(preview.version, format).unwrap();
            let reopened = Preview::new_reviewed_document_copy(&bytes, format).unwrap();
            let objects = reopened.editor.body_ole_objects(reopened.version).unwrap();
            assert!(objects.len() == 1 && objects[0].link && objects[0].icon, "{format:?}");
            // 두 번 누르기 opens this file.
            assert_eq!(crate::ole_insert::link_source(&objects[0].storage).as_deref(), path.to_str(), "{format:?}");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
}
