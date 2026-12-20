use super::*;

/// Commands that only change the shape of the block, which may run over tables and sections.
pub(super) fn formats_selection(command: MenuCommand) -> bool {
    use MenuCommand::*;
    matches!(command,
        CharacterShapeDialog | ParagraphShapeDialog | CaptureBodyFormat | Bold | Italic | Underline | Strikethrough
        | BodySuperscript | BodySubscript | BodySizeLarger | BodySizeSmaller | NormalCharacterShape
        | HighlightText | RemoveHighlight | HighlightColour | NarrowerSpacing | WiderSpacing | NarrowerRatio | WiderRatio | CharacterBorder
        | TextColourBlack | TextColourRed | TextColourBlue | TextColourPurple | TextColourGreen | TextColourYellow | TextColourCyan | TextColourWhite
        | ParagraphLeft | ParagraphCenter | ParagraphRight | ParagraphJustify | ParagraphDistribute | ParagraphSplit
        | ParagraphFirstLineIndent | ParagraphSpacingAfter | SingleLineInput | KeepWithNextParagraph | ProtectParagraph
        | PrivacyProtectSelection
        | ToggleNumbering | ToggleBullet | TogglePictureBullet | BulletDialog | PictureBulletDialog
        | ApplyStyle11 | ApplyStyle12 | ApplyStyle13 | ApplyStyle14 | ApplyStyle15 | ApplyStyle16 | ApplyStyle17 | ApplyStyle18 | ApplyStyle19 | ApplyStyle20)
}

impl WindowState {
    pub(super) fn release_read_only_section_selection(&self, hwnd: HWND) {
        if let Ok(mut preview) = self.preview.try_borrow_mut() {
            if preview.has_read_only_body_span() {
                preview.cancel_read_only_body_span();
                invalidate(hwnd);
            }
        }
    }

    pub(super) fn independent_read_only_shortcut(&self, input: WPARAM, key: u16, control: bool, shift: bool) -> bool {
        self.reference_focus_key(WM_KEYDOWN, input)
            || matches!(find_shortcut(key, control, shift), Some(FindDialogMode::Find))
            || (key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F6.0 && control == shift)
            || (control && matches!(key, 0x30 | 0x31))
            || (control && [VK_OEM_PLUS.0, VK_ADD.0, VK_OEM_MINUS.0, VK_SUBTRACT.0].contains(&key))
            || matches!(file_shortcut(key, control, shift),
                Some(FileCommand::Save | FileCommand::SaveNew | FileCommand::Open | FileCommand::New
                    | FileCommand::NewTab | FileCommand::OpenInNewTab | FileCommand::CloseTab | FileCommand::Close
                    | FileCommand::ExportPdf | FileCommand::Print(_)))
    }

    pub(super) fn read_only_section_key(&self, hwnd: HWND, input: WPARAM, flags: LPARAM) -> bool {
        let Ok((section_view, object_view)) = self.preview.try_borrow().map(|preview| {
            (preview.has_read_only_body_span(), preview.has_read_only_direct_objects())
        }) else { return false };
        if !section_view && !object_view {
            return false;
        }
        // 글자 크기, 첨자, 글꼴 and 문단 여백 keys format the block wherever it runs.
        if !object_view && (window_paragraph_measure::measure_shortcut(WM_KEYDOWN, input).is_some()
            || window_body_size::body_size_shortcut(WM_KEYDOWN, input).is_some()
            || window_body_size::body_script_shortcut(WM_KEYDOWN, input)
            || window_body_size::direct_body_format_shortcut(WM_KEYDOWN, input).is_some())
        {
            return false;
        }
        let key = input.0 as u16;
        let control = pressed(VK_CONTROL.0);
        let shift = pressed(VK_SHIFT.0);
        if key == VK_ESCAPE.0 {
            if object_view {
                self.run_edit_key(hwnd, Preview::clear_picture_pair_focus);
            } else {
                self.run_edit_key(hwnd, Preview::cancel_read_only_body_span);
            }
        } else if self.independent_read_only_shortcut(input, key, control, shift)
        {
            if flags.0 & PREVIOUS_KEY_STATE == 0 {
                self.release_read_only_section_selection(hwnd);
                self.key(hwnd, input, flags);
            }
        } else if key == VK_DELETE.0 || key == VK_BACK.0 || (control && [VK_C.0, VK_X.0].contains(&key))
            || (section_view && control && [VK_V.0, VK_B.0, VK_I.0, VK_U.0].contains(&key))
        {
            self.key(hwnd, input, flags);
        } else if key == VK_LEFT.0 || key == VK_RIGHT.0 || key == VK_UP.0 || key == VK_DOWN.0
            || key == VK_PRIOR.0 || key == VK_NEXT.0
            || (control && (key == VK_TAB.0 || (section_view
                && (key == VK_C.0 || body_select_all_shortcut(key, control, shift)
                    || body_selection_edge_key(key, shift).is_some()))))
        {
            self.key(hwnd, input, flags);
        }
        true
    }
}
