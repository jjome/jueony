# 57차 stage2 정적 준비

52cfc9b00005d08f6aca6fb4f6c1701e9b285b35를 보존했다. N020 f32e7ad6 → 3ab924718, N019 10a6d54a → a56b0c374 순으로 적용했다. 충돌 없이 적용됐고 stable patch ID는 각각 8e34eebf7f5400c8d6bf93816dacb815ed98f1dc 및 0e6f39a4fd94caaa8cb5ae7806960726f88039c8로 원본과 일치한다.

## 격리 Windows 앱 정확 표적

native-isolated-desktop-tests를 켠 앱 시험에서 각 필터에 --exact --test-threads=1 --nocapture를 사용한다.

- window::window_tabs_test::window_read_focus_test::n020_selection_read_modal_keeps_keyboard_and_tab_ownership · --ignored 필수. 양형식 합성 선택 읽기에서 소유 HWND, Escape·Enter·Tab, 모달 중 새 탭 차단 및 초점·선택·문서 보존을 확인한다. 물리 키보드와 스크린리더는 별도다.
- window::window_footnote_test::n019_endnote_edit_menu_follows_visible_owner_tab_and_protection 및 window::window_footnote_test::native_body_endnote_modal_restores_owner_and_caret_in_both_formats · 두 시험 모두 ignore 속성이 없다. 보이는 본문 미주 소유자, 다른 탭, 보호 상태, 직접 메뉴 명령과 기존 승인·취소를 대조한다.
- window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources · 기존 격리 대조. 56차 채택 시 동일 바이트 교체를 포함한다. 기존 양형식 시료 조건을 유지한다.

N020은 시험 등록만 추가한다. N016 ViewDirectCellEndnote는 기존 읽기 요청을 만들고 다음 클릭을 읽기 포트로 넘긴다. N019 EditEndnote는 본문 미주의 편집 가능한 소유자와 보호 상태를 대조하고 모달 뒤 탭·보호를 재확인한다. 두 명령의 분기와 N016 읽기 상태는 그대로다.

## 56차 승인 후 재대조

N043과 N020은 window_tabs_test.rs의 보호 파일·읽기 초점 모듈 등록을 공유한다. N043의 변경은 별도 모듈과 저장 포트이며 stage2에서 해당 시험 본문을 수정하지 않았다. 56차 G091과 N019가 공유하는 window.rs의 Rectangle WM_CHAR 경로는 편집 메뉴와 별도 구간이다. window_tabs_test.rs의 캡션 모듈을 유지해 56차 한글·ASCII HWND 등록과 57차 N020·N043 등록을 함께 확인한다. N010의 window.rs 인접 변경도 보존한다. N016 동일 바이트 교체 대조와 N019 승인·보호가 각각 등록되고 읽기 진입에 편집 가능 조건이 전용되지 않는지 승인 기준에서 다시 검사한다. N043 및 G091 정확 필터는 선행 57차 및 56차 stage3 문서를 따른다.

Git diff --check, patch ID 및 시험 등록을 정적으로 확인했다. Cargo·링크·Win32 실행은 검수 대기다.
