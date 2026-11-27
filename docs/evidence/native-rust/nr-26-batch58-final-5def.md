# 58차 최종 정적 통합

기준 5defcf28c. 6cf9c673b..0b02cbba의 14건 → 5defcf28c..1f62dc72의 N020 4건 → N015 6290d295 순서로 적용했다. 19쌍 stable patch ID가 일치했고 수동 충돌은 없었다. N020은 74c35b961 → 5b8c3a877 → fa78c5687 → c8c446e97, N015는 c0981f631이다. 기준에 이미 반영된 N044 조건부 폐기 d9041b8e/e80ef32c1, N019 미주 import, G113 선행 동등 변경은 재적용하지 않았다.

공유 window.rs·preview.rs·window_document_view.rs에서 N016 typed 읽기/범위 검증을 보존했다. N015의 저장·복원은 그려진 단일 직속 수식 선택이 대상이며 그림 쌍·사각형의 기존 소유 검증과 별도다. N020은 기존 읽기 메뉴에서 실제 HWP를 초기 탭, HWPX를 별도 탭에 바인딩한다. N044의 표시 행 및 저장소 재검사 guard는 N015·N020과 별도 모듈에 유지된다. 6cf9 휴대용 빌드에는 손대지 않았다.

## 추가 정확 표적

각각 --exact --test-threads=1 --nocapture. 아래 HWND 표적은 앱 bin jueony-editor-native의 native-isolated-desktop-tests에서 실행한다.

- window::window_tabs_test::window_table_caption_test::n015_direct_equation_view_reopens_exact_painted_owner_in_both_formats. 내장 tests/fixtures/equation-inspector.hwpx에서 양형식 합성본을 만들며 별도 ENV가 필요 없다.
- 기존 대조 window::window_tabs_test::window_table_caption_test::native_equation_inspector_picks_visible_body_bounds_and_preserves_both_formats, window::window_tabs_test::n015_inline_picture_pair_restarts_exact_click_order_in_both_formats, window::window_tabs_test::window_table_caption_test::g091_rectangle_canvas_selection_returns_after_forced_restart.
- 래퍼 --lib의 rhwp::objects::tests::textbox_and_equation_are_reported_after_same_format_reopen.
- N020 --ignored window::window_tabs_test::window_read_focus_test::n020_selection_read_modal_keeps_keyboard_and_tab_ownership. 별도 폐기 프로세스에서 승인·결과 모달과 두 파일 바인딩을 함께 대조한다.
- N016·N044 및 기존 58차의 app/fixture/wrapper 정확 목록은 nr-26-batch58-approved-6cf9.md와 단계별 문서를 따른다.

git diff --check, 적용 지문과 공유 소스를 정적으로 확인했다. Cargo·링크·실행은 검수 대기다.
