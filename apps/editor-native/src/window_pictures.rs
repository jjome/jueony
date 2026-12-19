//! 그림 넣기·바꾸기·저장하기·용량 줄이기, 연결 그림, 스크린 샷, 그리기마당, 동영상·소리 and the
//! licence marks, from the window.
use super::*;
use crate::picture_files::{self, InsertOptions};
use crate::picture_reduce::{self, ReduceNow, ReduceSettings};
use crate::{drawing_gallery, licence_mark, object_image, picture_form, video_insert};
use crate::drawing_gallery::GalleryChoice;
use crate::picture_info_dialog::{PictureInfoAction, PictureRow};
use jueony_editor_native::picture_edits::{
    DocumentPicture, DrawingPiece, PictureFile, PictureInsertion, PictureStorageChange, PictureVideo, PictureVideoInfo,
};

/// What goes in where the person drags next (마우스로 크기 지정, 그리기마당).
enum PendingObject {
    Picture(Box<PictureInsertion>),
    Drawing(DrawingPiece),
    Piece(Vec<u8>),
}

thread_local! {
    static PENDING: std::cell::RefCell<Option<PendingObject>> = const { std::cell::RefCell::new(None) };
}

/// Gives up what waited for a drag.
pub(super) fn forget_pending_object() {
    PENDING.take();
}

const NO_PLACE: &str = "그림은 본문의 캐럿 자리에 넣습니다. 블록을 풀고 본문에 캐럿을 두세요.";

