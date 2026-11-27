# 55차 3단계 N016 읽기 UI 준비

기존 `4d2d145e55937dbb8b92b80a4ac1129aeb6e63ed`를 보존하고 `bbc16b27`만 `36c1bc3b0`으로 추가했다. 선행 래퍼 `9f70c5a3`의 동등 패치가 2단계에 이미 있다. 공유 `window.rs`, `preview.rs`, `document_menu.rs`는 충돌 없이 자동 병합됐고 stable patch ID가 원본과 같다. B079 메뉴 1861과 N016 메뉴 1862는 각각 등록돼 있다.

N016은 읽기 요청을 다음 클릭에서 소비하고, 탭·문서 개정·쪽·업무 개정·파일 지문을 재확인한다. 첫 클릭의 셀 소유자가 둘째 클릭과 맞아야 읽기 전용 팝업을 표시한다. G091이 포함된 승인 main에 올릴 때 `begin_text_drag`의 읽기 요청 소비, Rectangle 활성 모드의 종료, 일반 클릭 경로가 모두 유지되는지 다시 대조한다. B079 첫 캡션 메뉴와 N016 메뉴의 등록 및 호출도 다시 확인한다. N018·N032·N011은 54차 결과 대기다.

1. 새 빈 폴더를 `JUEONY_N016_CELL_ENDNOTE_FIXTURES`로 지정한다. 래퍼 `--test cell_endnote_owner -- --exact n016_page_items_bind_rendered_endnote_only_to_its_exact_cell --test-threads=1 --nocapture`가 HWP/HWPX의 한 셀·두 셀 시료와 소유자 좌표 JSON을 생성한다.
2. 같은 환경에서 격리 앱 `native-isolated-desktop-tests`의 `--exact window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources --ignored --test-threads=1 --nocapture`를 실행한다. 양형식 정상 읽기, 이웃 셀·오래된 업무/탭/원본 거절, 읽기 전용 모달과 원본 바이트를 대조한다.
3. B079 대조 `window::window_tabs_test::window_table_caption_test::b079_first_table_caption_menu_appends_one_verified_digit` 및 `window::window_tabs_test::window_table_caption_test::b079_first_table_caption_menu_edits_only_the_first_paragraph`도 유지한다.

`git diff --check`, 패치 지문 및 소스 등록만 확인했다. Cargo, 링크 및 실행은 하지 않았다.
