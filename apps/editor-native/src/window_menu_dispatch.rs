use super::*;

impl WindowState {
    pub(super) fn route_canvas_file_shortcut(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::VK_MENU,
            WindowsAndMessaging::WM_SYSKEYDOWN,
        };
        let command = match message.wParam.0 as u16 {
            key if key == VK_N.0 => FileCommand::New,
            key if key == VK_O.0 => FileCommand::Open,
            key if key == VK_S.0 => FileCommand::Save,
            key if key == VK_V.0 => FileCommand::SaveNew,
            key if key == VK_P.0 => FileCommand::Print(NUpMode::One),
            _ => return false,
        };
        if message.hwnd != hwnd || message.message != WM_SYSKEYDOWN
            || unsafe { GetFocus() } != hwnd
            || !(pressed(VK_MENU.0) || message.lParam.0 & (1 << 29) != 0)
            || pressed(VK_CONTROL.0) || pressed(VK_SHIFT.0)
        {
            return false;
        }
        if message.lParam.0 & PREVIOUS_KEY_STATE != 0 || self.file_prompt.get() || self.tsf_is_composing()
            || self.rectangle_caret.get().is_some() || self.paint_error.get().is_some()
        {
            return true;
        }
        let menu = match command {
            // Alt+N is Hangul's 새 문서: a new window. Ctrl+N keeps the current window's 새 문서.
            FileCommand::New => Some(MenuCommand::NewWindow),
            FileCommand::Open => Some(MenuCommand::Open),
            FileCommand::Print(NUpMode::One) => Some(MenuCommand::Print),
            _ => None,
        };
        if let Some(menu) = menu {
            self.menu_command(hwnd, WPARAM(menu as usize), LPARAM(0));
        } else if self.preview.try_borrow().is_ok_and(|preview| preview.has_save_canvas_focus())
            && self.active_document_allows_cell_edit()
        {
            self.run_file_command(hwnd, command);
        }
        true
    }

    pub(super) fn menu_command(&self, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> bool {
        if let Some(index) = recent_menu_index(wparam, lparam) {
            self.release_read_only_section_selection(hwnd);
            self.run_file_command(hwnd, FileCommand::OpenRecent(index));
            return true;
        }
        let Some(command) = MenuCommand::from_window_message(wparam, lparam) else { return false };
        if self.file_prompt.get() || self.view_command_first(hwnd, command) {
            return true;
        }
        if super::window_hidden_comment::needs_whole_document(command) {
            // What is being typed in a memo box or on an editing screen is part of the document.
            self.finish_box_editor(hwnd);
            if !self.finish_hidden_comment_screen(hwnd) {
                return true;
            }
        }
        let Ok((section_view, object_view)) = self.preview.try_borrow().map(|preview| {
            (preview.has_read_only_body_span(), preview.has_read_only_direct_objects())
        }) else { return true };
        // What acts on the selection itself also acts on one over sections or objects.
        let on_selection = matches!(command, MenuCommand::Copy | MenuCommand::Cut | MenuCommand::DeleteSelection)
            || (section_view && matches!(command, MenuCommand::Paste | MenuCommand::PasteChoice | MenuCommand::CaptureBodyFormat
                | MenuCommand::CharacterShapeDialog | MenuCommand::ParagraphShapeDialog | MenuCommand::Bold | MenuCommand::Italic | MenuCommand::Underline))
            || (section_view && super::window_read_only_section::formats_selection(command));
        if object_view && !on_selection && command != MenuCommand::ModelShowRequestFailure && !independent_section_selection_menu(command) {
            return true;
        }
        if section_view && !on_selection && !matches!(command,
            MenuCommand::Copy | MenuCommand::SelectAllBody | MenuCommand::ManageCommonSnippets
                | MenuCommand::ExportCommonSnippets | MenuCommand::ImportCommonSnippets | MenuCommand::ModelShowRequestFailure)
        {
            if !independent_section_selection_menu(command) {
                return true;
            }
            self.release_read_only_section_selection(hwnd);
        }
        // 복사 제한 of a 배포용 문서 covers every command that takes its content out.
        let copy_allowed = self.preview.try_borrow().is_ok_and(|preview| preview.copy_allowed());
        crate::clipboard::set_copy_blocked(!copy_allowed);
        if !copy_allowed && format!("{command:?}").starts_with("Model") {
            self.set_notice(hwnd, "복사를 제한한 배포용 문서의 내용은 AI에 보낼 수 없습니다.");
            return true;
        }
        // Nor may another file be made of it.
        if matches!(command, MenuCommand::SavePagesAsPictures | MenuCommand::SavePicture | MenuCommand::SaveAllPictures
            | MenuCommand::SaveObjectAsPicture | MenuCommand::RegisterDrawingPiece | MenuCommand::SaveNotes
            | MenuCommand::XmlDocumentSave | MenuCommand::BrailleDocument | MenuCommand::BrailleSelection | MenuCommand::DaisySave)
            && self.preview.try_borrow().is_ok_and(|preview| preview.protection().distribution.is_some())
        {
            self.set_notice(hwnd, "배포용 문서는 다른 파일로 저장할 수 없습니다.");
            return true;
        }
        match command {
            // 도형 그리기, 연결선, 다각형 편집, 격자와 안내선.
            MenuCommand::ShapeRectangle | MenuCommand::ShapeEllipse | MenuCommand::ShapeLine | MenuCommand::ShapeArc
            | MenuCommand::ShapePolygon | MenuCommand::ShapeCurve | MenuCommand::ShapeVerticalTextBox | MenuCommand::ShapeFreeLine
            | MenuCommand::ShapeRoundRectangle | MenuCommand::ShapePalette | MenuCommand::DrawContinuously
            | MenuCommand::ConnectorStraight | MenuCommand::ConnectorStraightArrow | MenuCommand::ConnectorStraightBoth
            | MenuCommand::ConnectorBent | MenuCommand::ConnectorBentArrow | MenuCommand::ConnectorBentBoth
            | MenuCommand::ConnectorCurved | MenuCommand::ConnectorCurvedArrow | MenuCommand::ConnectorCurvedBoth
            | MenuCommand::ConnectorToStraight | MenuCommand::ConnectorToBent | MenuCommand::ConnectorToCurved
            | MenuCommand::ConnectorNoArrow | MenuCommand::ConnectorOneArrow | MenuCommand::ConnectorTwoArrows
            | MenuCommand::EditPolygonPoints | MenuCommand::TogglePolygonClosed | MenuCommand::NextObject | MenuCommand::PreviousObject
            | MenuCommand::GridSettings | MenuCommand::ToggleDrawingGuides | MenuCommand::ToggleObjectGuides
            | MenuCommand::ObjectGuideSettings | MenuCommand::InsertPictureByDrag => {
                self.object_tool_command(hwnd, command);
            }
            MenuCommand::New => self.run_file_command(hwnd, FileCommand::New),
            MenuCommand::NewWindow => self.open_new_window(hwnd),
            MenuCommand::DocumentInfo => self.open_document_info(hwnd),
            MenuCommand::DocumentMadang => self.open_document_madang(hwnd),
            MenuCommand::StartAssistant => self.open_start_assistant(hwnd),
            MenuCommand::PrintWatermark => self.open_print_watermark(hwnd),
            MenuCommand::SavePagesAsPictures => self.save_pages_as_pictures(hwnd),
            MenuCommand::SaveSettings => self.open_save_settings(hwnd),
            MenuCommand::HelpPages => self.open_help(hwnd),
            MenuCommand::AboutJueony => self.open_about(hwnd),
            MenuCommand::Open => self.run_file_command(hwnd, FileCommand::Open),
            MenuCommand::NewTab => self.run_file_command(hwnd, FileCommand::NewTab),
            MenuCommand::OpenInNewTab => self.run_file_command(hwnd, FileCommand::OpenInNewTab),
            MenuCommand::CloseTab => self.run_file_command(hwnd, FileCommand::CloseTab),
            MenuCommand::Save => self.run_file_command(hwnd, FileCommand::Save),
            MenuCommand::SaveAs => self.run_file_command(hwnd, FileCommand::SaveNew),
            MenuCommand::SaveBlock => self.save_selected_block(hwnd),
            MenuCommand::SaveHangul97 => self.save_hwp97_copy(hwnd),
            MenuCommand::SavePhoneCopy => self.save_phone_copy(hwnd),
            MenuCommand::ConvertPdf => self.convert_pdf(hwnd),
            MenuCommand::ConvertPictures => self.convert_pictures(hwnd),
            MenuCommand::SavePasswordCopy => self.run_file_command(hwnd, FileCommand::SavePasswordCopy),
            MenuCommand::ProtectOriginal => self.set_document_password(hwnd),
            MenuCommand::ChangeDocumentPassword => self.change_document_password(hwnd),
            MenuCommand::UnlockWriting => self.ask_write_password(hwnd),
            MenuCommand::SaveDistribution => self.save_distribution_document(hwnd),
            MenuCommand::EditDistribution => self.edit_distribution_document(hwnd),
            MenuCommand::ChangeDistributionPassword => self.change_distribution_password(hwnd),
            MenuCommand::DocumentSecurityLevel => self.change_security_level(hwnd, false),
            MenuCommand::MacroSecurityLevel => self.change_security_level(hwnd, true),
            MenuCommand::ExportReviewBundle => self.run_file_command(hwnd, FileCommand::ExportReviewBundle),
            MenuCommand::OpenReviewBundle => self.run_file_command(hwnd, FileCommand::OpenReviewBundle),
            MenuCommand::OpenReviewBundleAttachment => self.run_file_command(hwnd, FileCommand::OpenReviewBundleAttachment),
            MenuCommand::ArchiveReviewBundle => self.run_file_command(hwnd, FileCommand::ArchiveReviewBundle),
            MenuCommand::FillBodyFormFields => self.run_file_command(hwnd, FileCommand::FillBodyFormFields),
            MenuCommand::BusinessTemplates => self.run_file_command(hwnd, FileCommand::BusinessTemplates),
            MenuCommand::ImportDocxCopy => self.run_file_command(hwnd, FileCommand::ImportDocxCopy),
            MenuCommand::ImportPdfCopy => self.run_file_command(hwnd, FileCommand::ImportPdfCopy),
            MenuCommand::ImportPdfOcrCopy => self.run_file_command(hwnd, FileCommand::ImportPdfOcrCopy),
            MenuCommand::PageSetup => self.run_file_command(hwnd, FileCommand::PageSetup),
            MenuCommand::NewDocumentPaperDefaults => self.change_new_document_paper_defaults(hwnd),
            MenuCommand::NewDocumentFontDefaults => self.change_new_document_font_defaults(hwnd),
            MenuCommand::ExportNewDocumentDefaults => self.transfer_new_document_defaults(hwnd, true),
            MenuCommand::ImportNewDocumentDefaults => self.transfer_new_document_defaults(hwnd, false),
            MenuCommand::ExportCommonSnippets => self.transfer_common_snippets(hwnd, true),
            MenuCommand::ImportCommonSnippets => self.transfer_common_snippets(hwnd, false),
            MenuCommand::SectionPngBackground => self.run_file_command(hwnd, FileCommand::SectionPngBackground),
            MenuCommand::SectionRangePageSetup => self.run_file_command(hwnd, FileCommand::SectionRangePageSetup),
            MenuCommand::AllSectionsPageSetup => self.run_file_command(hwnd, FileCommand::AllSectionsPageSetup),
            MenuCommand::SectionPageBorderPolicy => self.run_file_command(hwnd, FileCommand::SectionPageBorderPolicy),
            MenuCommand::PageNumberPlacement => self.change_page_number_placement(hwnd),
            MenuCommand::SectionLineNumbers => self.run_file_command(hwnd, FileCommand::SectionLineNumbers),

            MenuCommand::SectionDefaultTabs => self.change_section_tabs(hwnd),
            MenuCommand::SectionMasterPosition => self.run_file_command(hwnd, FileCommand::SectionMasterPosition),
            MenuCommand::SectionMasterLine => self.run_file_command(hwnd, FileCommand::SectionMasterLine),
            MenuCommand::SectionOddBackground => self.run_file_command(hwnd, FileCommand::SectionSolidBackground(Some(jueony_editor_native::BackgroundParity::Odd))),
            MenuCommand::SectionEvenBackground => self.run_file_command(hwnd, FileCommand::SectionSolidBackground(Some(jueony_editor_native::BackgroundParity::Even))),
            MenuCommand::SectionPageGradient => self.run_file_command(hwnd, FileCommand::SectionPageGradient(None)),
            MenuCommand::SectionOddGradient => self.run_file_command(hwnd, FileCommand::SectionPageGradient(Some(jueony_editor_native::BackgroundParity::Odd))),
            MenuCommand::SectionEvenGradient => self.run_file_command(hwnd, FileCommand::SectionPageGradient(Some(jueony_editor_native::BackgroundParity::Even))),
            MenuCommand::SectionSolidBackground => self.run_file_command(hwnd, FileCommand::SectionSolidBackground(None)),
            MenuCommand::SectionTwoColumns => self.apply_section_columns(hwnd, 2, jueony_editor_native::PageLength(1200)),
            MenuCommand::SectionOneColumn => self.apply_section_columns(hwnd, 1, jueony_editor_native::PageLength(0)),
            MenuCommand::SectionColumnsDialog => self.run_file_command(hwnd, FileCommand::SectionColumnsDialog),
            MenuCommand::ParagraphTabs => self.change_paragraph_tabs(hwnd),
            MenuCommand::InsertPng => self.run_file_command(hwnd, FileCommand::InsertPng),
            MenuCommand::InsertEquation => self.run_file_command(hwnd, FileCommand::InsertEquation),
            MenuCommand::InsertSymbol => self.run_file_command(hwnd, FileCommand::InsertSymbol),
            MenuCommand::InsertCalendarStamp => self.run_file_command(hwnd, FileCommand::InsertCalendarStamp),
            MenuCommand::InsertCalendarStampNow => self.run_file_command(hwnd, FileCommand::InsertCalendarStampNow),
            MenuCommand::InsertCalendarCode => self.run_file_command(hwnd, FileCommand::InsertCalendarCode),
            MenuCommand::InsertSectionBreak => self.insert_section_break(hwnd),
            MenuCommand::InsertTable => self.run_file_command(hwnd, FileCommand::InsertTable),
            MenuCommand::InsertPageBreak => self.insert_page_break(hwnd),
            MenuCommand::CopyPage => self.copy_page(hwnd),
            MenuCommand::PastePage => self.paste_page(hwnd),
            MenuCommand::DeletePage => self.delete_page(hwnd),
            MenuCommand::RemoveBodyPage => self.run_file_command(hwnd, FileCommand::RemoveBodyPage),
            MenuCommand::HideBodyPage => self.run_file_command(hwnd, FileCommand::HideBodyPage),
            MenuCommand::CaptureBodyPageText => self.run_file_command(hwnd, FileCommand::CaptureBodyPageText),
            MenuCommand::PasteBodyPagePaper => self.run_file_command(hwnd, FileCommand::PasteBodyPagePaper),
            MenuCommand::PasteBodyPageText => self.run_file_command(hwnd, FileCommand::PasteBodyPageText),
            MenuCommand::PasteBodyPageWeight => self.run_file_command(hwnd, FileCommand::PasteBodyPageWeight),
            MenuCommand::CaptureInlinePng => self.run_file_command(hwnd, FileCommand::CaptureInlinePng),
            MenuCommand::PasteInlinePng => self.run_file_command(hwnd, FileCommand::PasteInlinePng),
            MenuCommand::CapturePngBodyPage => self.run_file_command(hwnd, FileCommand::CapturePngBodyPage),
            MenuCommand::AppendPngBodyPage => self.run_file_command(hwnd, FileCommand::AppendPngBodyPage),
            MenuCommand::RemoveEmptySection => self.run_file_command(hwnd, FileCommand::RemoveEmptySection),
            MenuCommand::MergeBodySection => self.merge_body_section(hwnd),
            MenuCommand::MarkMergeStart => self.run_table_span_command(hwnd, Preview::mark_table_merge_start),
            MenuCommand::MergeTableCells => self.run_table_span_command(hwnd, |preview| preview.edit_table_span(false)),
            MenuCommand::FillTableFormulas => self.run_table_formula_fill(hwnd, window_table_calculation::FormulaFillOutput::StoredFormula),
            MenuCommand::FillTableFormulaValues => self.run_table_formula_fill(hwnd, window_table_calculation::FormulaFillOutput::PlainValue),
            MenuCommand::CalculateTableCell => self.run_table_calculation(hwnd),
            MenuCommand::EditStoredTableFormula => self.run_stored_table_formula_edit(hwnd),
            MenuCommand::TableFormula => self.run_table_formula(hwnd),
            MenuCommand::SaveHwpSumCopy => self.run_hwp_sum_copy(hwnd),
            MenuCommand::CellBorderAll | MenuCommand::CellBorderOutside | MenuCommand::CellBorderInside | MenuCommand::CellBorderInsideHorizontal
            | MenuCommand::CellBorderInsideVertical | MenuCommand::CellBorderTop | MenuCommand::CellBorderBottom | MenuCommand::CellBorderLeft
            | MenuCommand::CellBorderRight | MenuCommand::CellDiagonalDown | MenuCommand::CellDiagonalUp | MenuCommand::CellBorderNone
            | MenuCommand::CellLineKind | MenuCommand::CellLineWidth | MenuCommand::CellLineColour | MenuCommand::CellLookEach
            | MenuCommand::CellLookAsOne | MenuCommand::CellFillDialog | MenuCommand::CellFillColour | MenuCommand::CellFillNone
            | MenuCommand::CellShadeMore | MenuCommand::CellShadeLess | MenuCommand::CellAlignTopLeft | MenuCommand::CellAlignTopCentre
            | MenuCommand::CellAlignTopRight | MenuCommand::CellAlignMiddleLeft | MenuCommand::CellAlignMiddleCentre | MenuCommand::CellAlignMiddleRight
            | MenuCommand::CellAlignBottomLeft | MenuCommand::CellAlignBottomCentre | MenuCommand::CellAlignBottomRight | MenuCommand::CellVerticalTop
            | MenuCommand::CellVerticalMiddle | MenuCommand::CellVerticalBottom | MenuCommand::CellMarginNone | MenuCommand::CellMarginNarrow
            | MenuCommand::CellMarginNormal | MenuCommand::CellMarginWide | MenuCommand::CellMarginDialog | MenuCommand::TableInnerMarginDialog
            | MenuCommand::TableMarginNone | MenuCommand::TableMarginNarrow | MenuCommand::TableMarginNormal | MenuCommand::TableMarginWide
            | MenuCommand::TableMarginDialog | MenuCommand::CaptionTop | MenuCommand::CaptionBottom | MenuCommand::CaptionLeftTop
            | MenuCommand::CaptionLeftMiddle | MenuCommand::CaptionLeftBottom | MenuCommand::CaptionRightTop | MenuCommand::CaptionRightMiddle
            | MenuCommand::CaptionRightBottom | MenuCommand::CaptionNone | MenuCommand::CaptionNumber => self.run_cell_command(hwnd, command),
            MenuCommand::TableProperties => self.open_table_properties(hwnd, 0),
            MenuCommand::TableFlip => self.open_table_flip(hwnd),
            MenuCommand::InsertTableStrips => self.open_insert_table_strips(hwnd),
            MenuCommand::DeleteTableStrips => self.open_delete_table_strips(hwnd),
            MenuCommand::DeleteTableCells => self.delete_table_cells(hwnd),
            MenuCommand::SplitTableCells => self.open_split_table_cells(hwnd),
            MenuCommand::TableBlockSum => self.put_block_calculation(hwnd, "SUM"),
            MenuCommand::TableBlockAverage => self.put_block_calculation(hwnd, "AVG"),
            MenuCommand::TableBlockProduct => self.put_block_calculation(hwnd, "PRODUCT"),
            MenuCommand::DrawTable => self.toggle_table_tool(hwnd, window_table_ops::TableTool::Draw),
            MenuCommand::EraseTable => self.toggle_table_tool(hwnd, window_table_ops::TableTool::Erase),
            MenuCommand::AutoFillTable => self.auto_fill_table(hwnd),
            MenuCommand::AutoFillContents => self.open_auto_fill_contents(hwnd),
            MenuCommand::TextBlockSum | MenuCommand::TextBlockAverage => self.show_text_block_sum(hwnd),
            MenuCommand::TallerTableRows => self.step_table_size(hwnd, (0, 1), jueony_editor_native::table_ops::TableResize::Table),
            MenuCommand::ShorterTableRows => self.step_table_size(hwnd, (0, -1), jueony_editor_native::table_ops::TableResize::Table),
            MenuCommand::WiderTableColumns => self.step_table_size(hwnd, (1, 0), jueony_editor_native::table_ops::TableResize::Table),
            MenuCommand::NarrowerTableColumns => self.step_table_size(hwnd, (-1, 0), jueony_editor_native::table_ops::TableResize::Table),
            MenuCommand::InsertDocument => self.insert_document_file(hwnd),
            MenuCommand::TablePagination => self.run_table_pagination(hwnd),
            MenuCommand::TableCellSize => self.run_table_cell_size(hwnd),
            MenuCommand::EditCellBlockFocus => {
                if self.active_document_allows_cell_edit() && self.canvas_context_ready(hwnd)
                    && self.document_read_input_ready()
                {
                    self.run_edit_key(hwnd, |preview| { preview.edit_direct_cell_block_focus(); });
                }
            }
            MenuCommand::EqualTableColumns => self.run_equal_table_sizes(hwnd, false),
            MenuCommand::EqualTableRows => self.run_equal_table_sizes(hwnd, true),
            MenuCommand::InsertThousandsSeparators => self.run_thousands_separators(hwnd, true),
            MenuCommand::RemoveThousandsSeparators => self.run_thousands_separators(hwnd, false),
            MenuCommand::TableCellPadding => self.run_cell_command(hwnd, MenuCommand::CellMarginDialog),
            MenuCommand::TableOuterMargin => self.run_cell_command(hwnd, MenuCommand::TableMarginDialog),
            MenuCommand::TableGallery => self.run_table_gallery(hwnd),
            MenuCommand::SortParagraphs => self.sort_body_paragraphs(hwnd),
            MenuCommand::BodyBookmarks => self.open_body_bookmarks(hwnd),
            MenuCommand::Preferences => self.open_preferences(hwnd),
            MenuCommand::DocumentLink => self.open_document_link(hwnd),
            MenuCommand::XmlFormCreate => self.create_xml_form(hwnd),
            MenuCommand::XmlFormMadang => self.open_xml_forms(hwnd),
            MenuCommand::XmlDocumentOpen => self.open_xml_document(hwnd),
            MenuCommand::XmlDocumentSave => self.save_xml_document(hwnd),
            MenuCommand::XmlValidate => self.validate_xml_form(hwnd),
            MenuCommand::XmlFieldCreate => self.create_xml_field(hwnd),
            MenuCommand::XmlFieldRepeat => self.repeat_xml_field(hwnd, false),
            MenuCommand::XmlFieldType => self.change_xml_field_type(hwnd),
            MenuCommand::XmlFieldDelete => self.delete_xml_field(hwnd),
            MenuCommand::XmlGroupSet => self.set_xml_group(hwnd),
            MenuCommand::XmlGroupRelease => self.release_xml_group(hwnd),
            MenuCommand::XmlGroupShow => self.show_xml_group(hwnd),
            MenuCommand::XmlGroupRepeat => self.repeat_xml_field(hwnd, true),
            MenuCommand::XmlGroupDelete => self.delete_xml_group(hwnd),
            MenuCommand::BrailleDocument => self.convert_to_braille(hwnd, false),
            MenuCommand::BrailleSelection => self.convert_to_braille(hwnd, true),
            MenuCommand::BrailleSettings => self.open_braille_settings(hwnd),
            MenuCommand::SendLetter => self.send_as_letter(hwnd),
            MenuCommand::SendBrowser => self.send_to_browser(hwnd),
            MenuCommand::SendWebFolder => self.send_to_web_folder(hwnd),
            MenuCommand::DaisySave => self.save_daisy(hwnd),
            MenuCommand::DaisyStyles => self.import_daisy_styles(hwnd),
            MenuCommand::CompatibleDocument => self.open_compatible_document(hwnd),
            MenuCommand::GoTo => self.go_to_place(hwnd),
            MenuCommand::BrowsePrevious => self.browse_place(hwnd, false),
            MenuCommand::BrowseNext => self.browse_place(hwnd, true),
            MenuCommand::BrowseByPage => self.browse_by(hwnd, 0),
            MenuCommand::BrowseBySection => self.browse_by(hwnd, 1),
            MenuCommand::BrowseByLine => self.browse_by(hwnd, 2),
            MenuCommand::BrowseByStyle => self.browse_by(hwnd, 3),
            MenuCommand::BrowseByCode => self.browse_by(hwnd, 4),
            MenuCommand::BrowseByBookmark => self.browse_by(hwnd, 5),
            MenuCommand::TableDefaultPadding => self.run_cell_command(hwnd, MenuCommand::TableInnerMarginDialog),
            MenuCommand::FillTableIntegers => self.run_table_fill(hwnd, TableFillKind::Integers),
            MenuCommand::FillTableCopies => self.run_table_fill(hwnd, TableFillKind::Copies),
            MenuCommand::FillTableDatesDaily => self.run_table_fill(hwnd, TableFillKind::Dates(TableDateStep::Days(1))),
            MenuCommand::FillTableDatesWeekly => self.run_table_fill(hwnd, TableFillKind::Dates(TableDateStep::Days(7))),
            MenuCommand::FillTableDatesDayInterval => self.run_table_fill_with_interval(hwnd, None),
            MenuCommand::FillTableDatesMonthly => self.run_table_fill(hwnd, TableFillKind::Dates(TableDateStep::Months(1))),
            MenuCommand::FillTableDatesYearly => self.run_table_fill(hwnd, TableFillKind::Dates(TableDateStep::Years(1))),
            MenuCommand::SplitTableCell => self.run_table_span_command(hwnd, |preview| preview.edit_table_span(true)),
            MenuCommand::InsertRowAbove => self.edit_table_row(hwnd, false),
            MenuCommand::InsertRowBelow => self.edit_table_row(hwnd, true),
            MenuCommand::InsertColumnLeft => self.edit_table_column(hwnd, TableColumnSide::Left),
            MenuCommand::InsertColumnRight => self.edit_table_column(hwnd, TableColumnSide::Right),
            MenuCommand::JoinTableWithNext => self.run_join_table_with_next(hwnd),
            MenuCommand::SplitTableAtRow => self.run_split_table_at_row(hwnd),
            MenuCommand::DeleteTableRow => self.run_delete_table_strip(hwnd, true),
            MenuCommand::DeleteVerticalMergeEmptyRow => self.run_local_reviewed_row_delete(
                hwnd, crate::agent_review::agent_empty_row_delete::RowDeletion::VerticalMerge),
            MenuCommand::DeleteTrailingEmptyRepeatedTitleRow => self.run_local_reviewed_row_delete(
                hwnd, crate::agent_review::agent_empty_row_delete::RowDeletion::LastTitle),
            MenuCommand::InsertVerticalMergeEmptyRow => self.run_local_reviewed_row_insert(
                hwnd, crate::agent_review::agent_simple_row::RowInsertion::InsideVerticalMerge),
            MenuCommand::InsertTrailingRepeatedTitleRow => self.run_local_reviewed_row_insert(
                hwnd, crate::agent_review::agent_simple_row::RowInsertion::AfterLastRepeatedTitleRow),
            MenuCommand::DeleteTableColumn => self.run_delete_table_strip(hwnd, false),
            MenuCommand::EditMergedPrimaryParagraph => self.run_merged_primary_paragraph(hwnd, false),
            MenuCommand::EditMergedPrimaryFieldText => self.run_merged_primary_paragraph(hwnd, true),
            MenuCommand::SubdivideBodyCell => self.run_body_cell_subdivision(hwnd),
            MenuCommand::ConvertTabularText => self.run_text_to_table(hwnd),
            MenuCommand::ConvertTableToText => self.run_table_to_text(hwnd),
            MenuCommand::AddFootnote => self.run_file_command(hwnd, FileCommand::AddFootnote),
            MenuCommand::AddEndnote => self.run_file_command(hwnd, FileCommand::AddEndnote),
            MenuCommand::EditFootnote => self.run_file_command(hwnd, FileCommand::EditBodyNote(BodyNoteKind::Footnote)),
            MenuCommand::EditEndnote => self.run_file_command(hwnd, FileCommand::EditBodyNote(BodyNoteKind::Endnote)),
            MenuCommand::NoteShape => self.note_shape_dialog(hwnd),
            MenuCommand::PageBorderDialog => self.page_border_dialog(hwnd),
            MenuCommand::ViewBodyEndnote => self.view_body_endnote(hwnd),
            MenuCommand::ViewDirectCellEndnote => self.arm_cell_endnote_read(hwnd),
            MenuCommand::ViewCellFootnote => self.view_cell_footnote(hwnd),
            MenuCommand::NextCellFootnote => self.view_next_cell_footnote(hwnd),
            MenuCommand::ViewTextBoxFootnote => self.view_text_box_footnote(hwnd),
            MenuCommand::PreviousNote => self.step_note(hwnd, None, false),
            MenuCommand::NextNote => self.step_note(hwnd, None, true),
            MenuCommand::DeleteNote => self.delete_note_here(hwnd),
            MenuCommand::ConvertNote => self.convert_note_here(hwnd),
            MenuCommand::ConvertFootnotes => self.convert_all_notes(hwnd, true, false),
            MenuCommand::ConvertEndnotes => self.convert_all_notes(hwnd, false, true),
            MenuCommand::ExchangeNotes => self.convert_all_notes(hwnd, true, true),
            MenuCommand::SaveNotes => self.save_notes(hwnd),
            MenuCommand::RestoreNoteNumber => self.restore_note_number_here(hwnd),
            MenuCommand::PreviousEndnote => self.run_file_command(hwnd, FileCommand::MoveBodyNote { kind: BodyNoteKind::Endnote, forward: false }),
            MenuCommand::NextEndnote => self.run_file_command(hwnd, FileCommand::MoveBodyNote { kind: BodyNoteKind::Endnote, forward: true }),
            MenuCommand::PreviousFootnote => self.run_file_command(hwnd, FileCommand::MoveBodyNote { kind: BodyNoteKind::Footnote, forward: false }),
            MenuCommand::NextFootnote => self.run_file_command(hwnd, FileCommand::MoveBodyNote { kind: BodyNoteKind::Footnote, forward: true }),
            MenuCommand::RenameBodyBookmark => self.run_file_command(hwnd, FileCommand::RenameBodyBookmark),
            MenuCommand::DeleteBodyBookmark => self.run_file_command(hwnd, FileCommand::DeleteBodyBookmark),
            MenuCommand::EditBodyInputField => self.run_file_command(hwnd, FileCommand::EditBodyInputField),
            MenuCommand::AddBodyBookmark => self.run_file_command(hwnd, FileCommand::AddBodyBookmark),
            MenuCommand::FindBodyBookmark => self.run_file_command(hwnd, FileCommand::NavigateBookmark(crate::preview::BookmarkNavigation::Named)),
            MenuCommand::PreviousBodyBookmark | MenuCommand::NextBodyBookmark => self.run_file_command(hwnd,
                FileCommand::NavigateBookmark(crate::preview::BookmarkNavigation::Adjacent { forward: command == MenuCommand::NextBodyBookmark })),
            MenuCommand::BackBodyBookmark | MenuCommand::ForwardBodyBookmark => self.run_file_command(hwnd,
                FileCommand::NavigateBookmark(crate::preview::BookmarkNavigation::History { forward: command == MenuCommand::ForwardBodyBookmark })),
            MenuCommand::EditBodyMemo => self.edit_body_memo(hwnd),
            MenuCommand::ToggleMemos => self.toggle_memo_view(hwnd, "메모"),
            MenuCommand::ToggleMemoGuides => self.toggle_memo_view(hwnd, "메모 안내선"),
            MenuCommand::ToggleMemoPane => self.toggle_memo_view(hwnd, "메모 내용"),
            MenuCommand::MemoShapeDialog => self.memo_shape_dialog(hwnd),
            MenuCommand::DeleteBodyMemo => self.run_file_command(hwnd, FileCommand::DeleteBodyMemo),
            MenuCommand::FindBodyMemo => self.run_file_command(hwnd, FileCommand::FindBodyMemo),
            MenuCommand::PreviousBodyMemo => self.run_file_command(hwnd, FileCommand::MoveBodyMemo { forward: false }),
            MenuCommand::NextBodyMemo => self.run_file_command(hwnd, FileCommand::MoveBodyMemo { forward: true }),
            MenuCommand::EditHeader => self.run_file_command(hwnd, FileCommand::EditStory(HeaderFooterKind::Header)),
            MenuCommand::EditFooter => self.run_file_command(hwnd, FileCommand::EditStory(HeaderFooterKind::Footer)),
            MenuCommand::EditObjectCaption => self.run_file_command(hwnd, FileCommand::EditObjectCaption),
            MenuCommand::EditFirstTableCaption => self.run_file_command(hwnd, FileCommand::EditFirstTableCaption),
            MenuCommand::EditTextBox => self.run_file_command(hwnd, FileCommand::EditTextBox),
            MenuCommand::ViewTextBoxParagraphs => self.view_text_box_paragraphs(hwnd),
            MenuCommand::ResizePicture => self.run_file_command(hwnd, FileCommand::ResizePicture),
            MenuCommand::DeletePicture => self.run_file_command(hwnd, FileCommand::DeletePicture),
            MenuCommand::ReplacePicture => self.replace_selected_picture(hwnd),
            MenuCommand::SavePicture => self.save_selected_picture(hwnd),
            MenuCommand::SaveAllPictures => self.save_all_pictures(hwnd),
            MenuCommand::ReducePictures => self.reduce_pictures(hwnd),
            MenuCommand::RefreshLinkedPictures => self.refresh_linked_pictures(hwnd),
            MenuCommand::PictureInformation => self.picture_information(hwnd),
            MenuCommand::InsertScreenShot => self.insert_screen_shot(hwnd),
            MenuCommand::DrawingGallery => self.open_drawing_gallery(hwnd),
            MenuCommand::RegisterDrawingPiece => self.register_drawing_piece(hwnd),
            MenuCommand::SaveObjectAsPicture => self.save_object_as_picture(hwnd),
            MenuCommand::InsertVideo => self.insert_video(hwnd),
            MenuCommand::InsertSound => self.insert_sound(hwnd),
            MenuCommand::PlayVideo => self.play_selected_video(hwnd),
            MenuCommand::OleLinks => self.show_ole_links(hwnd),
            MenuCommand::EmbedPicture => self.embed_selected_picture(hwnd),
            MenuCommand::InspectEquation => self.run_file_command(hwnd, FileCommand::InspectEquation),
            MenuCommand::EditEquation => self.run_file_command(hwnd, FileCommand::EditEquation),
            MenuCommand::DeleteEquation => self.run_file_command(hwnd, FileCommand::DeleteEquation),
            MenuCommand::CreateHeader => self.run_file_command(hwnd, FileCommand::CreateStory(HeaderFooterKind::Header)),
            MenuCommand::CreateFooter => self.run_file_command(hwnd, FileCommand::CreateStory(HeaderFooterKind::Footer)),
            MenuCommand::DeleteHeader => self.run_file_command(hwnd, FileCommand::DeleteStory(HeaderFooterKind::Header)),
            MenuCommand::DeleteFooter => self.run_file_command(hwnd, FileCommand::DeleteStory(HeaderFooterKind::Footer)),
            MenuCommand::CenterHeader => self.run_file_command(hwnd, FileCommand::FormatStory(HeaderFooterKind::Header, StoryFormat::Center)),
            MenuCommand::CenterFooter => self.run_file_command(hwnd, FileCommand::FormatStory(HeaderFooterKind::Footer, StoryFormat::Center)),
            MenuCommand::BoldHeader => self.run_file_command(hwnd, FileCommand::FormatStory(HeaderFooterKind::Header, StoryFormat::Bold)),
            MenuCommand::BoldFooter => self.run_file_command(hwnd, FileCommand::FormatStory(HeaderFooterKind::Footer, StoryFormat::Bold)),
            MenuCommand::ExportPdf => self.run_file_command(hwnd, FileCommand::ExportPdf),
            MenuCommand::Print => self.run_file_command(hwnd, FileCommand::Print(NUpMode::One)),
            MenuCommand::PrintFit => self.run_file_command(hwnd, FileCommand::PrintFit),
            MenuCommand::PrintOrdered => self.run_file_command(hwnd, FileCommand::PrintOrdered(NUpMode::One)),
            MenuCommand::PrintTwoUp => self.run_file_command(hwnd, FileCommand::PrintOrdered(NUpMode::Two)),
            MenuCommand::PrintFourUp => self.run_file_command(hwnd, FileCommand::PrintOrdered(NUpMode::Four)),
            MenuCommand::PrintPreview => self.run_file_command(hwnd, FileCommand::PrintPreview),
            MenuCommand::Recover => self.run_file_command(hwnd, FileCommand::Recover),
            MenuCommand::ResolveInterruptedConversions => self.resolve_interrupted_conversions(hwnd),
            MenuCommand::CurrentDocumentHistory => self.open_current_document_history(hwnd),
            MenuCommand::AutoRecoverySettings => self.run_file_command(hwnd, FileCommand::AutoRecoverySettings),
            MenuCommand::AuditCells => self.show_cell_audit(hwnd),
            MenuCommand::CompareBody => self.run_file_command(hwnd, FileCommand::CompareBody),
            MenuCommand::Close => self.run_file_command(hwnd, FileCommand::Close),
            MenuCommand::Undo => {
                if !self.undo_through_hidden_comment(hwnd) && !self.undo_rectangle_caret_edit(hwnd) {
                    self.run_edit_key(hwnd, |preview| preview.restore_history(false));
                }
            }
            MenuCommand::Redo => {
                if !self.redo_through_hidden_comment(hwnd) {
                    self.run_edit_key(hwnd, |preview| preview.restore_history(true));
                }
            }
            MenuCommand::Cut => self.run_clipboard(hwnd, ClipboardCommand::Cut),
            MenuCommand::CaptureBodyFormat => self.capture_body_format(hwnd),
            MenuCommand::ApplyBodyFormat => self.confirm_body_format(hwnd),
            MenuCommand::Copy => self.run_clipboard(hwnd, ClipboardCommand::Copy),
            MenuCommand::SelectAllBody => self.select_all_body(hwnd),
            MenuCommand::RegisterCommonSnippet => self.register_common_snippet(hwnd),
            MenuCommand::InsertCommonSnippet => self.insert_common_snippet(hwnd),
            MenuCommand::ManageCommonSnippets => self.manage_common_snippets(hwnd),
            MenuCommand::ReplaceNestedWord => self.confirm_local_nested_word(hwnd),
            MenuCommand::ReadDeepNestedCell => self.confirm_deep_nested_read(hwnd),
            MenuCommand::ReplaceDeepNestedWord => self.confirm_deep_nested_word(hwnd),
            MenuCommand::ReplaceNestedTopCaption => self.confirm_local_nested_caption(hwnd, Some(jueony_editor_native::NestedVerticalCaption::Top)),
            MenuCommand::DeleteNestedTopCaption => self.confirm_nested_vertical_caption_removal(hwnd, jueony_editor_native::NestedVerticalCaption::Top),
            MenuCommand::DeleteNestedBottomCaption => self.confirm_nested_vertical_caption_removal(hwnd, jueony_editor_native::NestedVerticalCaption::Bottom),
            MenuCommand::CreateNestedBottomCaption => self.confirm_nested_vertical_caption_creation(hwnd, jueony_editor_native::NestedVerticalCaption::Bottom),
            MenuCommand::CreateNestedTopCaption => self.confirm_nested_vertical_caption_creation(hwnd, jueony_editor_native::NestedVerticalCaption::Top),
            MenuCommand::ReplaceNestedBottomCaption => self.confirm_local_nested_caption(hwnd, Some(jueony_editor_native::NestedVerticalCaption::Bottom)),
            MenuCommand::ReplaceNestedSideCaption => self.confirm_local_nested_caption(hwnd, None),
            MenuCommand::ReadSelection => self.confirm_local_selection_read(hwnd),
            MenuCommand::Paste => self.run_clipboard(hwnd, ClipboardCommand::Paste),
            MenuCommand::CharacterShapeDialog => self.open_character_shape(hwnd),
            MenuCommand::ParagraphShapeDialog => self.open_paragraph_shape(hwnd),
            MenuCommand::InsertInputField => self.insert_body_input_field(hwnd),
            MenuCommand::FieldInput => self.open_field_input(hwnd),
            MenuCommand::InsertBodyMemo => self.add_memo_box(hwnd),
            MenuCommand::TranslateEnglish => self.translate_selection(hwnd, "영어"),
            MenuCommand::TranslateKorean => self.translate_selection(hwnd, "한국어"),
            MenuCommand::TranslateJapanese => self.translate_selection(hwnd, "일본어"),
            MenuCommand::TranslateChinese => self.translate_selection(hwnd, "중국어"),
            MenuCommand::TranslateText => self.open_translation(hwnd, None),
            MenuCommand::TranslateParagraph => self.open_translation(hwnd, Some(crate::translation::Unit::Paragraph)),
            MenuCommand::TranslateDocument => self.open_translation(hwnd, Some(crate::translation::Unit::Document)),
            MenuCommand::TranslateCancel => self.cancel_translation(hwnd),
            MenuCommand::SpellingCheck => self.check_selection_spelling(hwnd),
            MenuCommand::InsertChart | MenuCommand::InsertChartFromTable | MenuCommand::EditChartData | MenuCommand::ChartTurnRows
            | MenuCommand::ChangeChartKind | MenuCommand::ChartParts | MenuCommand::ChartDesign | MenuCommand::ChartFormat
            | MenuCommand::ChartTitle | MenuCommand::ChartAxisTitles | MenuCommand::ChartLabels | MenuCommand::ChartGridLines
            | MenuCommand::ChartLegendNone | MenuCommand::ChartLegendRight | MenuCommand::ChartLegendLeft | MenuCommand::ChartLegendTop
            | MenuCommand::ChartLegendBottom | MenuCommand::ChartLayout1 | MenuCommand::ChartLayout2 | MenuCommand::ChartLayout3
            | MenuCommand::ChartLayout4 | MenuCommand::ChartLayout5 | MenuCommand::ChartLayout6 | MenuCommand::ChartLayout7
            | MenuCommand::ChartLayout8 | MenuCommand::ChartColours1 | MenuCommand::ChartColours2 | MenuCommand::ChartColours3
            | MenuCommand::ChartColours4 | MenuCommand::ChartColours5 | MenuCommand::ChartColours6 | MenuCommand::ChartColours7
            | MenuCommand::ChartColours8 | MenuCommand::ChartColours9 | MenuCommand::ChartStyle1 | MenuCommand::ChartStyle2
            | MenuCommand::ChartStyle3 | MenuCommand::ChartStyle4 | MenuCommand::ChartStyle5 | MenuCommand::ChartStyle6
            | MenuCommand::ChartStyle7 | MenuCommand::ChartStyle8 | MenuCommand::InsertTextArt | MenuCommand::EditTextArt
            | MenuCommand::TextArtLeft | MenuCommand::TextArtRight | MenuCommand::TextArtCenter | MenuCommand::TextArtJustify
            | MenuCommand::TextArtDistribute | MenuCommand::TextArtShadowNone | MenuCommand::TextArtShadowApart
            | MenuCommand::TextArtShadowJoined => {
                self.drawn_content_command(hwnd, command);
            }
            MenuCommand::TrackChangesToggle => self.toggle_track_changes(hwnd),
            MenuCommand::AcceptChangeAtCaret => self.accept_change_at_caret(hwnd),
            MenuCommand::RejectChangeAtCaret => self.reject_change_at_caret(hwnd),
            MenuCommand::PreviousTrackedChange => self.step_tracked_change(hwnd, false),
            MenuCommand::NextTrackedChange => self.step_tracked_change(hwnd, true),
            MenuCommand::TrackShowText | MenuCommand::TrackShowFormats | MenuCommand::TrackShowNotes | MenuCommand::TrackShowMemos => {
                self.toggle_shown_changes(hwnd, command)
            }
            MenuCommand::TrackUserName => self.change_track_author(hwnd),
            MenuCommand::TrackProtection => self.protect_tracked_changes(hwnd),
            MenuCommand::AcceptChangeNext => self.resolve_change_at_caret(hwnd, true, Some(true)),
            MenuCommand::AcceptChangePrevious => self.resolve_change_at_caret(hwnd, true, Some(false)),
            MenuCommand::RejectChangeNext => self.resolve_change_at_caret(hwnd, false, Some(true)),
            MenuCommand::RejectChangePrevious => self.resolve_change_at_caret(hwnd, false, Some(false)),
            MenuCommand::AcceptShownChanges => self.resolve_shown_changes(hwnd, true),
            MenuCommand::RejectShownChanges => self.resolve_shown_changes(hwnd, false),
            MenuCommand::TrackSyncView => self.sync_track_view(hwnd),
            MenuCommand::DocumentVersions => self.manage_kept_versions(hwnd),
            MenuCommand::CompareDocuments => self.compare_documents(hwnd),
            MenuCommand::InsertFormPushButton => self.insert_body_form_object(hwnd, 0),
            MenuCommand::InsertFormCheckBox => self.insert_body_form_object(hwnd, 1),
            MenuCommand::InsertFormComboBox => self.insert_body_form_object(hwnd, 2),
            MenuCommand::InsertFormRadioButton => self.insert_body_form_object(hwnd, 3),
            MenuCommand::InsertFormEdit => self.insert_body_form_object(hwnd, 4),
            MenuCommand::InsertFormListBox => self.insert_body_form_object(hwnd, 5),
            MenuCommand::InsertFormScrollBar => self.insert_body_form_object(hwnd, 6),
            MenuCommand::FormDesignMode => self.toggle_form_design(hwnd),
            MenuCommand::FormProperties => self.form_properties(hwnd),
            MenuCommand::FormCharacterShape => self.form_character_shape(hwnd),
            MenuCommand::FormRadioGroup => self.group_radios(hwnd),
            MenuCommand::InsertHyperlink => self.insert_body_hyperlink(hwnd),
            MenuCommand::HyperlinkBack | MenuCommand::HyperlinkForward => {
                self.jump_hyperlink_history(hwnd, command == MenuCommand::HyperlinkBack);
            }
            MenuCommand::InsertNewNumber => self.insert_body_new_number(hwnd),
            MenuCommand::RemoveControlCodes => self.remove_body_control_codes(hwnd),
            MenuCommand::RemoveFields => self.remove_body_fields(hwnd),
            MenuCommand::EditRuby => self.change_ruby_beside_caret(hwnd, true),
            MenuCommand::RemoveRuby => self.change_ruby_beside_caret(hwnd, false),
            MenuCommand::CloseHiddenComment => {
                if !self.close_hidden_comment_screen_asked(hwnd) {
                    self.set_notice(hwnd, "숨은 설명 편집 화면이 열려 있지 않습니다.");
                }
            }
            MenuCommand::DeleteHiddenComment => self.delete_hidden_comment_from_screen(hwnd),
            MenuCommand::InsertHiddenComment => self.insert_hidden_comment(hwnd),
            command @ (MenuCommand::MasterPageEdit | MenuCommand::MasterPageKinds | MenuCommand::MasterKindBoth | MenuCommand::MasterKindOdd | MenuCommand::MasterKindEven | MenuCommand::MasterKindLast | MenuCommand::MasterKindPage
            | MenuCommand::MasterPreviousSection | MenuCommand::MasterNextSection | MenuCommand::MasterPrevious | MenuCommand::MasterNext | MenuCommand::MasterDelete | MenuCommand::MasterDeleteSection | MenuCommand::MasterDeleteAll
            | MenuCommand::MasterToFront | MenuCommand::MasterHideFirst | MenuCommand::MasterImport | MenuCommand::MasterLinkPrevious | MenuCommand::MasterOverlap | MenuCommand::MasterNewSection | MenuCommand::MasterShowMargins
            | MenuCommand::StoryScreenClose | MenuCommand::HeaderFooterPrevious | MenuCommand::HeaderFooterNext | MenuCommand::HeaderFooterDelete | MenuCommand::InsertPageNumberField | MenuCommand::InsertPageCountField) => self.run_story_command(hwnd, command),
            MenuCommand::ConvertCase => self.convert_body_characters(hwnd, crate::character_conversion_dialog::Dialog::Case),
            MenuCommand::ConvertWidth => self.convert_body_characters(hwnd, crate::character_conversion_dialog::Dialog::Width),
            MenuCommand::ConvertKana => self.convert_body_characters(hwnd, crate::character_conversion_dialog::Dialog::Kana),
            MenuCommand::ConvertToHangul => self.convert_body_to_hangul(hwnd),
            MenuCommand::ConvertChinese => self.convert_body_chinese(hwnd),
            MenuCommand::SelectObjectMode => self.toggle_object_box_mode(hwnd),
            MenuCommand::GroupObjects | MenuCommand::UngroupObjects => {
                let group = command == MenuCommand::GroupObjects;
                if !self.group_boxed_objects(hwnd, group) {
                    self.set_notice(hwnd, if group {
                        "묶을 개체를 개체 선택이나 Shift+클릭으로 둘 이상 고르세요."
                    } else {
                        "풀 묶음 개체를 개체 선택으로 고르세요."
                    });
                }
            }
            MenuCommand::ObjectProperties | MenuCommand::ObjectLineProperties | MenuCommand::ObjectFillProperties | MenuCommand::ObjectShadowProperties
            | MenuCommand::ObjectTextBoxProperties | MenuCommand::PictureEffectProperties | MenuCommand::ObjectLineColour | MenuCommand::ObjectLineWidth
            | MenuCommand::ObjectLineKind | MenuCommand::ObjectArrowKind | MenuCommand::ObjectFillColour | MenuCommand::ObjectNoFill
            | MenuCommand::ObjectShadeLighter | MenuCommand::ObjectShadeDarker | MenuCommand::ObjectPattern | MenuCommand::ObjectGradation
            | MenuCommand::ObjectShadowKind | MenuCommand::ObjectShadowLeft | MenuCommand::ObjectShadowRight | MenuCommand::ObjectShadowUp
            | MenuCommand::ObjectShadowDown | MenuCommand::ObjectShadowColour | MenuCommand::TextBoxMargins | MenuCommand::TextBoxAlignTop
            | MenuCommand::TextBoxAlignMiddle | MenuCommand::TextBoxAlignBottom | MenuCommand::ObjectSizeProtect | MenuCommand::ObjectDescription
            | MenuCommand::ObjectRotateLeft | MenuCommand::ObjectRotateRight | MenuCommand::ObjectRotateAngle | MenuCommand::ObjectFlipHorizontal
            | MenuCommand::ObjectFlipVertical | MenuCommand::ObjectSkewLeft | MenuCommand::ObjectSkewRight | MenuCommand::ObjectSkewUp
            | MenuCommand::ObjectSkewDown | MenuCommand::ObjectTurnReset | MenuCommand::ObjectTreatAsChar | MenuCommand::ObjectWrapSquare
            | MenuCommand::ObjectWrapTopBottom | MenuCommand::ObjectWrapFront | MenuCommand::ObjectWrapBehind | MenuCommand::ObjectForward
            | MenuCommand::ObjectToFront | MenuCommand::ObjectBackward | MenuCommand::ObjectToBack | MenuCommand::ObjectSameWidth
            | MenuCommand::ObjectSameHeight | MenuCommand::ObjectSameSize | MenuCommand::ObjectAlignTop | MenuCommand::ObjectAlignMiddle
            | MenuCommand::ObjectAlignBottom | MenuCommand::ObjectAlignLeft | MenuCommand::ObjectAlignCenter | MenuCommand::ObjectAlignRight
            | MenuCommand::ObjectSpreadAcross | MenuCommand::ObjectSpreadDown | MenuCommand::CopyObjectLook | MenuCommand::PasteObjectLook
            | MenuCommand::SetNewObjectLook | MenuCommand::ResetNewObjectLook | MenuCommand::ShapeAddText | MenuCommand::RemoveTextBox
            | MenuCommand::LinkTextBoxes | MenuCommand::UnlinkTextBoxes | MenuCommand::PreviousTextBox | MenuCommand::NextTextBox
            | MenuCommand::PictureCrop | MenuCommand::PictureOriginal | MenuCommand::PictureBrightness | MenuCommand::PictureContrast
            | MenuCommand::PictureGrayscale | MenuCommand::PictureBlackWhite | MenuCommand::PictureWatermark | MenuCommand::PictureTransparency
            | MenuCommand::PictureShadow | MenuCommand::PictureReflection | MenuCommand::PictureGlow | MenuCommand::PictureSoftEdge
            | MenuCommand::PictureMargins | MenuCommand::PictureStyle => self.run_object_command(hwnd, command),
            MenuCommand::ProtectObject => self.protect_body_object(hwnd),
            MenuCommand::ReleaseProtectedObjects => self.release_body_objects(hwnd),
            MenuCommand::ConvertHanja => self.convert_body_hanja(hwnd),
            MenuCommand::RegisterHanjaWord => self.register_hanja_word(hwnd),
            MenuCommand::InputHanjaByRadical => self.input_hanja(hwnd, false),
            MenuCommand::InputHanjaByMeaning => self.input_hanja(hwnd, true),
            MenuCommand::InsertMailMergeField => self.insert_mail_merge_field(hwnd),
            MenuCommand::MakeMailMerge => self.make_mail_merge(hwnd),
            MenuCommand::InsertOleObject => self.insert_ole_object(hwnd),
            MenuCommand::EditOleObject => self.edit_selected_ole_object(hwnd),
            MenuCommand::OleObjectProperties => self.edit_selected_ole_size(hwnd),
            MenuCommand::DefineKeyMacro => self.define_key_macro(hwnd),
            MenuCommand::RunKeyMacro => self.run_key_macro(hwnd),
            MenuCommand::StopKeyMacro => self.stop_key_macro(hwnd),
            MenuCommand::PauseKeyMacro => self.pause_key_macro(hwnd),
            MenuCommand::DocumentMacros => self.open_document_macros(hwnd),
            MenuCommand::RomanizeSelection => self.romanize_body_selection(hwnd),
            MenuCommand::InputHelperPhrases => self.open_body_phrases(hwnd),
            MenuCommand::ItemPageNumber => self.insert_item(hwnd, window_story_tools::Item::Page),
            MenuCommand::ItemPageCount => self.insert_item(hwnd, window_story_tools::Item::Total),
            MenuCommand::ItemPageOfCount => self.insert_item(hwnd, window_story_tools::Item::PageOfTotal),
            MenuCommand::ItemAuthor => self.insert_item(hwnd, window_story_tools::Item::Author),
            MenuCommand::ItemTitle => self.insert_item(hwnd, window_story_tools::Item::Title),
            MenuCommand::ItemLastSavedBy => self.insert_item(hwnd, window_story_tools::Item::LastSavedBy),
            MenuCommand::ItemCreated => self.insert_item(hwnd, window_story_tools::Item::Created),
            MenuCommand::ItemLastSaved => self.insert_item(hwnd, window_story_tools::Item::LastSaved),
            MenuCommand::ItemLastPrinted => self.insert_item(hwnd, window_story_tools::Item::LastPrinted),
            MenuCommand::ItemFileName => self.insert_item(hwnd, window_story_tools::Item::FileName),
            MenuCommand::ItemFilePath => self.insert_item(hwnd, window_story_tools::Item::FilePath),
            MenuCommand::ItemAuthorPageDate => self.insert_item(hwnd, window_story_tools::Item::AuthorPageDate),
            MenuCommand::InsertDocumentProperty => self.insert_document_property(hwnd),
            MenuCommand::ExpandPhrase => self.expand_body_phrase(hwnd),
            MenuCommand::PrivacyReplaceNow => self.privacy_replace_now(hwnd),
            MenuCommand::PrivacyFindReplace => self.open_privacy_replace(hwnd),
            MenuCommand::MakeContents => self.make_body_contents(hwnd),
            MenuCommand::InsertCrossReference => self.insert_cross_reference(hwnd),
            MenuCommand::CitationAdd => self.add_citation(hwnd),
            MenuCommand::CitationRefresh => self.refresh_citations(hwnd),
            MenuCommand::CitationManage => self.manage_citations(hwnd),
            MenuCommand::CitationBibliography => self.insert_bibliography(hwnd),
            MenuCommand::IndexMake => self.make_index(hwnd),
            MenuCommand::IndexMark => self.mark_index_word(hwnd),
            MenuCommand::PrivacyProtect => self.open_privacy_protect(hwnd),
            MenuCommand::PrivacyProtectSelection => self.protect_selected_text(hwnd),
            MenuCommand::PrivacyRelease => self.release_privacy(hwnd),
            MenuCommand::PrivacyPasswordChange => self.change_privacy_password(hwnd),
            MenuCommand::WordDictionary => self.open_word_dictionary(hwnd),
            MenuCommand::FullScreen => self.toggle_full_screen(hwnd),
            MenuCommand::MinimizeAllWindows => self.minimize_all_windows(hwnd),
            MenuCommand::RunPresentation => self.run_presentation(hwnd),
            MenuCommand::PresentationSettings => self.open_presentation_settings(hwnd),
            MenuCommand::PresentationRange => self.open_presentation_range(hwnd),
            MenuCommand::PreviousPresentationSection => self.go_to_presentation_section(hwnd, false),
            MenuCommand::NextPresentationSection => self.go_to_presentation_section(hwnd, true),
            MenuCommand::HanjaDictionary => self.open_hanja_dictionary(hwnd),
            MenuCommand::HancomDictionary => self.open_hancom_dictionary(hwnd, false),
            MenuCommand::Thesaurus => self.open_hancom_dictionary(hwnd, true),
            MenuCommand::ShowKeyboardLayout => self.show_keyboard_layout(hwnd),
            MenuCommand::ChangeKeyboardLayout => self.change_keyboard_layout(hwnd),
            MenuCommand::LabelDocument => self.make_label_document(hwnd),
            MenuCommand::LabelAddPage => self.add_label_page(hwnd),
            // Hangul draws a 글상자 with the mouse (Ctrl+N,B).
            MenuCommand::ShapeTextBox => self.begin_text_box_draw_mode(hwnd),
            MenuCommand::ProofMarkClipping => self.insert_proof_mark(hwnd, 0),
            MenuCommand::ProofMarkChange => self.insert_proof_mark(hwnd, 1),
            MenuCommand::ProofMarkErase => self.insert_proof_mark(hwnd, 2),
            MenuCommand::ProofMarkAttach => self.insert_proof_mark(hwnd, 3),
            MenuCommand::ProofMarkLineAttach => self.insert_proof_mark(hwnd, 4),
            MenuCommand::ProofMarkSawtooth => self.insert_proof_mark(hwnd, 5),
            MenuCommand::ProofMarkThinking => self.insert_proof_mark(hwnd, 6),
            MenuCommand::ProofMarkPraise => self.insert_proof_mark(hwnd, 7),
            MenuCommand::ProofMarkLine => self.insert_proof_mark(hwnd, 8),
            MenuCommand::ProofMarkSpace => self.insert_proof_mark(hwnd, 9),
            MenuCommand::ProofMarkInsert => self.insert_proof_mark(hwnd, 10),
            MenuCommand::ProofMarkSymbol => self.insert_proof_mark(hwnd, 11),
            MenuCommand::ProofMarkLineBreak => self.insert_proof_mark(hwnd, 12),
            MenuCommand::ProofMarkLineSpace => self.insert_proof_mark(hwnd, 13),
            MenuCommand::ProofMarkMemo => self.insert_proof_mark(hwnd, 14),
            MenuCommand::ProofMarkLineLink => self.insert_proof_mark(hwnd, 15),
            MenuCommand::ProofMarkTransfer => self.insert_proof_mark(hwnd, 16),
            MenuCommand::ProofMarkLineTransfer => self.insert_proof_mark(hwnd, 17),
            MenuCommand::ProofMarkRightMove => self.insert_proof_mark(hwnd, 18),
            MenuCommand::ProofMarkLeftMove => self.insert_proof_mark(hwnd, 19),
            MenuCommand::ProofMarkDataLink => self.insert_proof_mark(hwnd, 20),
            MenuCommand::ToggleProofMarks => {
                crate::hangul_chrome::toggle_view_flag("교정 부호");
                invalidate(hwnd);
                self.refresh_chrome();
            }
            MenuCommand::SplitNone => self.set_edit_split(hwnd, 0),
            MenuCommand::SplitHorizontal => self.set_edit_split(hwnd, 1),
            MenuCommand::SplitVertical => self.set_edit_split(hwnd, 2),
            MenuCommand::SplitBoth => self.set_edit_split(hwnd, 3),
            MenuCommand::ManuscriptDocument => self.make_manuscript_document(hwnd),
            MenuCommand::PageMarginsBasic | MenuCommand::PageMarginsNarrow | MenuCommand::PageMarginsNormal | MenuCommand::PageMarginsWide
            | MenuCommand::PageMarginsCustom | MenuCommand::SectionThreeColumns | MenuCommand::SectionLeftColumns
            | MenuCommand::SectionRightColumns | MenuCommand::LineNumbersShow | MenuCommand::LineNumbersSkipParagraph
            | MenuCommand::MoveToLeftColumn | MenuCommand::MoveToRightColumn | MenuCommand::InsertCurrentPageNumber
            | MenuCommand::InsertPageCount | MenuCommand::InsertPageNumberOfCount | MenuCommand::InsertPageNumberDialog =>
                self.run_section_tool(hwnd, command),
            MenuCommand::PagePortrait => self.set_page_orientation(hwnd, jueony_editor_native::PageOrientation::Portrait),
            MenuCommand::PageLandscape => self.set_page_orientation(hwnd, jueony_editor_native::PageOrientation::Landscape),
            MenuCommand::RefreshContents => self.refresh_body_contents(hwnd, false),
            MenuCommand::RefreshAllContents => self.refresh_body_contents(hwnd, true),
            MenuCommand::MarkContentsTitle => self.mark_body_contents(hwnd, false),
            MenuCommand::HideContents => self.mark_body_contents(hwnd, true),
            MenuCommand::InputHelperOverlap => self.overlap_body_characters(hwnd),
            MenuCommand::InputHelperLoanword => self.convert_body_loanword(hwnd),
            MenuCommand::InputHelperRomanRegister => self.register_body_romanization(hwnd),
            MenuCommand::ToggleHanjaReading => {
                crate::hangul_chrome::toggle_view_flag("한자 발음 표시");
                invalidate(hwnd);
                self.refresh_chrome();
            }
            MenuCommand::AcceptTrackedChanges => self.accept_tracked_changes(hwnd),
            MenuCommand::RejectTrackedChanges => self.reject_tracked_changes(hwnd),
            MenuCommand::ShowOriginalText | MenuCommand::ShowOriginalWithChanges | MenuCommand::ShowFinalWithChanges | MenuCommand::ShowFinalText => {
                self.show_tracked_view(hwnd, command)
            }
            MenuCommand::Bold => self.run_character_format(hwnd, CharacterCommand::Bold),
            MenuCommand::Italic => self.run_character_format(hwnd, CharacterCommand::Italic),
            MenuCommand::Underline => self.run_character_format(hwnd, CharacterCommand::Underline),
            MenuCommand::ParagraphStyle => self.choose_body_style(hwnd),
            MenuCommand::ParagraphStyleRename => self.rename_body_style(hwnd),
            MenuCommand::DeleteUnusedParagraphStyle => self.delete_unused_style(hwnd, false),
            MenuCommand::DeleteUnusedCharacterStyle => self.delete_unused_style(hwnd, true),
            MenuCommand::ParagraphStyleAlignment => self.change_style_definition_alignment(hwnd),
            MenuCommand::ParagraphStyleNext => self.change_next_paragraph_style(hwnd),
            MenuCommand::UserStyleShortcuts => self.configure_user_style_shortcut(hwnd),
            MenuCommand::PreviewStyleGallery => self.preview_style_gallery(hwnd),
            MenuCommand::ImportStyleGallery => self.import_gallery_paragraph(hwnd),
            MenuCommand::ApplyStyleGalleryShortcuts => self.apply_gallery_style_shortcuts(hwnd),
            MenuCommand::ParagraphBothMarginKeys => self.configure_both_margin_keys(hwnd),
            MenuCommand::CharacterStyleDefinition => self.edit_character_style_definition(hwnd),
            MenuCommand::CharacterStyleCreate => self.create_body_character_style(hwnd),
            MenuCommand::CharacterStyleRename => self.rename_stored_character_style(hwnd),
            MenuCommand::CharacterStyle => self.choose_character_style(hwnd),
            MenuCommand::ParagraphStyleCreate => self.create_body_style(hwnd),
            MenuCommand::ParagraphStyleImport => self.import_body_style(hwnd),
            MenuCommand::ExportParagraphStyle => self.export_body_style(hwnd),
            MenuCommand::ExportPortableParagraphStyles => self.export_portable_styles(hwnd),
            MenuCommand::ExportPortableParagraphStyleBundle => self.export_portable_style_bundle(hwnd),
            MenuCommand::ImportPortableParagraphStyles => self.import_portable_styles(hwnd),
            MenuCommand::ExportParagraphOutlineBinding => self.exchange_paragraph_outline_binding(hwnd, true),
            MenuCommand::ImportParagraphOutlineBinding => self.exchange_paragraph_outline_binding(hwnd, false),
            MenuCommand::ParagraphNumbering => self.change_paragraph_numbering(hwnd),
            MenuCommand::NumberBulletDialog => self.open_number_bullet_dialog(hwnd, crate::bullet_dialog::Tab::Numbering),
            MenuCommand::HeaderFooterDialog => self.run_file_command(hwnd, FileCommand::HeaderFooterDialog),
            MenuCommand::SectionSettings => self.open_section_settings(hwnd),
            MenuCommand::TextDirectionHorizontal => self.set_text_direction_here(hwnd, jueony_editor_native::TextDirection::Horizontal),
            MenuCommand::TextDirectionRotatedLatin => self.set_text_direction_here(hwnd, jueony_editor_native::TextDirection::RotatedLatin),
            MenuCommand::TextDirectionUprightLatin => self.set_text_direction_here(hwnd, jueony_editor_native::TextDirection::UprightLatin),
            MenuCommand::TextDirectionSettings => self.open_text_direction(hwnd),
            MenuCommand::CreateBasicNumbering => self.create_basic_numbering(hwnd),
            MenuCommand::CloneBasicNumbering => self.clone_basic_numbering(hwnd),
            MenuCommand::ParagraphOutline => self.change_paragraph_outline(hwnd),
            MenuCommand::ParagraphBullet => self.change_paragraph_bullet(hwnd),
            MenuCommand::CreateBasicBullet => self.create_basic_bullet(hwnd),
            MenuCommand::ParagraphSolidBackground | MenuCommand::ParagraphSolidBorder =>
                self.change_paragraph_decoration(hwnd, command == MenuCommand::ParagraphSolidBorder),
            MenuCommand::ParagraphFirstLineIndent => {
                if !self.tsf_is_composing() {
                    self.run_edit_key(hwnd, Preview::indent_body_first_line);
                }
            }
            MenuCommand::ParagraphSpacingAfter => {
                if !self.tsf_is_composing() {
                    self.run_edit_key(hwnd, Preview::space_after_body_paragraph);
                }
            }
            MenuCommand::FontHangul | MenuCommand::FontLatin | MenuCommand::FontHanja
            | MenuCommand::FontJapanese | MenuCommand::FontOther | MenuCommand::FontSymbol
            | MenuCommand::FontUser => self.choose_body_font(hwnd, command),
            MenuCommand::ParagraphLeft => self.align_body_paragraph(hwnd, ParagraphAlignment::Left),
            MenuCommand::ParagraphCenter => self.align_body_paragraph(hwnd, ParagraphAlignment::Center),
            MenuCommand::ParagraphRight => self.align_body_paragraph(hwnd, ParagraphAlignment::Right),
            MenuCommand::ParagraphJustify => self.align_body_paragraph(hwnd, ParagraphAlignment::Justify),
            MenuCommand::ParagraphDistribute => self.align_body_paragraph(hwnd, ParagraphAlignment::Distribute),
            MenuCommand::ParagraphSplit => self.align_body_paragraph(hwnd, ParagraphAlignment::Split),
            // Hangul's 찾기 (Ctrl+Q,F) is the 찾기 dialog; its 모두 찾기 lists the matches in the find pane.
            MenuCommand::Find if crate::find_dialog::find_all_pending() => self.show_find_pane(hwnd),
            MenuCommand::Find => self.open_find_dialog(hwnd, FindDialogMode::Find),
            MenuCommand::Replace => self.open_find_dialog(hwnd, FindDialogMode::Replace),
            MenuCommand::PreviousPage => self.navigate_document_page(hwnd, PageDirection::Previous),
            MenuCommand::NextPage => self.navigate_document_page(hwnd, PageDirection::Next),
            MenuCommand::FitPage => self.change_view(hwnd, |view, _, _, _| *view = View::fit()),
            MenuCommand::FitWidth => self.change_view(hwnd, |view, _, _, _| *view = View::from_preference(ViewPreferences::FitWidth)),
            MenuCommand::ActualSize => self.change_view(hwnd, |view, _, _, _| view.actual_size()),
            MenuCommand::SetZoomPercent => self.open_zoom_dialog(hwnd),
            MenuCommand::NextSplitPane | MenuCommand::ZoomLock | MenuCommand::PagesSingle | MenuCommand::PagesTwo | MenuCommand::PagesFacing
            | MenuCommand::PagesGrid | MenuCommand::PagesAuto | MenuCommand::ToggleHorizontalScrollBar | MenuCommand::ToggleVerticalScrollBar
            | MenuCommand::ToggleHorizontalRuler | MenuCommand::ToggleVerticalRuler | MenuCommand::PaneOutline | MenuCommand::PanePages
            | MenuCommand::PaneClipboard | MenuCommand::PaneStyles | MenuCommand::PaneBookmarks | MenuCommand::PaneObjects
            | MenuCommand::PaneQuickRun | MenuCommand::PaneDictionary | MenuCommand::PaneSide | MenuCommand::HanjaReadingSettings
            | MenuCommand::ToggleUserToolbar | MenuCommand::ToggleAutoKeyboard | MenuCommand::OptionalModules => self.run_view_command(hwnd, command),
            MenuCommand::SaveStartupView => self.save_startup_view(hwnd, self.view.get().preference(),
                "현재 배율을 시작 보기로 저장했습니다."),
            MenuCommand::ResetStartupView => self.save_startup_view(hwnd, ViewPreferences::FitPage,
                "다음 문서부터 시작 보기를 쪽 맞춤으로 사용합니다."),
            MenuCommand::ExportStartupView => self.transfer_startup_view(hwnd, true),
            MenuCommand::ImportStartupView => self.transfer_startup_view(hwnd, false),
            MenuCommand::Workspaces => self.open_workspaces(hwnd),
            MenuCommand::WorkspaceChat => self.run_file_command(hwnd, FileCommand::ChatHistory),
            MenuCommand::WorkspaceNavigationPane => self.toggle_workspace_pane(hwnd),
            MenuCommand::RefreshWorkspaceDocuments => self.refresh_work_tree_from_menu(hwnd),
            MenuCommand::ReopenPreviousTabs => self.reopen_previous_tabs(hwnd),
            MenuCommand::OpenWorkspaceReference => self.open_selected_workspace_reference(hwnd),
            MenuCommand::WorkspaceChatPane => self.toggle_chat_pane(hwnd),
            MenuCommand::DocumentFocusView => self.toggle_document_focus(hwnd),
            MenuCommand::MacroReplace => self.run_file_command(hwnd, FileCommand::MacroReplace),
            MenuCommand::MacroLibrary => self.run_file_command(hwnd, FileCommand::MacroLibrary),
            MenuCommand::ModelPrompt => self.run_model_command(hwnd, ModelCommand::Prompt, None),
            MenuCommand::ModelShowRequestFailure => self.show_provider_failure(hwnd),
            MenuCommand::DeleteOpenAiKey => self.confirm_saved_key_deletion(hwnd, ProviderId::OpenAiResponses),
            MenuCommand::DeleteClaudeKey => self.confirm_saved_key_deletion(hwnd, ProviderId::AnthropicMessages),
            MenuCommand::DeleteGeminiKey => self.confirm_saved_key_deletion(hwnd, ProviderId::GeminiGenerateContent),
            MenuCommand::DeleteHyperClovaKey => self.confirm_saved_key_deletion(hwnd, ProviderId::HyperClovaChatCompletions),
            MenuCommand::ImportLegacyModelKeys => self.import_legacy_model_keys(hwnd),
            MenuCommand::ConnectGeminiGoogleAccount => self.connect_google_account(hwnd),
            MenuCommand::DisconnectGeminiGoogleAccount => self.disconnect_google_account(hwnd),
            MenuCommand::ConnectChatGptAccount => self.connect_chatgpt_account(hwnd),
            MenuCommand::DisconnectChatGptAccount => self.disconnect_chatgpt_account(hwnd),
            MenuCommand::ModelOpenAi => self.run_model_command(hwnd, ModelCommand::Prompt, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelClaude => self.run_model_command(hwnd, ModelCommand::Prompt, Some(ProviderId::AnthropicMessages)),
            MenuCommand::ModelGemini => self.run_model_command(hwnd, ModelCommand::Prompt, Some(ProviderId::GeminiGenerateContent)),
            MenuCommand::ModelHyperClova => self.run_model_command(hwnd, ModelCommand::Prompt, Some(ProviderId::HyperClovaChatCompletions)),
            MenuCommand::ModelOpenAiCompatible => self.run_model_command(hwnd, ModelCommand::LocalPrompt, None),
            MenuCommand::CheckLocalModelConnection => self.run_model_command(hwnd, ModelCommand::LocalConnectionCheck, None),
            MenuCommand::ModelReadSeed => self.run_model_command(hwnd, ModelCommand::ReadSeed, None),
            MenuCommand::ModelReadParagraph => self.run_model_command(hwnd, ModelCommand::ReadSeedParagraph, None),
            MenuCommand::ModelReviewReadParagraph => self.run_model_command(hwnd, ModelCommand::ReviewReadParagraph, None),
            MenuCommand::ModelEditReadParagraph => self.run_model_command(hwnd, ModelCommand::EditReadParagraph, None),
            MenuCommand::ModelEditLocalReadParagraph => self.run_model_command(hwnd, ModelCommand::EditLocalReadParagraph, None),
            MenuCommand::ModelShowReadRangeResult => self.show_verified_read_range_result(hwnd),
            MenuCommand::ModelAgentLoop => self.run_agent_loop_command(hwnd),
            MenuCommand::ModelAgentRunRecord => self.show_last_agent_run(hwnd),
            MenuCommand::ModelCharacterStyleDefinition => self.run_character_style_agent_command(hwnd),
            MenuCommand::ModelStyleImport => self.run_style_import_agent_command(hwnd),
            MenuCommand::ModelBasicDraftAgent => self.run_basic_draft_agent_command(hwnd),
            MenuCommand::ModelFormAgent => self.run_form_agent_command(hwnd),
            MenuCommand::ModelReferenceQuestion => self.run_reference_question_command(hwnd),
            MenuCommand::ModelGalleryImport => self.run_gallery_import_agent_command(hwnd),
            MenuCommand::ModelStyleOrder => self.run_style_order_agent_command(hwnd),
            MenuCommand::ModelStyleShortcut => self.run_style_shortcut_agent_command(hwnd),
            MenuCommand::ModelStyleShortcutUndo => self.undo_agent_style_shortcut(hwnd),
            MenuCommand::ModelAgentRecipe => self.run_agent_recipe_command(hwnd),
            MenuCommand::ModelUndoReadRangeEdit => self.undo_verified_read_range_edit(hwnd),
            MenuCommand::ModelReopenLocalSummary => self.reopen_approved_local_summary(hwnd),
            MenuCommand::ModelClearLocalSummary => {
                if !self.file_prompt.get() && !self.model_session.has_request() && !self.model_session.has_review() {
                    let notice = if self.approved_local_summary.take().is_some() {
                        "최근 승인한 로컬 요약을 지웠습니다."
                    } else {
                        "지울 로컬 요약이 없습니다."
                    };
                    self.set_notice(hwnd, notice);
                }
            }
            MenuCommand::ModelRewrite => self.run_model_command(hwnd, ModelCommand::Rewrite, None),
            MenuCommand::ModelBookmark => self.run_model_command(hwnd, ModelCommand::Bookmark, None),
            MenuCommand::ModelBookmarkRename => self.run_model_command(hwnd, ModelCommand::BookmarkRename, None),
            MenuCommand::ModelBookmarkDelete => self.run_model_command(hwnd, ModelCommand::BookmarkDelete, None),
            MenuCommand::ModelHeaderFooterText => self.run_model_command(hwnd, ModelCommand::HeaderFooterText, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelHeaderFooterBold => self.run_model_command(hwnd, ModelCommand::HeaderFooterBold, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelHeaderFooterAlignment => self.run_model_command(hwnd, ModelCommand::HeaderFooterAlignment, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelMasterLine => self.run_model_command(hwnd, ModelCommand::MasterLine { delete: false }, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelDeleteMasterLine => self.run_model_command(hwnd, ModelCommand::MasterLine { delete: true }, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelSolidBackground => self.run_model_command(hwnd, ModelCommand::SolidBackground, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelNextStyle => self.run_model_command(hwnd, ModelCommand::NextStyle, None),
            MenuCommand::ModelApplyStyle => self.run_model_command(hwnd, ModelCommand::ApplyStyle, None),
            MenuCommand::ModelBlankTable => self.run_model_command(hwnd, ModelCommand::BlankTable, None),
            MenuCommand::ModelCreateBasicNumbering => self.run_model_command(hwnd, ModelCommand::BasicListCreate { bullet: false }, None),
            MenuCommand::ModelBodyWeight => self.run_model_command(hwnd, ModelCommand::BodyWeight, None),
            MenuCommand::ModelBodyParagraphFormat => self.run_model_command(hwnd, ModelCommand::BodyParagraphFormat, None),
            MenuCommand::ModelChangeStoredList => self.run_model_command(hwnd, ModelCommand::ChangeStoredList, None),
            MenuCommand::ModelCreateBasicBullet => self.run_model_command(hwnd, ModelCommand::BasicListCreate { bullet: true }, None),
            MenuCommand::ModelBodyParagraphInsert => self.run_model_command(hwnd, ModelCommand::BodyParagraphInsert, None),
            MenuCommand::ModelStyleCreate => self.run_model_command(hwnd, ModelCommand::StyleCreate, None),
            MenuCommand::ModelParagraphOutline => self.run_model_command(hwnd, ModelCommand::ParagraphOutline, None),
            MenuCommand::AgentCreateBasicNumbering => self.review_local_numbering_creation(hwnd),
            MenuCommand::AgentClearParagraphNumbering => self.review_local_numbering_clear(hwnd),
            MenuCommand::AgentParagraphTabs => self.review_local_paragraph_tabs(hwnd),
            MenuCommand::AgentParagraphBackground => self.review_local_paragraph_decoration(hwnd, false),
            MenuCommand::AgentParagraphBorder => self.review_local_paragraph_decoration(hwnd, true),
            MenuCommand::AgentCreateBasicBullet => self.review_local_bullet_creation(hwnd),
            MenuCommand::ModelNumberingClone => self.run_model_command(hwnd, ModelCommand::NumberingClone, None),
            MenuCommand::ModelStyleRename => self.run_model_command(hwnd, ModelCommand::StyleRename, None),
            MenuCommand::ModelStoredSum => self.run_model_command(hwnd, ModelCommand::StoredSum, None),
            MenuCommand::ModelStoredFormulaEdit => self.run_model_command(hwnd, ModelCommand::StoredFormulaEdit, None),
            MenuCommand::ModelCopyFill => self.run_model_command(hwnd, ModelCommand::CopyFill, None),
            MenuCommand::ModelFormulaFill => self.run_model_command(hwnd, ModelCommand::FormulaFill, None),
            MenuCommand::ModelDateIntervalFill => self.run_model_command(hwnd, ModelCommand::DateIntervalFill, None),
            MenuCommand::ModelMonthFill => self.run_model_command(hwnd, ModelCommand::MonthFill, None),
            MenuCommand::ModelSectionTabs => self.run_model_command(hwnd, ModelCommand::SectionTabs, None),
            MenuCommand::ModelNestedTopCaption => self.run_model_command(hwnd, ModelCommand::PositionedNestedCaption(crate::preview::nested_table_read::NestedCaptionCommand::Replace(Some(jueony_editor_native::NestedVerticalCaption::Top))), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelNestedBottomCaption => self.run_model_command(hwnd, ModelCommand::PositionedNestedCaption(crate::preview::nested_table_read::NestedCaptionCommand::Replace(Some(jueony_editor_native::NestedVerticalCaption::Bottom))), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelNestedSideCaption => self.run_model_command(hwnd, ModelCommand::PositionedNestedCaption(crate::preview::nested_table_read::NestedCaptionCommand::Replace(None)), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelCreateNestedTopCaption => self.run_model_command(hwnd, ModelCommand::PositionedNestedCaption(crate::preview::nested_table_read::NestedCaptionCommand::Create(jueony_editor_native::NestedVerticalCaption::Top)), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelCreateNestedBottomCaption => self.run_model_command(hwnd, ModelCommand::PositionedNestedCaption(crate::preview::nested_table_read::NestedCaptionCommand::Create(jueony_editor_native::NestedVerticalCaption::Bottom)), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelDeleteNestedTopCaption => self.run_model_command(hwnd, ModelCommand::PositionedNestedCaption(crate::preview::nested_table_read::NestedCaptionCommand::Remove(jueony_editor_native::NestedVerticalCaption::Top)), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelDeleteNestedBottomCaption => self.run_model_command(hwnd, ModelCommand::PositionedNestedCaption(crate::preview::nested_table_read::NestedCaptionCommand::Remove(jueony_editor_native::NestedVerticalCaption::Bottom)), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelNestedCellText => self.run_model_command(hwnd, ModelCommand::NestedCellText, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelNestedSpanMerge => self.run_model_command(hwnd, ModelCommand::NestedSpan(false), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelNestedSpanSplit => self.run_model_command(hwnd, ModelCommand::NestedSpan(true), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelTableRowSplit => self.run_model_command(hwnd, ModelCommand::TableRowSplit, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelSectionColumns => self.run_model_command(hwnd, ModelCommand::SectionColumns, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelSectionPaper => self.run_model_command(hwnd, ModelCommand::SectionPaper, None),
            MenuCommand::ModelSectionPageBorder => self.run_model_command(hwnd, ModelCommand::SectionLayout(
                crate::agent_review::section_layout::SectionLayoutKind::PageBorder), None),
            MenuCommand::ModelSectionGradient => self.run_model_command(hwnd, ModelCommand::SectionLayout(
                crate::agent_review::section_layout::SectionLayoutKind::Gradient), None),
            MenuCommand::ModelSectionPaperRange => self.run_model_command(hwnd, ModelCommand::SectionLayout(
                crate::agent_review::section_layout::SectionLayoutKind::PaperRange), None),
            MenuCommand::ModelMasterPosition => self.run_model_command(hwnd, ModelCommand::SectionLayout(
                crate::agent_review::section_layout::SectionLayoutKind::MasterPosition), None),
            MenuCommand::ModelSectionBreak => self.run_model_command(hwnd, ModelCommand::SectionBreak, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelSectionMerge => self.run_model_command(hwnd, ModelCommand::SectionMerge, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelRemoveEmptySection => self.run_model_command(hwnd, ModelCommand::RemoveEmptySection, Some(ProviderId::OpenAiResponses)),
            MenuCommand::AgentCreateHeader => self.review_local_header_footer(hwnd, HeaderFooterKind::Header, false),
            MenuCommand::AgentCreateFooter => self.review_local_header_footer(hwnd, HeaderFooterKind::Footer, false),
            MenuCommand::ModelCreateHeader => self.run_model_command(hwnd, ModelCommand::HeaderFooterCreation(HeaderFooterKind::Header), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelCreateFooter => self.run_model_command(hwnd, ModelCommand::HeaderFooterCreation(HeaderFooterKind::Footer), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelDeleteHeader => self.run_model_command(hwnd, ModelCommand::HeaderFooterDeletion(HeaderFooterKind::Header), Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelDeleteFooter => self.run_model_command(hwnd, ModelCommand::HeaderFooterDeletion(HeaderFooterKind::Footer), Some(ProviderId::OpenAiResponses)),
            MenuCommand::AgentDeleteHeader => self.review_local_header_footer(hwnd, HeaderFooterKind::Header, true),
            MenuCommand::AgentDeleteFooter => self.review_local_header_footer(hwnd, HeaderFooterKind::Footer, true),
            MenuCommand::ModelPageHide => self.run_model_command(hwnd, ModelCommand::PageHide, None),
            MenuCommand::ModelLineNumbers => self.run_model_command(hwnd, ModelCommand::LineNumbers, None),
            MenuCommand::ModelSplitPrimary => self.run_model_command(hwnd, ModelCommand::SplitPrimary, None),
            MenuCommand::ModelInsertFirstRepeatedTitleRow => self.run_model_command(hwnd, ModelCommand::InsertFirstRepeatedTitleRow, None),
            MenuCommand::ModelInsertLastRepeatedTitleRow => self.run_model_command(hwnd, ModelCommand::InsertLastRepeatedTitleRow, None),
            MenuCommand::ModelInsertVerticalMergeRow => self.run_model_command(hwnd, ModelCommand::InsertVerticalMergeRow, None),
            MenuCommand::ModelInsertRepeatedBodyRow => self.run_model_command(hwnd, ModelCommand::InsertRepeatedBodyRow, None),
            MenuCommand::ModelInsertSimpleRow => self.run_model_command(hwnd, ModelCommand::InsertSimpleRow, None),
            MenuCommand::ModelDeleteEmptyFirstTitleRow => self.run_model_command(hwnd, ModelCommand::DeleteEmptyFirstTitleRow, None),
            MenuCommand::ModelDeleteEmptyLastTitleRow => self.run_model_command(hwnd, ModelCommand::DeleteEmptyLastTitleRow, None),
            MenuCommand::ModelDeleteVerticalMergeRow => self.run_model_command(hwnd, ModelCommand::DeleteVerticalMergeRow, None),
            MenuCommand::ModelDeleteRepeatedBodyRow => self.run_model_command(hwnd, ModelCommand::DeleteRepeatedBodyRow, None),
            MenuCommand::ModelDeleteEmptyRow => self.run_model_command(hwnd, ModelCommand::DeleteEmptyRow, None),
            MenuCommand::ModelDeleteEmptyColumn => self.run_model_command(hwnd, ModelCommand::DeleteEmptyColumn, None),
            MenuCommand::ModelInsertSimpleColumn => self.run_model_command(hwnd, ModelCommand::InsertSimpleColumn, None),
            MenuCommand::AgentCellFill => self.review_local_cell_fill(hwnd),
            MenuCommand::AgentCellVerticalAlignment => self.review_local_cell_vertical_alignment(hwnd),
            MenuCommand::ModelCellAlignment => self.run_model_command(hwnd, ModelCommand::CellAlignment, None),
            MenuCommand::ModelCellBold => self.run_model_command(hwnd, ModelCommand::CellBold, None),
            MenuCommand::AgentCellBold => self.review_local_cell_bold(hwnd),
            MenuCommand::ModelCellPadding => self.run_model_command(hwnd, ModelCommand::CellPadding, None),
            MenuCommand::ModelRowHeight => self.run_model_command(hwnd, ModelCommand::RowHeight, None),
            MenuCommand::ModelCellWidth => self.run_model_command(hwnd, ModelCommand::CellWidth, None),
            MenuCommand::ModelRectangleMerge => self.run_model_command(hwnd, ModelCommand::RectangleMerge, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelAssignTitles => self.run_model_command(hwnd, ModelCommand::AssignTitles, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelRepeatTitles => self.run_model_command(hwnd, ModelCommand::RepeatTitles, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelTablePageBreak => self.run_model_command(hwnd, ModelCommand::TablePageBreak, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelJoinTables => self.run_model_command(hwnd, ModelCommand::JoinTables, None),
            MenuCommand::ModelEqualColumns => self.run_model_command(
                hwnd, ModelCommand::TableGeometry(crate::agent_review::agent_table_geometry::TableGeometryKind::EqualColumns),
                Some(ProviderId::OpenAiResponses),
            ),
            MenuCommand::ModelColumnWidthMm => self.run_model_command(
                hwnd, ModelCommand::TableGeometry(crate::agent_review::agent_table_geometry::TableGeometryKind::ColumnWidth),
                Some(ProviderId::OpenAiResponses),
            ),
            MenuCommand::ModelEqualRows => self.run_model_command(
                hwnd, ModelCommand::TableGeometry(crate::agent_review::agent_table_geometry::TableGeometryKind::EqualRows),
                Some(ProviderId::OpenAiResponses),
            ),
            MenuCommand::ModelBodyCandidates => self.run_model_command(hwnd, ModelCommand::BodyCandidates, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelBodyDraft => self.run_model_command(hwnd, ModelCommand::BodyDraft, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelReadSuggestion => self.run_model_command(hwnd, ModelCommand::ReadSuggestion { retry: false }, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelLayoutAudit => self.run_model_command(hwnd, ModelCommand::LayoutAudit, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelLocalLayoutAudit => self.run_model_command(hwnd, ModelCommand::LocalLayoutAudit, None),
            MenuCommand::ModelLocalCombinedLayoutAudit => self.run_model_command(hwnd, ModelCommand::LocalCombinedLayoutAudit, None),
            MenuCommand::ModelLocalCellRead => self.run_model_command(hwnd, ModelCommand::LocalCellRead, None),
            MenuCommand::ModelLocalBodyRead => self.run_model_command(hwnd, ModelCommand::LocalBodyRead, None),
            MenuCommand::ModelCombinedLayoutAudit => self.run_model_command(hwnd, ModelCommand::CombinedLayoutAudit, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelSubdivideThirds => self.run_model_command(hwnd, ModelCommand::Subdivision { rows: 1, columns: 3 }, None),
            MenuCommand::ModelSubdivideBoundedGrid => self.run_model_command(hwnd, ModelCommand::BoundedSubdivision, None),
            MenuCommand::ModelSubdivideChosenGrid => self.run_model_command(hwnd, ModelCommand::ChosenSubdivision, None),
            MenuCommand::ModelSubdivideVerticalThirds => self.run_model_command(hwnd, ModelCommand::Subdivision { rows: 3, columns: 1 }, None),
            MenuCommand::ModelSubdivideWide => self.run_model_command(hwnd, ModelCommand::Subdivision { rows: 1, columns: 2 }, None),
            MenuCommand::ModelSubdivideTall => self.run_model_command(hwnd, ModelCommand::Subdivision { rows: 2, columns: 1 }, None),
            MenuCommand::ModelSubdivideGrid => self.run_model_command(hwnd, ModelCommand::Subdivision { rows: 2, columns: 2 }, None),
            MenuCommand::ModelSimpleCellText => self.run_model_command(hwnd, ModelCommand::SimpleCellText, None),
            MenuCommand::ModelSimpleCellTextWithExcel => self.run_model_command(hwnd, ModelCommand::SimpleCellTextWithExcel, Some(ProviderId::OpenAiResponses)),
            MenuCommand::ModelReplacePrimaryChar => self.run_model_command(hwnd, ModelCommand::ReplacePrimaryChar, None),
            MenuCommand::ModelReplacePrimary => self.run_model_command(hwnd, ModelCommand::ReplacePrimary, None),
            MenuCommand::ModelWithReference => self.run_model_command(hwnd, ModelCommand::WithReference, None),
            MenuCommand::ResumeReferenceSearch => self.resume_reference_search(hwnd),
            MenuCommand::ModelCitationRewrite => self.run_model_command(hwnd, ModelCommand::CitationRewrite, Some(ProviderId::OpenAiResponses)),
            MenuCommand::PasteChoice | MenuCommand::DeleteSelection | MenuCommand::FindNext | MenuCommand::ToggleCellBlock
            | MenuCommand::ExpandBlockSelection | MenuCommand::BodySuperscript | MenuCommand::BodySubscript
            | MenuCommand::BodySizeLarger | MenuCommand::BodySizeSmaller | MenuCommand::ZoomIn | MenuCommand::ZoomOut
            | MenuCommand::NextDocumentTab | MenuCommand::PreviousDocumentTab | MenuCommand::ShowShortcutMatrix
            | MenuCommand::ShowHangulCommandMap | MenuCommand::SelectBlockColumns | MenuCommand::SelectBlockRows
            | MenuCommand::QuickHangingIndent | MenuCommand::NormalCharacterShape | MenuCommand::InsertColumnBreak
            | MenuCommand::PreviousCaretPosition | MenuCommand::NextCaretPosition | MenuCommand::ToggleBasicToolbar
            | MenuCommand::ToggleFormatToolbar | MenuCommand::CustomizeToolbars
            | MenuCommand::InsertMultiColumnBreak | MenuCommand::MultiColumnBreakDialog => self.run_hangul_menu_command(hwnd, command),
            MenuCommand::HighlightText | MenuCommand::RemoveHighlight | MenuCommand::HighlightColour | MenuCommand::PreviousHighlight
            | MenuCommand::NextHighlight | MenuCommand::NarrowerSpacing | MenuCommand::WiderSpacing | MenuCommand::NarrowerRatio
            | MenuCommand::WiderRatio | MenuCommand::CharacterBorder | MenuCommand::Strikethrough | MenuCommand::TextColourBlack
            | MenuCommand::TextColourRed | MenuCommand::TextColourBlue | MenuCommand::TextColourPurple | MenuCommand::TextColourGreen
            | MenuCommand::TextColourYellow | MenuCommand::TextColourCyan | MenuCommand::TextColourWhite | MenuCommand::SingleLineInput
            | MenuCommand::KeepWithNextParagraph | MenuCommand::ProtectParagraph | MenuCommand::ToggleNumbering | MenuCommand::ToggleBullet
            | MenuCommand::TogglePictureBullet | MenuCommand::BulletDialog | MenuCommand::PictureBulletDialog | MenuCommand::InsertLineTabs
            | MenuCommand::RemoveLineTabs | MenuCommand::StyleMadang | MenuCommand::InsertTableGrid | MenuCommand::ApplyStyle11
            | MenuCommand::ApplyStyle12 | MenuCommand::ApplyStyle13 | MenuCommand::ApplyStyle14 | MenuCommand::ApplyStyle15
            | MenuCommand::ApplyStyle16 | MenuCommand::ApplyStyle17 | MenuCommand::ApplyStyle18 | MenuCommand::ApplyStyle19
            | MenuCommand::ApplyStyle20 => {
                self.run_text_format_command(hwnd, command);
            }
            MenuCommand::ShowProductLicense => self.show_license_notice(hwnd, crate::license_notices::NoticeView::Product),
            MenuCommand::ShowThirdPartyNotices => self.show_license_notice(hwnd, crate::license_notices::NoticeView::ThirdParty),
            MenuCommand::ShowEngineNotices => self.show_license_notice(hwnd, crate::license_notices::NoticeView::Engine),
            MenuCommand::ShowSvg2PdfNotices => self.show_license_notice(hwnd, crate::license_notices::NoticeView::Svg2Pdf),
            MenuCommand::ShowRustCrateNotices => self.show_license_notice(hwnd, crate::license_notices::NoticeView::RustCrates),
            MenuCommand::ShowRustLibraryNotices => self.show_license_notice(hwnd, crate::license_notices::NoticeView::RustLibrary),
        }
        true
    }

    pub(super) fn prepare_edit_menu(&self, hwnd: HWND, popup: WPARAM) -> bool {
        let Some(menu) = crate::document_menu::edit_popup(hwnd, popup) else { return false };
        let preview = self.preview.try_borrow().ok().filter(|_| !self.file_prompt.get() && !self.tsf_is_composing());
        crate::document_menu::refresh_edit_popup(menu, preview.as_deref(), || self.active_document_allows_cell_edit());
        if self.group_text_highlight.borrow().is_some() {
            MenuCommand::EditTextBox.set_available(menu, preview.as_deref().is_some_and(|preview| {
                self.active_document_allows_cell_edit()
                    && (self.selected_group_text_box_view(hwnd, preview)
                        .is_some_and(|(selected, hit, _)| selected.frame.page == 0 && hit.root_bounds.is_some())
                        || self.selected_nested_group_text_box_view(hwnd, preview).is_some()
                        || self.group_text_highlight.borrow().as_ref().is_some_and(|selected| {
                            preview.text_box_place_at(selected.point.0, selected.point.1).is_some()
                        }))
            }));
            MenuCommand::ViewTextBoxParagraphs.set_available(menu, preview.as_deref().is_some_and(|preview| {
                self.selected_group_text_box_view(hwnd, preview).is_some()
                    || self.selected_nested_group_text_box_view(hwnd, preview).is_some()
            }));
        }
        let fonts = preview.as_deref().map_or([false; 7], Preview::body_font_menu_availability);
        let fonts = if fonts.contains(&true) && self.body_font_context_allows_edit() { fonts } else { [false; 7] };
        crate::document_menu::refresh_font_submenu(menu, fonts);
        MenuCommand::Paste.set_available(menu, preview.as_deref().is_some_and(|preview| {
            self.active_document_allows_cell_edit()
                && (WindowsClipboard::paste_format().is_some_and(|format| preview.can_paste_format(format))
                    || (!cfg!(test) && crate::clipboard::holds_anything() && preview.can_paste_piece()))
        }));
        let (last_caption, first_caption) = preview.as_deref().map_or((false, false), |preview| {
            if !self.active_document_allows_cell_edit() {
                return (false, false);
            }
            (preview.selected_caption_for_edit().is_ok(), preview.first_table_caption_for_edit().is_ok())
        });
        let numbered = preview.as_deref().is_some_and(|preview| matches!(preview.caption_state(), Some(Some(_))));
        MenuCommand::EditObjectCaption.set_available(menu, last_caption || (numbered && self.active_document_allows_cell_edit()));
        MenuCommand::EditFirstTableCaption.set_available(menu, first_caption);
        let visible_endnote = preview.as_deref().is_some_and(|preview| {
            matches!(preview.body_note_for_edit(BodyNoteKind::Endnote), Ok(Some(_)))
        });
        MenuCommand::ViewBodyEndnote.set_available(menu, visible_endnote);
        MenuCommand::AddEndnote.set_available(menu, self.active_document_allows_cell_edit()
            && preview.as_deref().is_some_and(|preview| preview.body_insertion().is_ok()));
        MenuCommand::EditEndnote.set_available(menu,
            visible_endnote && self.active_document_allows_cell_edit());
        MenuCommand::EditFootnote.set_available(menu, preview.as_deref().is_some_and(|preview| {
            if preview.text_box_footnote_view().is_some() {
                return true;
            }
            let kind = BodyNoteKind::Footnote;
            let Ok(Some((version, address, _))) = preview.body_note_for_edit(kind) else { return false };
            preview.read_only_footnote_dialog_text(version, address).is_some()
                || self.active_document_allows_cell_edit()
        }));
        self.refresh_hangul_edit_items(menu, preview.as_deref());
        for (command, back) in [(MenuCommand::HyperlinkBack, true), (MenuCommand::HyperlinkForward, false)] {
            command.set_available(menu, preview.is_some() && super::window_hyperlink_history::hyperlink_history_has(back));
        }
        true
    }
}
