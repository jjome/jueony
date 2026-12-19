use super::*;

impl WindowState {
    pub(super) fn run_file_command(&self, hwnd: HWND, command: FileCommand) {
        // What is being typed in a memo box or form object belongs to the document first.
        self.finish_box_editor(hwnd);
        // A 숨은 설명 editing screen closes, as 닫기 does, before the document is saved, printed or
        // closed or another is shown.
        if super::window_hidden_comment::leaves_screen(&command) && !self.finish_hidden_comment_screen(hwnd) {
            return;
        }
        if command == FileCommand::EditTextBox && self.open_chosen_text_box(hwnd) {
            return;
        }
        if command == FileCommand::EditTextBox && self.group_text_highlight.borrow().is_some() {
            return self.edit_selected_group_text_line(hwnd);
        }
        if command == FileCommand::SavePasswordCopy && !self.tsf.try_borrow().is_ok_and(|tsf| {
            tsf.as_ref().is_none_or(|tsf| !tsf.lock_is_active() && tsf.document_change_ready())
        }) {
            return;
        }
        if command == FileCommand::Close {
            self.cancel_agent_review();
        }
        if command == FileCommand::Close && self.print_job.borrow().is_some() {
            self.preview.borrow_mut().show_notice("인쇄 큐 전송이 끝날 때까지 창을 유지합니다.");
            invalidate(hwnd);
            return;
        }
        if matches!(command, FileCommand::Print(_) | FileCommand::PrintFit | FileCommand::PrintOrdered(_) | FileCommand::PrintPreview)
            && !self.preview.borrow().print_allowed()
        {
            return self.set_notice(hwnd, "인쇄를 제한한 배포용 문서입니다.");
        }
        if command == FileCommand::ExportPdf && self.preview.borrow().protection().distribution.is_some() {
            return self.set_notice(hwnd, "배포용 문서는 다른 파일로 저장할 수 없습니다.");
        }
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        if matches!(command, FileCommand::Save | FileCommand::SaveNew)
            && self.rectangle_caret.get().is_some() && self.clear_rectangle_caret()
        {
            invalidate(hwnd);
        }
        match command {
            FileCommand::New => self.new_document(hwnd),
            FileCommand::Open => self.open_file(hwnd),
            FileCommand::NewTab => self.add_document_tab(hwnd, false),
            FileCommand::OpenInNewTab => self.add_document_tab(hwnd, true),
            FileCommand::CloseTab => self.close_active_tab(hwnd),
            FileCommand::OpenRecent(index) => self.open_recent_document(hwnd, index),
            FileCommand::Save => { self.save_file(hwnd, false); }
            FileCommand::SaveNew => { self.save_file(hwnd, true); }
            FileCommand::SavePasswordCopy => self.save_password_copy(hwnd),
            FileCommand::ExportReviewBundle => self.export_business_review_bundle(hwnd),
            FileCommand::OpenReviewBundle => self.open_business_review_bundle(hwnd, false),
            FileCommand::OpenReviewBundleAttachment => self.open_business_review_bundle(hwnd, true),
            FileCommand::ArchiveReviewBundle => self.archive_business_review_bundle(hwnd),
            FileCommand::FillBodyFormFields => self.fill_body_form_fields(hwnd),
            FileCommand::BusinessTemplates => self.open_business_templates(hwnd),
            FileCommand::ImportDocxCopy => self.import_docx_copy(hwnd),
            FileCommand::ImportPdfCopy => self.import_pdf_copy(hwnd),
            FileCommand::ImportPdfOcrCopy => self.import_pdf_ocr_copy(hwnd),
            FileCommand::PageSetup => self.change_page_setup(hwnd),
            FileCommand::SectionPngBackground => self.change_section_png_background(hwnd),
            FileCommand::RemoveBodyPage => self.remove_body_page(hwnd),
            FileCommand::HideBodyPage => self.change_page_hide(hwnd),
            FileCommand::CaptureBodyPageText => self.capture_body_page_text(hwnd),
            FileCommand::PasteBodyPagePaper => self.paste_body_page_paper(hwnd),
            FileCommand::PasteBodyPageText => self.paste_body_page_text(hwnd, false),
            FileCommand::PasteBodyPageWeight => self.paste_body_page_text(hwnd, true),
            FileCommand::CaptureInlinePng => self.capture_inline_png(hwnd),
            FileCommand::PasteInlinePng => self.paste_inline_png(hwnd),
            FileCommand::CapturePngBodyPage => self.capture_png_body_page(hwnd),
            FileCommand::AppendPngBodyPage => self.append_png_body_page(hwnd),
            FileCommand::RemoveEmptySection => self.remove_empty_section(hwnd),
            FileCommand::SectionRangePageSetup => self.change_section_range_page_setup(hwnd),
            FileCommand::AllSectionsPageSetup => self.change_all_section_page_setup(hwnd),
            FileCommand::SectionPageBorderPolicy => self.change_section_page_border_policy(hwnd),
            FileCommand::SectionLineNumbers => self.change_section_line_numbers(hwnd),

            FileCommand::SectionColumnsDialog => self.change_section_columns(hwnd),
            FileCommand::SectionMasterPosition => self.change_section_master_position(hwnd),
            FileCommand::SectionMasterLine => self.change_section_master_line(hwnd),
            FileCommand::SectionPageGradient(parity) => self.change_section_page_gradient(hwnd, parity),
            FileCommand::SectionSolidBackground(parity) => self.change_section_solid_background(hwnd, parity),
            FileCommand::InsertPng => self.insert_png(hwnd),
            FileCommand::InsertEquation => self.insert_equation(hwnd),
            FileCommand::InsertSymbol => self.insert_symbol(hwnd),
            FileCommand::InsertCalendarStamp => self.insert_calendar_stamp(hwnd, true),
            FileCommand::InsertCalendarStampNow => self.insert_calendar_stamp(hwnd, false),
            FileCommand::InsertCalendarCode => self.insert_calendar_code(hwnd),
            FileCommand::InsertTable => self.insert_table(hwnd),
            FileCommand::ExportPdf => self.export_pdf(hwnd),
            FileCommand::Print(mode) => self.print_document(hwnd, mode, false, PrintScale::ActualSize),
            FileCommand::PrintFit => self.print_document(hwnd, NUpMode::One, false, PrintScale::Fit),
            FileCommand::PrintOrdered(mode) => self.print_document(hwnd, mode, true, PrintScale::ActualSize),
            FileCommand::PrintPreview => self.preview_print(hwnd),
            FileCommand::Recover => self.manage_recovery(hwnd),
            FileCommand::AutoRecoverySettings => self.change_auto_recovery_settings(hwnd),
            FileCommand::CompareBody => self.compare_document(hwnd),
            FileCommand::ChatHistory => self.open_chat_history(hwnd),
            FileCommand::MacroReplace => self.run_body_macro(hwnd),
            FileCommand::MacroLibrary => self.open_macro_library(hwnd),
            FileCommand::AddFootnote => self.add_note(hwnd, BodyNoteKind::Footnote),
            FileCommand::AddEndnote => self.add_note(hwnd, BodyNoteKind::Endnote),
            FileCommand::EditBodyNote(kind) => self.edit_body_note(hwnd, kind),
            FileCommand::MoveBodyNote { kind, forward } => self.move_body_note(hwnd, kind, forward),
            FileCommand::RenameBodyBookmark => self.rename_body_bookmark(hwnd),
            FileCommand::DeleteBodyBookmark => self.delete_body_bookmark(hwnd),
            FileCommand::EditBodyInputField => self.edit_body_input_field(hwnd),
            FileCommand::AddBodyBookmark => self.add_body_bookmark(hwnd),
            FileCommand::NavigateBookmark(mode) => self.navigate_bookmark(hwnd, mode),
            FileCommand::DeleteBodyMemo => self.delete_body_memo(hwnd),
            FileCommand::FindBodyMemo => self.find_body_memo(hwnd),
            FileCommand::MoveBodyMemo { forward } => self.navigate_body_memo(hwnd, None, forward),
            FileCommand::EditStory(kind) => self.edit_header_footer(hwnd, kind),
            FileCommand::EditObjectCaption => self.edit_selected_object_caption(hwnd, false),
            FileCommand::EditFirstTableCaption => self.edit_selected_object_caption(hwnd, true),
            FileCommand::EditTextBox => self.edit_selected_text_box(hwnd),
            FileCommand::ResizePicture => self.edit_selected_picture_size(hwnd),
            FileCommand::DeletePicture => self.delete_selected_picture(hwnd),
            FileCommand::InspectEquation => self.inspect_selected_equation(hwnd),
            FileCommand::EditEquation => self.change_selected_equation(hwnd, false),
            FileCommand::DeleteEquation => self.change_selected_equation(hwnd, true),
            FileCommand::InspectRectangle => self.inspect_selected_rectangle(hwnd),
            FileCommand::ObjectProperties => self.open_chosen_object_properties(hwnd),
            FileCommand::OleObjectProperties => self.edit_selected_ole_size(hwnd),
            FileCommand::CreateStory(kind) => self.create_header_footer(hwnd, kind, false),
            FileCommand::HeaderFooterDialog => self.create_header_footer(hwnd, HeaderFooterKind::Header, true),
            FileCommand::DeleteStory(kind) => self.delete_header_footer(hwnd, kind),
            FileCommand::FormatStory(kind, format) => self.format_header_footer(hwnd, kind, format),
            FileCommand::Close if self.confirm_all_documents(hwnd) => {
                self.persist_document_view_before_transition(hwnd);
                let _ = unsafe { DestroyWindow(hwnd) };
            }
            FileCommand::Close => {}
        }
        self.end_file_prompt(hwnd);
    }

    pub(super) fn begin_file_prompt(&self, hwnd: HWND) -> bool {
        self.find_prefix.set(None);
        self.cancel_page_number_prefix(hwnd);
        self.cancel_calendar_prefix();
        // Shell and confirmation dialogs pump messages. Keep the preview borrow free while open.
        if self.file_prompt.replace(true) {
            return false;
        }
        self.cancel_text_drag(hwnd);
        if !self.close_find_dialog() {
            self.file_prompt.set(false);
            self.set_notice(hwnd, "찾기 대화상자를 닫지 못했습니다.");
            return false;
        }
        if !self.drain_tsf(hwnd, true) {
            self.file_prompt.set(false);
            return false;
        }
        true
    }

    pub(super) fn end_file_prompt(&self, hwnd: HWND) {
        self.file_prompt.set(false);
        if unsafe { IsWindow(Some(hwnd)).as_bool() } {
            self.tsf_update(hwnd);
        }
    }
}
