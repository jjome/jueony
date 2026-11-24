use super::*;
use crate::document_tabs::DocumentTabId;
use jueony_editor_native::BodyObjectAddress;
use windows::Win32::UI::WindowsAndMessaging::IDYES;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct CapturedInlinePng {
    tab: Option<DocumentTabId>,
    version: DocumentVersion,
    pub(super) page: u32,
    owner: BodyObjectAddress,
}

impl WindowState {
    pub(super) fn capture_inline_png(&self, hwnd: HWND) {
        self.inline_png.set(None);
        let source = self.preview.borrow().capture_inline_png_copy();
        let Ok((version, page, owner)) = source else {
            return self.set_notice(hwnd, "표시된 쪽의 지원되는 인라인 PNG 한 개를 선택하세요.");
        };
        self.inline_png.set(Some(CapturedInlinePng { tab: self.active_document_tab(), version, page, owner }));
        self.set_notice(hwnd, "PNG를 복사했습니다. 같은 문서의 다른 본문 문단에서 앱 전용 붙여넣기를 사용하세요.");
    }

    pub(super) fn paste_inline_png(&self, hwnd: HWND) {
        let Some(source) = self.inline_png.get() else {
            return self.set_notice(hwnd, "먼저 본문 PNG를 앱 전용으로 복사하세요.");
        };
        if self.active_document_tab() != source.tab {
            return self.set_notice(hwnd, "PNG를 복사한 문서 탭에서만 붙여넣을 수 있습니다.");
        }
        let destination = self.preview.borrow().inline_png_copy_destination(source.version, source.owner);
        let Ok(at) = destination else {
            return self.set_notice(hwnd, "복사한 문서에서 다른 일반 본문 문단에 선택 없이 캐럿을 놓으세요. 문서가 바뀌었다면 다시 복사하세요.");
        };
        let accepted = unsafe {
            MessageBoxW(Some(hwnd), w!("현재 본문 위치에 같은 바이트와 크기의 PNG를 붙여넣을까요?"),
                w!("본문 PNG 붙여넣기"), MB_YESNO | MB_DEFBUTTON2)
        } == IDYES;
        if !accepted { return; }
        if self.active_document_tab() != source.tab || self.inline_png.get() != Some(source) {
            return self.set_notice(hwnd, "확인한 PNG 또는 문서 탭이 바뀌었습니다.");
        }
        let result = self.preview.borrow_mut().apply_inline_png_copy(source.version, source.page, source.owner, at);
        if result.is_err() {
            return self.set_notice(hwnd, "위치가 바뀌었거나 원본과 대상 쪽을 보존할 수 없어 붙여넣지 않았습니다.");
        }
        self.inline_png.set(None);
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }
}
