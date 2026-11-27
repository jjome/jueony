# NR-16 R12 첫 저장 대상 검증

기준 `0c6abc31a1a86e51064034c1185660ff655db10f`. 첫 저장 선택기가 경로를 반환할 때 창이 직접 Preview의 문서 개정과 파일 결속을 확인하던 경로를 좁혔다. 기존 `DocumentFileSession`이 저장 형식과 개정을 함께 읽고, 이미 들고 있던 탭과 현재 탭·개정·미결속 여부를 대조한 후 기존 저장 포트를 호출한다.

창은 이전과 같이 현재 HWND의 활성 탭을 넘겨 주며 파일 선택기, 사용자 오류 안내, 결과 포커스와 최근 문서를 처리한다. 활성 업무와 루트의 파일 선택 가드, 바인딩 재설정과 보기 저장, 다른 이름으로 저장 및 닫기 확인 순서는 기존과 같다.

통합 검수 표적은 다음과 같다.

- `window::window_tabs_test::native_first_general_save_uses_active_workspace_root_and_cancel_preserves_tab` 및 `file_dialog::workspace_save::tests::first_workspace_save_rejects_changed_work_and_moved_root_before_write`. 취소 시 파일·탭을 보존하고, HWP/HWPX 정상 첫 저장을 재열며, 업무/루트 변경 뒤 쓰기를 막는다. [기존 Windows 실행 결과](nr-16-7ef12e8a-first-save-picker-boundary.md)
- `window::window_tabs_test::native_current_file_session_preserves_failed_saves_and_rebinds_both_formats`. 저장 실패 후 기존 탭·개정·바인딩 보존 대조.
- `window::window_tabs_test::r12_cancel_window_close_restores_chat_focus_with_parked_dirty_tab`, `window::window_tabs_test::r12_failed_save_on_window_close_restores_chat_focus_with_parked_dirty_tab`. 닫기 취소·저장 실패 후 원래 탭과 채팅 포커스 대조. [33차 Windows 결과](nr-26-batch33-windows-verification.md)

새 후보는 정적 호출 대조와 `git diff --cached --check`만 실행했다. Windows 재실행 결과는 통합 검수에 남아 있다.