fn file_stem(path: &Path) -> String {
    path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

impl WindowState {
    /// Runs `dialog` as the window's one modal prompt and gives the focus back.
    fn picture_prompt<Outcome>(&self, hwnd: HWND, dialog: impl FnOnce() -> Outcome) -> Outcome {
        self.file_prompt.set(true);
        let outcome = dialog();
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        outcome
    }

    /// Whether a picture command can start now.
    fn picture_command_ready(&self, hwnd: HWND, edits: bool) -> bool {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return false;
        }
        if edits && !self.active_document_allows_cell_edit() {
            self.set_notice(hwnd, "보호된 문서는 고칠 수 없습니다.");
            return false;
        }
        true
    }

    /// After an edit: the caret's input session and the page follow it.
    fn picture_edited(&self, hwnd: HWND, notice: Option<String>) {
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        if let Some(notice) = notice {
            self.set_notice(hwnd, notice);
        }
    }

    /// The place something goes in, after letting go of a chosen object.
    fn picture_place(&self, hwnd: HWND) -> Option<jueony_editor_native::SectionPageSetup> {
        self.preview.borrow_mut().release_object_for_insertion();
        let place = self.preview.borrow().object_insertion();
        match place {
            Ok((_, setup)) => Some(setup),
            Err(_) => {
                self.set_notice(hwnd, NO_PLACE);
                None
            }
        }
    }

    /// 그림 넣기 (Ctrl+N,I): one or more files with 문서에 포함, 글자처럼 취급, 마우스로 크기 지정 and
    /// 파일 이름을 캡션으로.
    pub(super) fn insert_picture_files(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, true) || self.picture_place(hwnd).is_none() {
            return;
        }
        let tab = self.active_document_tab();
        let chosen = self.picture_prompt(hwnd, || picture_files::choose_pictures(hwnd));
        let (paths, options) = match chosen {
            Ok(Some(chosen)) => chosen,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        if tab != self.active_document_tab() {
            return self.set_notice(hwnd, "그림을 고르는 동안 문서 탭이 바뀌어 넣지 않았습니다.");
        }
        self.insert_picture_paths(hwnd, &paths, options);
    }

    fn insert_picture_paths(&self, hwnd: HWND, paths: &[PathBuf], options: InsertOptions) {
        let Some(setup) = self.picture_place(hwnd) else { return };
        let mut pictures = Vec::new();
        for path in paths {
            match picture_files::load_picture(path, !options.embed) {
                Ok(file) => {
                    let size = picture_files::page_size(file.pixels, &setup);
                    pictures.push(PictureInsertion {
                        file: picture_reduce::reduce_new(file, size), size, inline: options.inline, paper_offset: None,
                        caption: options.caption.then(|| file_stem(path)), video: None,
                    });
                }
                Err(message) => return self.set_notice(hwnd, message),
            }
        }
        self.put_pictures(hwnd, pictures, options.drag);
    }

    /// Puts pictures in at the caret, or with `drag` the one picture where it is dragged.
    fn put_pictures(&self, hwnd: HWND, mut pictures: Vec<PictureInsertion>, drag: bool) {
        if pictures.is_empty() {
            return;
        }
        if drag && pictures.len() == 1 {
            return self.wait_for_object_drag(hwnd, PendingObject::Picture(Box::new(pictures.remove(0))));
        }
        let count = pictures.len();
        let result = self.preview.borrow_mut().insert_pictures(pictures);
        match result {
            Ok(()) => self.picture_edited(hwnd, (count > 1).then(|| format!("그림 {count}개를 넣었습니다."))),
            Err(DocumentError::ProtectedDocument) => self.set_notice(hwnd, "보호된 문서에는 그림을 넣을 수 없습니다."),
            Err(_) => self.set_notice(hwnd, "이 자리에는 그림을 넣을 수 없습니다."),
        }
    }

    fn wait_for_object_drag(&self, hwnd: HWND, object: PendingObject) {
        self.begin_text_box_draw_mode(hwnd);
        if window_draw_text_box::text_box_draw_mode() {
            PENDING.set(Some(object));
            self.set_notice(hwnd, "쪽 위를 끌어 크기를 정하세요. 누르기만 하면 기본 크기로 넣고, Esc를 누르면 그만둡니다.");
        }
    }

    /// The drag the cross pointer waited for is over; false when a 글상자 was being drawn.
    pub(super) fn finish_object_drag(&self, hwnd: HWND, from: (f64, f64), to: (f64, f64)) -> bool {
        let Some(object) = PENDING.take() else { return false };
        let result = {
            let mut preview = self.preview.borrow_mut();
            match object {
                PendingObject::Picture(picture) => preview.insert_dragged_picture(*picture, from, to),
                PendingObject::Drawing(piece) => preview.insert_drawing(piece, Some((from, to))),
                PendingObject::Piece(bytes) => preview.insert_piece(bytes, Some(from)),
            }
        };
        match result {
            Ok(()) => self.picture_edited(hwnd, None),
            Err(_) => self.set_notice(hwnd, "이 자리에는 개체를 넣을 수 없습니다."),
        }
        true
    }

    fn chosen_picture_or_notice(&self, hwnd: HWND) -> Option<DocumentPicture> {
        let picture = self.preview.borrow().chosen_picture();
        if picture.is_none() {
            self.set_notice(hwnd, "본문의 그림 하나를 마우스로 눌러 선택하세요.");
        }
        picture
    }

    /// 그림 바꾸기: another file in the chosen picture's frame, with its properties.
    pub(super) fn replace_selected_picture(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, true) {
            return;
        }
        let Some(picture) = self.chosen_picture_or_notice(hwnd) else { return };
        self.replace_picture(hwnd, &picture);
    }

    fn replace_picture(&self, hwnd: HWND, picture: &DocumentPicture) {
        let Some(owner) = picture.owner else {
            // A picture in a cell or a group: its stored picture changes, its frame stays.
            let Some(file) = self.pick_picture_file(hwnd, "그림 바꾸기", false) else { return };
            let old_pixels = self.stored_pixels(picture);
            let change = PictureStorageChange::Resample {
                asset: picture.asset, bytes: file.bytes, extension: file.extension, old_pixels, pixels: file.pixels, cropped: true,
            };
            return self.change_storage(hwnd, vec![change], "그림을 바꿨습니다.".to_owned());
        };
        let linked = picture.link.is_some();
        let Some(file) = self.pick_picture_file(hwnd, "그림 바꾸기", linked) else { return };
        let result = self.preview.borrow_mut().replace_chosen_picture(owner, file);
        match result {
            Ok(()) => self.picture_edited(hwnd, Some("그림을 바꿨습니다. 크기와 속성은 그대로입니다.".to_owned())),
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "문서가 바뀌어 그림을 바꾸지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "이 그림은 바꿀 수 없습니다."),
        }
    }

    fn pick_picture_file(&self, hwnd: HWND, title: &str, link: bool) -> Option<PictureFile> {
        let tab = self.active_document_tab();
        let path = match self.picture_prompt(hwnd, || picture_files::choose_picture(hwnd, title)) {
            Ok(path) => path?,
            Err(error) => {
                show_file_error(hwnd, &error.to_string());
                return None;
            }
        };
        if tab != self.active_document_tab() {
            self.set_notice(hwnd, "그림을 고르는 동안 문서 탭이 바뀌었습니다.");
            return None;
        }
        match picture_files::load_picture(&path, link) {
            Ok(file) => Some(file),
            Err(message) => {
                self.set_notice(hwnd, message);
                None
            }
        }
    }

    fn stored_pixels(&self, picture: &DocumentPicture) -> (u32, u32) {
        self.preview.borrow().picture_bytes(picture.asset)
            .and_then(|bytes| jueony_editor_native::Jueony::inline_picture_pixels(&bytes).ok()).unwrap_or((1, 1))
    }

    fn change_storage(&self, hwnd: HWND, changes: Vec<PictureStorageChange>, done: String) {
        if changes.is_empty() {
            return;
        }
        let result = self.preview.borrow_mut().change_picture_storage(changes);
        match result {
            Ok(()) => self.picture_edited(hwnd, Some(done)),
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "문서가 바뀌어 그림을 고치지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "이 그림의 저장 방식은 바꿀 수 없습니다."),
        }
    }

    /// 삽입 그림 저장하기: the chosen picture's own bytes as a file.
    pub(super) fn save_selected_picture(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, false) {
            return;
        }
        let Some(picture) = self.chosen_picture_or_notice(hwnd) else { return };
        if !self.plain_copy_allowed(hwnd) {
            return;
        }
        let Some(bytes) = self.preview.borrow().picture_bytes(picture.asset) else {
            return self.set_notice(hwnd, "그림의 원본을 읽을 수 없습니다.");
        };
        let extension = picture.extension.to_ascii_lowercase();
        let (name, spec) = (format!("{} 그림 (*.{extension})", extension.to_uppercase()), format!("*.{extension}"));
        let chosen = self.picture_prompt(hwnd, || {
            picture_files::choose_save(hwnd, "삽입 그림 저장하기", &format!("image{}", picture.asset), &[(name.as_str(), spec.as_str())])
        });
        match chosen {
            Ok(Some(path)) => match std::fs::write(&path, bytes) {
                Ok(()) => self.set_notice(hwnd, format!("그림을 저장했습니다: {}", path.display())),
                Err(error) => show_file_error(hwnd, &format!("그림을 저장할 수 없습니다. {error}")),
            },
            Ok(None) => {}
            Err(error) => show_file_error(hwnd, &error.to_string()),
        }
    }

    /// 모든 삽입 그림 저장하기: every embedded picture as 이름00001, 이름00002 … in one folder.
    pub(super) fn save_all_pictures(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, false) {
            return;
        }
        let pictures: Vec<DocumentPicture> = self.preview.borrow().document_pictures().into_iter().filter(|picture| picture.link.is_none()).collect();
        if pictures.is_empty() {
            return self.set_notice(hwnd, "이 문서에는 저장할 삽입 그림이 없습니다.");
        }
        if let Some(saved) = self.save_pictures_to_folder(hwnd, &pictures) {
            self.set_notice(hwnd, format!("그림 {}개를 저장했습니다.", saved.len()));
        }
    }

    /// Saves each stored picture once, numbered after the name chosen; the path each item got.
    fn save_pictures_to_folder(&self, hwnd: HWND, pictures: &[DocumentPicture]) -> Option<Vec<(u16, PathBuf)>> {
        if !self.plain_copy_allowed(hwnd) {
            return None;
        }
        let chosen = self.picture_prompt(hwnd, || picture_files::choose_save(hwnd, "모든 삽입 그림 저장하기 (이름 뒤에 번호가 붙습니다)", "image", &[("그림", "*.*")]));
        let base = match chosen {
            Ok(path) => path?,
            Err(error) => {
                show_file_error(hwnd, &error.to_string());
                return None;
            }
        };
        let (folder, stem) = (base.parent()?.to_path_buf(), file_stem(&base));
        let mut saved: Vec<(u16, PathBuf)> = Vec::new();
        let mut number = 0_u32;
        for picture in pictures {
            if saved.iter().any(|(asset, _)| *asset == picture.asset) {
                continue;
            }
            let Some(bytes) = self.preview.borrow().picture_bytes(picture.asset) else { continue };
            // A file already there is never written over.
            let path = loop {
                number += 1;
                let path = folder.join(format!("{stem}{number:05}.{}", picture.extension.to_ascii_lowercase()));
                if !path.exists() {
                    break path;
                }
            };
            if let Err(error) = std::fs::write(&path, bytes) {
                show_file_error(hwnd, &format!("그림을 저장할 수 없습니다. {error}"));
                return None;
            }
            saved.push((picture.asset, path));
        }
        Some(saved)
    }

    /// 용량 줄이기 설정.
    pub(super) fn reduce_pictures(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, true) {
            return;
        }
        let chosen = self.preview.borrow().chosen_picture();
        let outcome = self.picture_prompt(hwnd, || picture_reduce::choose(hwnd, chosen.is_some()));
        let Some((settings, now)) = outcome else { return };
        let pictures = match now {
            ReduceNow::Nothing => return self.set_notice(hwnd, "용량 줄이기 설정을 저장했습니다."),
            ReduceNow::Chosen => chosen.map(|picture| picture.asset).into_iter().collect::<Vec<u16>>(),
            ReduceNow::All => self.preview.borrow().document_pictures().iter().map(|picture| picture.asset).collect(),
        };
        let (changes, saved) = self.reductions(&pictures, settings);
        if changes.is_empty() {
            return self.set_notice(hwnd, "더 줄일 그림이 없습니다.");
        }
        let count = changes.len();
        self.change_storage(hwnd, changes, format!("그림 {count}개의 용량을 {} 줄였습니다.", picture_reduce::size_text(saved)));
    }

    fn reductions(&self, assets: &[u16], settings: ReduceSettings) -> (Vec<PictureStorageChange>, usize) {
        let preview = self.preview.borrow();
        let pictures = preview.document_pictures();
        let (mut changes, mut saved, mut seen) = (Vec::new(), 0_usize, Vec::new());
        for asset in assets {
            if seen.contains(asset) {
                continue;
            }
            seen.push(*asset);
            let uses: Vec<&DocumentPicture> = pictures.iter().filter(|picture| picture.asset == *asset).collect();
            let Some(bytes) = preview.picture_bytes(*asset) else { continue };
            if let Some(change) = picture_reduce::reduce(&uses, &bytes, settings) {
                if let PictureStorageChange::Resample { bytes: new, .. } = &change {
                    saved += bytes.len().saturating_sub(new.len());
                }
                changes.push(change);
            }
        }
        (changes, saved)
    }

    /// 저장할 때 모든 그림에 적용, before a save writes the document.
    pub(super) fn reduce_pictures_on_save(&self) {
        let settings = ReduceSettings::load();
        if !settings.on_save || !self.active_document_allows_cell_edit() || crate::phrases::preference(crate::phrases::KEEP_FINE_PICTURES) {
            return;
        }
        let assets: Vec<u16> = self.preview.borrow().document_pictures().iter().map(|picture| picture.asset).collect();
        let (changes, _) = self.reductions(&assets, settings);
        if !changes.is_empty() && self.preview.borrow_mut().change_picture_storage(changes).is_ok() {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
        }
    }

    /// After a document opened: its linked pictures that were not read follow 문서 보안 수준.
    pub(super) fn ask_linked_pictures(&self, hwnd: HWND) {
        use crate::security_level::{Act, Decision, levels};
        if cfg!(test) {
            return;
        }
        let unread: Vec<String> = {
            let preview = self.preview.borrow();
            preview.document_pictures().into_iter().filter(|picture| preview.picture_bytes(picture.asset).is_none())
                .filter_map(|picture| picture.link).collect()
        };
        let Some(first) = unread.first() else { return };
        let more = if unread.len() > 1 { format!(" 외 {}개", unread.len() - 1) } else { String::new() };
        match levels().decide(Act::OutsideObject) {
            Decision::Block => self.set_notice(hwnd, format!("문서 보안 수준이 높아 연결 그림을 읽지 않았습니다: {first}{more}")),
            Decision::Ask if self.security_allows(hwnd, Act::OutsideObject, &format!("연결 그림 {first}{more}")) => {
                let outcome = self.preview.borrow_mut().refresh_linked_pictures();
                if let Ok((_, missing)) = outcome && !missing.is_empty() {
                    self.set_notice(hwnd, format!("연결 그림 {}개는 파일을 찾지 못했습니다: {}", missing.len(), missing[0]));
                }
                invalidate(hwnd);
            }
            // At 낮음 every file there was read when the document opened.
            _ => {}
        }
    }

    /// 연결 그림 새로 고침.
    pub(super) fn refresh_linked_pictures(&self, hwnd: HWND) {
        if !self.security_allows(hwnd, crate::security_level::Act::OutsideObject, "연결 그림") {
            return;
        }
        if !self.picture_command_ready(hwnd, false) {
            return;
        }
        let outcome = self.preview.borrow_mut().refresh_linked_pictures();
        invalidate(hwnd);
        self.set_notice(hwnd, match outcome {
            Ok((0, missing)) if missing.is_empty() => "이 문서에는 연결 그림이 없습니다.".to_owned(),
            Ok((read, missing)) if missing.is_empty() => format!("연결 그림 {read}개를 새로 고쳤습니다."),
            Ok((read, missing)) => format!("연결 그림 {read}개를 새로 고쳤고 {}개는 파일을 찾지 못했습니다: {}", missing.len(), missing[0]),
            Err(_) => "연결 그림을 새로 고칠 수 없습니다.".to_owned(),
        });
    }

    /// 문서에 포함 on the chosen linked picture.
    pub(super) fn embed_selected_picture(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, true) {
            return;
        }
        let Some(picture) = self.chosen_picture_or_notice(hwnd) else { return };
        if picture.link.is_none() {
            return self.set_notice(hwnd, "이미 문서에 포함된 그림입니다.");
        }
        self.embed_pictures(hwnd, &[picture]);
    }

    fn embed_pictures(&self, hwnd: HWND, pictures: &[DocumentPicture]) {
        let (mut changes, mut missing) = (Vec::new(), 0);
        let mut seen = Vec::new();
        for picture in pictures.iter().filter(|picture| picture.link.is_some()) {
            if seen.contains(&picture.asset) {
                continue;
            }
            seen.push(picture.asset);
            // The bytes drawn now: what the person sees is what goes in.
            match self.preview.borrow().picture_bytes(picture.asset) {
                Some(bytes) => changes.push(PictureStorageChange::Embed { asset: picture.asset, bytes, extension: picture.extension.clone() }),
                None => missing += 1,
            }
        }
        if changes.is_empty() {
            return self.set_notice(hwnd, "연결된 파일을 찾지 못해 문서에 넣지 못했습니다. 경로를 바꾼 뒤 다시 하세요.");
        }
        let done = if missing == 0 { format!("그림 {}개를 문서에 넣었습니다.", changes.len()) }
            else { format!("그림 {}개를 문서에 넣었고 {missing}개는 파일을 찾지 못했습니다.", changes.len()) };
        self.change_storage(hwnd, changes, done);
    }

    /// 그림 정보: the list with each picture's kind, page and path, and its buttons.
    pub(super) fn picture_information(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, false) {
            return;
        }
        let (pictures, rows, chosen) = {
            let preview = self.preview.borrow();
            let pictures = preview.document_pictures();
            if pictures.is_empty() {
                drop(preview);
                return self.set_notice(hwnd, "이 문서에는 그림이 없습니다.");
            }
            let owner = preview.chosen_object();
            let chosen = owner.and_then(|owner| pictures.iter().position(|picture| picture.owner == Some(owner)));
            let rows: Vec<PictureRow> = pictures.iter().enumerate().map(|(index, picture)| {
                let kind = if picture.link.is_some() { "연결" } else { "삽입" };
                let page = preview.picture_page(picture).map_or("-".to_owned(), |page| format!("{page}쪽"));
                let state = if picture.link.is_some() && picture.bytes == 0 { "파일 없음".to_owned() } else { picture_reduce::size_text(picture.bytes) };
                let video = if picture.video.is_some() { " · 동영상" } else { "" };
                PictureRow {
                    text: format!("그림 {} · {kind}({}){video} · {page} · {state}", index + 1, picture.extension.to_uppercase()),
                    linked: picture.link.is_some(),
                    path: picture.link.clone().unwrap_or_else(|| "문서에 포함된 그림입니다.".to_owned()),
                }
            }).collect();
            (pictures, rows, chosen)
        };
        let action = self.picture_prompt(hwnd, || crate::picture_info_dialog::show(hwnd, &rows, chosen));
        let Some(action) = action else { return };
        let edits = !matches!(action, PictureInfoAction::Refresh | PictureInfoAction::SaveList | PictureInfoAction::GoTo(_));
        if edits && !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 그림은 고칠 수 없습니다.");
        }
        let of = |rows: &[usize]| rows.iter().filter_map(|row| pictures.get(*row).cloned()).collect::<Vec<_>>();
        match action {
            PictureInfoAction::Embed(rows) => self.embed_pictures(hwnd, &of(&rows)),
            PictureInfoAction::SaveAndLink(rows) => self.link_saved_pictures(hwnd, &of(&rows)),
            PictureInfoAction::Replace(row) => {
                if let Some(picture) = pictures.get(row) {
                    self.replace_picture(hwnd, picture);
                }
            }
            PictureInfoAction::ChangePath(row) => {
                let Some(picture) = pictures.get(row) else { return };
                let Some(file) = self.pick_picture_file(hwnd, "그림 경로 바꾸기", true) else { return };
                let Some(path) = file.link else { return };
                let change = PictureStorageChange::Link { asset: picture.asset, path, bytes: file.bytes, extension: file.extension };
                self.change_storage(hwnd, vec![change], "그림 경로를 바꿨습니다.".to_owned());
            }
            PictureInfoAction::Refresh => self.refresh_linked_pictures(hwnd),
            PictureInfoAction::SaveList => self.save_picture_list(hwnd, &pictures),
            PictureInfoAction::GoTo(row) => {
                if let Some(picture) = pictures.get(row) {
                    self.preview.borrow_mut().show_picture_page(picture);
                    self.picture_edited(hwnd, None);
                }
            }
        }
    }

    /// 삽입 그림 저장하기 in 그림 정보: the pictures become files the document links to.
    fn link_saved_pictures(&self, hwnd: HWND, pictures: &[DocumentPicture]) {
        let Some(saved) = self.save_pictures_to_folder(hwnd, pictures) else { return };
        let changes: Vec<PictureStorageChange> = saved.iter().filter_map(|(asset, path)| {
            let bytes = self.preview.borrow().picture_bytes(*asset)?;
            Some(PictureStorageChange::Link {
                asset: *asset, path: path.to_string_lossy().into_owned(), bytes, extension: picture_files::extension(path),
            })
        }).collect();
        let done = format!("그림 {}개를 파일로 저장하고 연결했습니다.", changes.len());
        self.change_storage(hwnd, changes, done);
    }

    /// 그림 목록 저장: commas, tabs or spaces between the columns.
    fn save_picture_list(&self, hwnd: HWND, pictures: &[DocumentPicture]) {
        let filters = [("쉼표 구분 (*.csv)", "*.csv"), ("탭 구분 (*.txt)", "*.txt")];
        let path = match self.picture_prompt(hwnd, || picture_files::choose_save(hwnd, "그림 목록 저장", "그림 목록", &filters)) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let comma = picture_files::extension(&path) != "txt";
        let cell = |text: &str| if comma { format!("\"{}\"", text.replace('"', "\"\"")) } else { text.replace('\t', " ") };
        // The mark Excel needs to read Hangul in a CSV.
        let mut text = "\u{feff}".to_owned();
        let mut line = |cells: [&str; 4]| {
            text.push_str(&cells.map(cell).join(if comma { "," } else { "\t" }));
            text.push_str("\r\n");
        };
        line(["이름", "종류", "쪽", "경로"]);
        for (index, picture) in pictures.iter().enumerate() {
            let page = self.preview.borrow().picture_page(picture).map_or(String::new(), |page| page.to_string());
            line([&format!("그림 {}", index + 1), if picture.link.is_some() { "연결" } else { "삽입" }, &page, picture.link.as_deref().unwrap_or("")]);
        }
        match std::fs::write(&path, text) {
            Ok(()) => self.set_notice(hwnd, format!("그림 목록을 저장했습니다: {}", path.display())),
            Err(error) => show_file_error(hwnd, &format!("그림 목록을 저장할 수 없습니다. {error}")),
        }
    }

    /// 스크린 샷.
    pub(super) fn insert_screen_shot(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, true) {
            return;
        }
        let Some(setup) = self.picture_place(hwnd) else { return };
        let taken = self.picture_prompt(hwnd, || crate::screen_shot::take(hwnd));
        let shot = match taken {
            Ok(Some(shot)) => shot,
            Ok(None) => return,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let Some(file) = shot.picture.png().and_then(|png| picture_files::picture_from_bytes(png, "png")) else {
            return self.set_notice(hwnd, "화면 그림을 만들 수 없습니다.");
        };
        let size = picture_files::page_size((shot.picture.width, shot.picture.height), &setup);
        let picture = PictureInsertion { file: picture_reduce::reduce_new(file, size), size, inline: shot.inline, paper_offset: None, caption: None, video: None };
        self.put_pictures(hwnd, vec![picture], shot.drag);
    }

    /// 그리기마당.
    pub(super) fn open_drawing_gallery(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, true) || self.picture_place(hwnd).is_none() {
            return;
        }
        let choice = self.picture_prompt(hwnd, || drawing_gallery::choose(hwnd));
        match choice {
            Some(GalleryChoice::Outline(piece)) => self.wait_for_object_drag(hwnd, PendingObject::Drawing(piece)),
            Some(GalleryChoice::Piece(bytes)) => self.wait_for_object_drag(hwnd, PendingObject::Piece(bytes)),
            Some(GalleryChoice::ClipArt(path)) => {
                let options = InsertOptions { embed: true, inline: false, drag: true, caption: false };
                self.insert_picture_paths(hwnd, &[path], options);
            }
            None => {}
        }
    }

    /// 그리기마당에 등록: a picture goes to 내 클립아트, any other object to 내 그리기 조각.
    pub(super) fn register_drawing_piece(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, false) {
            return;
        }
        let Some(_) = self.preview.borrow().chosen_object() else {
            return self.set_notice(hwnd, "등록할 개체 하나를 선택하세요.");
        };
        if !self.plain_copy_allowed(hwnd) {
            return;
        }
        let picture = self.preview.borrow().chosen_picture().filter(|picture| picture.video.is_none());
        let title = if picture.is_some() { "클립아트 등록" } else { "그리기 조각 등록" };
        let name = match self.picture_prompt(hwnd, || crate::story_dialog::edit_single_line(hwnd, title, "등록할 이름", "새 개체")) {
            Ok(Some(name)) => name,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let registered = match picture {
            Some(picture) => self.preview.borrow().picture_bytes(picture.asset).ok_or("그림의 원본을 읽을 수 없습니다.".to_owned())
                .and_then(|bytes| drawing_gallery::register_clipart(&name, &picture.extension.to_ascii_lowercase(), &bytes)),
            None => {
                let (piece, svg) = {
                    let preview = self.preview.borrow();
                    (preview.chosen_piece(), preview.chosen_object_svg())
                };
                let thumbnail = svg.and_then(|svg| object_image::encode(&svg, "png"));
                piece.ok_or("이 개체는 등록할 수 없습니다.".to_owned())
                    .and_then(|piece| drawing_gallery::register_piece(&name, &piece, thumbnail.as_deref()))
            }
        };
        self.set_notice(hwnd, match registered {
            Ok(()) => "그리기마당에 등록했습니다.".to_owned(),
            Err(message) => message,
        });
    }

    /// 그림 파일로 저장: the chosen object drawn alone as a PNG, SVG, EMF, JPG or BMP.
    pub(super) fn save_object_as_picture(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, false) {
            return;
        }
        if self.preview.borrow().chosen_object().is_none() {
            return self.set_notice(hwnd, "그림 파일로 저장할 개체 하나를 선택하세요.");
        }
        if !self.plain_copy_allowed(hwnd) {
            return;
        }
        let Some(svg) = self.preview.borrow().chosen_object_svg() else {
            return self.set_notice(hwnd, "이 개체는 그림으로 저장할 수 없습니다.");
        };
        let filters = [("PNG (*.png)", "*.png"), ("SVG (*.svg)", "*.svg"), ("EMF (*.emf)", "*.emf"), ("JPG (*.jpg)", "*.jpg"), ("BMP (*.bmp)", "*.bmp")];
        let path = match self.picture_prompt(hwnd, || picture_files::choose_save(hwnd, "그림으로 저장하기", "개체", &filters)) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let extension = picture_files::extension(&path);
        let Some(bytes) = object_image::encode(&svg, &extension) else {
            return self.set_notice(hwnd, "PNG·SVG·EMF·JPG·BMP 가운데 하나로 저장하세요.");
        };
        match std::fs::write(&path, bytes) {
            Ok(()) => self.set_notice(hwnd, format!("개체를 그림으로 저장했습니다: {}", path.display())),
            Err(error) => show_file_error(hwnd, &format!("그림을 저장할 수 없습니다. {error}")),
        }
    }

    /// 동영상 넣기: a file kept in the document or linked, or a site's tag, shown by its poster.
    pub(super) fn insert_video(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, true) {
            return;
        }
        let Some(setup) = self.picture_place(hwnd) else { return };
        let Some(choice) = self.picture_prompt(hwnd, || video_insert::choose_video(hwnd)) else { return };
        let (video, poster, title, file) = match choice {
            video_insert::VideoChoice::File { path, embed, poster } => {
                let bytes = if embed {
                    match picture_files::read_file(&path, picture_files::MAX_FILE_BYTES) {
                        Ok(bytes) => bytes,
                        Err(message) => return self.set_notice(hwnd, format!("{message} 문서에 포함을 끄면 연결로 넣을 수 있습니다.")),
                    }
                } else {
                    Vec::new()
                };
                let link = (!embed).then(|| path.to_string_lossy().into_owned());
                let file = PictureFile { bytes, extension: picture_files::extension(&path), pixels: (0, 0), link };
                let title = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                (PictureVideo::File(file), poster, title, Some(path))
            }
            video_insert::VideoChoice::Web { tag, poster } => {
                let title = video_insert::web_address(&tag).unwrap_or_default();
                (PictureVideo::Web(tag), poster, title, None)
            }
        };
        let shown = match poster {
            Some(path) => match picture_files::load_picture(&path, false) {
                Ok(file) => Some(file),
                Err(message) => return self.set_notice(hwnd, message),
            },
            None => video_insert::poster(file.as_deref(), &title)
                .map(|(bytes, pixels)| PictureFile { bytes, extension: "png".to_owned(), pixels, link: None }),
        };
        let Some(shown) = shown else { return self.set_notice(hwnd, "동영상의 대표 그림을 만들 수 없습니다.") };
        let size = picture_files::page_size(shown.pixels, &setup);
        let picture = PictureInsertion { file: shown, size, inline: true, paper_offset: None, caption: None, video: Some(video) };
        let result = self.preview.borrow_mut().insert_pictures(vec![picture]);
        match result {
            Ok(()) => self.picture_edited(hwnd, Some("동영상을 넣었습니다. 두 번 누르면 재생합니다.".to_owned())),
            Err(_) => self.set_notice(hwnd, "이 자리에는 동영상을 넣을 수 없습니다."),
        }
    }

    /// 동영상 재생: the chosen video in the player Windows opens it with. A web video, and a file
    /// on another computer, are opened only after the person says so.
    pub(super) fn play_selected_video(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, false) {
            return;
        }
        let video = self.preview.borrow().chosen_video();
        let opened = match video {
            None => Err("재생할 동영상을 선택하세요.".to_owned()),
            Some(PictureVideoInfo::Web(tag)) => match video_insert::web_address(&tag) {
                None => Err("동영상 태그에서 주소를 찾을 수 없습니다.".to_owned()),
                Some(address) => {
                    let agreed = self.picture_prompt(hwnd, || {
                        picture_form::confirm(hwnd, "웹 동영상", &format!("이 문서의 동영상 주소를 브라우저로 엽니다. 열까요?\n\n{address}"))
                    });
                    if !agreed {
                        return;
                    }
                    video_insert::open_address(hwnd, &address).then_some(()).ok_or("브라우저를 열 수 없습니다.".to_owned())
                }
            },
            Some(PictureVideoInfo::File { link: Some(path), .. }) => {
                let place = Path::new(&path);
                let network = path.starts_with(r"\\");
                if network && !self.picture_prompt(hwnd, || {
                    picture_form::confirm(hwnd, "연결된 동영상", &format!("이 문서는 다른 컴퓨터의 파일을 가리킵니다. 열까요?\n\n{path}"))
                }) {
                    return;
                }
                // A document that moved keeps its video beside it.
                let beside = self.preview.borrow().file_path().and_then(Path::parent)
                    .zip(place.file_name()).map(|(folder, name)| folder.join(name));
                let found = if place.is_file() { place.to_path_buf() } else { beside.filter(|path| path.is_file()).unwrap_or_else(|| place.to_path_buf()) };
                video_insert::open_player(hwnd, &found)
            }
            Some(PictureVideoInfo::File { asset, extension, link: None }) => {
                let bytes = self.preview.borrow().picture_bytes(asset);
                bytes.ok_or("동영상을 읽을 수 없습니다.".to_owned())
                    .and_then(|bytes| video_insert::unpacked(&bytes, &extension))
                    .and_then(|path| video_insert::open_player(hwnd, &path))
            }
        };
        if let Err(message) = opened {
            self.set_notice(hwnd, message);
        }
    }

    /// 두 번 누르기 on a video plays it; false when the chosen object is no video.
    pub(super) fn double_click_video(&self, hwnd: HWND) -> bool {
        if !self.preview.try_borrow().is_ok_and(|preview| preview.chosen_video().is_some()) {
            return false;
        }
        self.cancel_text_drag(hwnd);
        // After the click's own message, so the pointer is released before the player opens.
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(hwnd), windows::Win32::UI::WindowsAndMessaging::WM_COMMAND, WPARAM(MenuCommand::PlayVideo as usize), LPARAM(0),
            )
        };
        true
    }

    /// 소리 넣기: the sound as an OLE object shown by its icon, as Hangul keeps one, with its
    /// 설명 as the caption.
    pub(super) fn insert_sound(&self, hwnd: HWND) {
        if !self.picture_command_ready(hwnd, true) || self.picture_place(hwnd).is_none() {
            return;
        }
        let Some(choice) = self.picture_prompt(hwnd, || video_insert::choose_sound(hwnd)) else { return };
        let made = if choice.embed { crate::ole_insert::embed_file(&choice.path, true) } else { crate::ole_insert::link_file(&choice.path) };
        let embedding = match made {
            Ok(embedding) => embedding,
            Err(_) => return self.set_notice(hwnd, "소리 개체를 만들 수 없습니다. 이 파일을 여는 프로그램이 있는지 확인하세요."),
        };
        let before = self.preview.borrow().body_ole_objects();
        let result = self.preview.borrow_mut().insert_ole_object(&embedding.storage, embedding.width, embedding.height, embedding.icon, embedding.link);
        if result.is_err() {
            return self.set_notice(hwnd, "이 자리에는 소리를 넣을 수 없습니다.");
        }
        let mut notice = "소리를 넣었습니다. 두 번 누르면 재생합니다.".to_owned();
        if !choice.description.is_empty() {
            let owner = self.preview.borrow().body_ole_objects().into_iter()
                .find(|object| object.storage == embedding.storage && !before.contains(object)).map(|object| object.owner);
            let captioned = owner.is_some_and(|owner| self.preview.borrow_mut().caption_object(owner, &choice.description).is_ok());
            if !captioned {
                notice = "소리를 넣었지만 설명은 달지 못했습니다.".to_owned();
            }
        }
        self.picture_edited(hwnd, Some(notice));
    }

    /// CCL and 공공누리: the mark drawn from the conditions, the text, or both.
    pub(super) fn insert_licence(&self, hwnd: HWND, choice: &licence_mark::LicenceChoice) {
        if choice.show != 1 {
            self.put_body_text(hwnd, &choice.text);
        }
        if choice.show == 2 {
            return;
        }
        let Some(setup) = self.picture_place(hwnd) else { return };
        let Some((png, size)) = licence_mark::png(&choice.label, &choice.terms) else {
            return self.set_notice(hwnd, "표시 그림을 만들 수 없습니다.");
        };
        let file = PictureFile { bytes: png, extension: "png".to_owned(), pixels: (size.0 * 4, size.1 * 4), link: None };
        let picture = PictureInsertion { file, size: picture_files::page_size(size, &setup), inline: true, paper_offset: None, caption: None, video: None };
        self.put_pictures(hwnd, vec![picture], false);
    }
}
