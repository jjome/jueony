# NR-16 셸 구현 노트 · N020, N023, R12

2026-12-01. 브랜치 `claude/nr16-shell-2224b3`, 기준 `e9481b385`. 구현만 했고 Cargo 빌드·시험·Windows 실행은 하지 않았다. 아래 시험은 합본 빌드에서 처음 실행된다.

## N020 한글 대화상자 활성화 오류 재현·해결

**사용자 동작.** 모달 대화상자가 열린 동안 작업 표시줄, 자동화 도구, 다른 프로그램의 전경 요청이 비활성 상태인 문서 창을 활성화하면 키 입력이 어느 창에도 가지 않았다. 이제 문서 창이 활성화를 실제 입력을 받는 대화상자로 한 번 넘긴다. 파일 선택창과 메시지 상자처럼 문서 창이 소유한 모든 모달에 같게 적용된다.

**구현.**

- [modal_activation.rs](../../../apps/editor-native/src/modal_activation.rs)에 활성화 순서를 한 곳에 두었다. 소유 창·모달·전경·활성·포커스·세션·무결성 수준을 관찰하고, 판정한 뒤, 필요하면 한 번 새로 관찰하고 한 번 활성화한다. 활성화 뒤 다시 관찰한 증거가 같은 모달을 가리킬 때만 입력을 허용한다. 입력마다 증거를 다시 읽으며 소유 창·모달·활성 상태·포커스가 달라지면 입력 전에 거절한다. 재시도 반복과 키 주입 대체 경로는 없다.
- 입력은 대화상자에 직접 보내는 문자(`WM_CHAR`)와 기본·취소 명령(`WM_COMMAND`)뿐이다.
- [window.rs](../../../apps/editor-native/src/window.rs)의 `window_proc`에 한 줄을 추가해 `route_owner_message`를 호출한다. [main.rs](../../../apps/editor-native/src/main.rs)에 모듈 선언 한 줄을 추가했다.
- 비교용 [Observe-ModalActivation.ps1](../../../scripts/Observe-ModalActivation.ps1)은 한 프로세스의 소유 창·모달·마지막 활성 팝업·세션·무결성 수준을 JSON으로 기록한다. 읽기 전용이며 입력을 보내지 않고 창 제목을 읽지 않는다. 이 스크립트는 로컬에서 탐색기 프로세스를 대상으로 한 번 실행해 동작을 확인했다.

**합본 빌드에서 실행할 시험.**

| 시험 | 종류 |
| --- | --- |
| `modal_activation::tests::n020_active_modal_binds_without_refresh_or_activation` | 단위 |
| `modal_activation::tests::n020_inactive_modal_refreshes_once_and_activates_once` | 단위 |
| `modal_activation::tests::n020_failed_or_ineffective_activation_is_not_repeated` | 단위 |
| `modal_activation::tests::n020_policy_refuses_unsafe_targets_before_activation` | 단위 |
| `modal_activation::tests::n020_post_activation_drift_fails_closed` | 단위 |
| `modal_activation::tests::n020_every_input_rechecks_evidence_and_rejects_drift` | 단위 |
| `modal_activation::desktop_tests::n020_disabled_owner_activation_returns_to_the_owned_modal` | 격리 데스크톱 (`native-isolated-desktop-tests`) |

격리 시험은 실제 편집기 창에서 표 만들기 대화상자를 열고, 다른 창을 활성화한 뒤 비활성 문서 창에 활성화 메시지를 보낸다. 대화상자가 다시 활성화되는지, 묶인 모달에 보낸 취소 명령으로 닫히는지, 문서 창이 활성 상태로 돌아오는지 확인한다.

**못 끝낸 것.**

- 격리 시험의 활성화는 합성 `WM_ACTIVATE` 메시지다. 다른 프로세스의 실제 `SetForegroundWindow`와 작업 표시줄 클릭은 시험하지 않았다.
- 외부 환경 필요: 한글 2024 설치본에서 같은 대화상자를 열고 `Observe-ModalActivation.ps1`의 두 JSON을 비교하는 작업. 절차는 Jueony와 한글에서 각각 스타일(F6) 대화상자를 연 상태로 스크립트를 실행하고 `verdict`의 네 값을 대조하는 것이다.
- 모달이 닫힌 뒤 이전 포커스를 되돌리는 동작은 기존 흐름별 구현을 그대로 두었다.

## N023 큰 DPI·배율·좁은 화면 전체 환경

**사용자 동작.**

- 편집기 첫 창은 96 DPI 기준 1050×820을 모니터 배율로 키운 크기로 열리고, 그 모니터의 작업 영역 밖으로 나가지 않는다. 지금까지는 배율과 관계없이 1050×820 물리 픽셀이어서 200%에서는 작게, 1366×768 화면에서는 아래가 잘려 열렸다.
- 창을 문서를 볼 수 없는 크기까지 줄일 수 없다. 최소 크기는 96 DPI 기준 200×160이며 배율에 따라 커지고 작업 영역보다 커지지 않는다.
- Jueony 자체 모달 대화상자가 작업 영역보다 크면 작업 영역 안으로 줄이고 스크롤 막대를 붙인다. 스크롤 막대, 마우스 휠로 이동하고, Tab으로 옮긴 포커스가 보이지 않는 컨트롤에 가면 그 컨트롤이 보이도록 따라간다. 작업 영역에 들어가는 대화상자는 위치만 영역 안으로 옮긴다.
- 대화상자가 연 하위 대화상자에도 같게 적용된다. 파일 선택창·메시지 상자처럼 Windows가 만든 창과, 스스로 스크롤하거나 크기를 조절하는 대화상자(매크로 목록, 업무 창)는 건드리지 않는다.

**구현.**

- [screen_fit.rs](../../../apps/editor-native/src/screen_fit.rs)에 배치 계산(`fit_frame`, `startup_frame`, `minimum_track`, `reveal_offset`)과 대화상자 뷰포트를 두었다. 문서 창이 모달 때문에 비활성화될 때(`WM_ENABLE`) 맞춤을 예약하고, 대화상자가 표시된 뒤 한 번 맞춘다. 대화상자 구분은 창 클래스와 대화상자 프로시저가 이 실행 파일 안에 있는지로 한다.
- [window.rs](../../../apps/editor-native/src/window.rs)에 두 줄을 추가했다. `window_proc`의 `route_owner_message` 호출과 `Window::start`의 `fit_startup_window` 호출이다. [main.rs](../../../apps/editor-native/src/main.rs)에 모듈 선언 한 줄을 추가했다.
- 기존 시험이 쓰는 `Window::create`의 창 크기는 바꾸지 않았다. 최소 크기 200×160은 기존 시험의 가장 좁은 창(430픽셀)이 200% 배율 장비에서도 그대로 통하도록 정한 값이다.

**합본 빌드에서 실행할 시험.**

| 시험 | 종류 |
| --- | --- |
| `screen_fit::tests::n023_startup_frame_scales_with_dpi_and_stays_in_the_work_area` | 단위 |
| `screen_fit::tests::n023_minimum_track_scales_and_never_exceeds_the_work_area` | 단위 |
| `screen_fit::tests::n023_dialog_frame_keeps_natural_size_or_scrolls_inside_the_work_area` | 단위 |
| `screen_fit::tests::n023_reveal_moves_only_as_far_as_the_control_needs` | 단위 |
| `screen_fit::desktop_tests::n023_oversized_owned_dialog_scrolls_inside_the_work_area` | 격리 데스크톱 (`native-isolated-desktop-tests`) |

격리 시험은 실제 편집기 창에서 표 만들기 대화상자를 두 번 연다. 실제 모니터에서는 대화상자가 그대로인지 확인하고, 240×150 작업 영역을 주입한 뒤에는 대화상자가 그 안에 들어오고 세로 스크롤 범위가 생기며 포커스를 준 취소 단추가 보이는 위치로 스크롤되는지 확인한다.

**못 끝낸 것.**

- 스크롤이 붙은 대화상자를 연 채 배율이 다른 모니터로 옮기면 위치만 다시 맞춘다. 새 배율에 맞춰 뷰포트를 다시 계산하지 않는다.
- 300% 배율 장비에서는 최소 폭이 625픽셀이 되어 430픽셀 창을 쓰는 기존 채팅 창 시험이 실패할 수 있다. 250% 이상 장비에서 합본 시험을 돌릴 때 확인이 필요하다.
- 창 위치·크기를 다음 실행에 복원하는 기능은 넣지 않았다(NR-18 상태 복원 범위).
- 외부 환경 필요: 실제 다중 모니터 사이 이동, 125%·150%·200% 실기기, 한글 2024와의 대화상자 배치 비교.

## R12 Session과 UI controller로 shell 해체

**이번 범위.** `window.rs`의 `impl WindowState`에서 책임 하나씩을 새 하위 모듈로 옮겼다. 사용자 동작은 바뀌지 않는다. `window.rs`는 기준 12,315줄(N020·N023의 3줄 추가 뒤 12,318줄)에서 9,769줄이 되었다. 메서드 사이 빈 줄을 포함해 2,609줄을 지우고 모듈 선언 60줄을 더했으며, 새 파일 20개는 모두 2,669줄이다.

**옮기는 방식.**

- 커밋마다 `apps/editor-native/src/<모듈>.rs`를 새로 만든다. 내용은 `use super::*;`와 `impl WindowState { … }`이고, 지정한 메서드를 원래 순서대로 글자 그대로 옮겼다. 떨어져 있던 메서드 사이에는 빈 줄 하나만 둔다. 메서드 위의 주석과 `#[cfg]` 속성도 함께 옮겼다.
- 바뀐 것은 메서드 선언의 `fn` → `pub(super) fn` 하나뿐이다. 하위 모듈에 둔 `pub(super)`가 보이는 범위는 `window` 모듈과 그 하위 전체로, `window.rs` 안의 비공개 메서드와 같다. 이름·포맷·순서는 바꾸지 않았다.
- `window.rs`에는 `#[path = "<모듈>.rs"] mod <모듈>;` 두 줄과 빈 줄 하나를 자유 함수 앞에 넣었다. 다른 세션이 모듈 선언을 주로 추가하는 파일 맨 앞·맨 뒤 구역을 피하려고 커밋마다 다른 자유 함수 앞에 흩어 두었다.
- 확인 1: 추출 스크립트가 옮긴 텍스트에서 `pub(super) `를 되돌린 결과가 지운 원문과 바이트 단위로 같은지 비교했다.
- 확인 2: 옮긴 본문에는 `super::`·`self::` 경로가 없다. 쓰는 매크로는 표준 매크로와 `use`로 가져온 `w!`뿐이고, `window.rs`에는 `macro_rules!`가 없다. 따라서 `use super::*`가 `window.rs`의 비공개 항목과 `use` 가져오기를 모두 그대로 보여 준다.
- 확인 3: `git merge-tree`로 각 커밋을 `f6ea90600`(N023 직후)에 단독으로 체리픽하는 경우를 메모리에서 재현했다. 전체를 차례로 쌓은 트리는 최종 커밋 트리와 같다.

**커밋별 이동.** 아래 표의 모든 커밋은 `window.rs`에서 같은 줄 수를 지우고 선언 3줄을 더했다.

| 커밋 | 새 파일 | `window.rs` 줄 수 | 옮긴 메서드 |
| --- | --- | --- | --- |
| `005129d4f` | `window_find.rs` | −260 | `route_find_shortcut`, `repeat_document_find`, `route_find_dialog`, `open_find_dialog`, `close_find_dialog`, `find_input_ready`, `find_notification`, `finish_find`, `reveal_search_match` |
| `557b311ae` | `window_tsf_binding.rs` | −174 | `owns_tsf_window`, `try_attach_tsf`, `detach_tsf`, `route_tsf_key`, `sync_tsf`, `sync_active_tsf`, `tsf_update`, `drain_tsf` |
| `9970e08bf` | `window_recovery_session.rs` | −130 | `restore_on_startup`, `restore_on_startup_with`, `start_recovery_timer`, `poll_auto_recovery`, `poll_auto_recovery_at`, `manage_recovery` |
| `4c9646401` | `window_print_output.rs` | −181 | `pdf_output_scope`, `export_pdf`, `print_document`, `queue_print`, `preview_print`, `finish_print_if_ready` |
| `bfa38de70` | `window_group_highlight.rs` | −116 | `group_highlight_blocks_input`, `route_group_highlight_input`, `clear_group_text_highlight`, `current_group_frame`, `group_hit_in_painted_frame`, `current_group_text_box_highlight`, `selected_nested_group_text_box_view`, `selected_group_text_box_view` |
| `8553e247d` | `window_pointer_drag.rs` | −213 | `begin_text_drag`, `extend_text_drag`, `update_pointer`, `with_pointer`, `body_drag_edge_target`, `body_drag_edge_input_ready`, `update_body_drag_edge`, `scroll_body_drag_edge`, `stop_body_drag_edge`, `cancel_text_drag` |
| `c2a91e06c` | `window_rectangle_caret.rs` | −166 | `rectangle_caret_target`, `rectangle_caret_key`, `clear_rectangle_caret`, `undo_rectangle_caret_edit`, `rectangle_caret_character`, `apply_rectangle_caret_edit` |
| `1c379098a` | `window_text_import.rs` | −126 | `import_docx_copy`, `import_pdf_copy`, `import_pdf_ocr_copy`, `finish_text_import` |
| `d6dd2bcf2` | `window_object_commands.rs` | −285 | `inspect_selected_equation`, `visible_selected_rectangle`, `inspect_selected_rectangle`, `edit_selected_picture_size`, `run_picture_placement_dialog`, `run_picture_resize_dialog`, `edit_selected_group_text_line`, `edit_selected_text_box` |
| `b9c1ac844` | `window_body_notes.rs` | −107 | `add_note`, `move_body_note`, `view_body_endnote`, `edit_body_note` |
| `d8653417e` | `window_body_bookmarks.rs` | −113 | `navigate_bookmark`, `add_body_bookmark`, `delete_body_bookmark`, `rename_body_bookmark` |
| `c613993b7` | `window_header_footer.rs` | −142 | `edit_header_footer`, `create_header_footer`, `format_header_footer`, `delete_header_footer` |
| `a7b9cb926` | `window_recent_documents.rs` | −41 | `prepare_recent_menu`, `open_recent_document`, `record_recent_document` |
| `081b379a4` | `window_section_design.rs` | −104 | `change_page_setup`, `change_section_columns`, `change_section_solid_background`, `change_section_master_line` |
| `5db57aded` | `window_body_memos.rs` | −86 | `find_body_memo`, `navigate_body_memo`, `delete_body_memo`, `edit_body_memo` |
| `1447f926f` | `window_new_document_defaults.rs` | −120 | `new_document_defaults`, `new_document_defaults_setting`, `change_new_document_paper_defaults`, `change_new_document_font_defaults`, `transfer_new_document_defaults` |
| `e73eb5210` | `window_read_only_section.rs` | −55 | `release_read_only_section_selection`, `independent_read_only_shortcut`, `read_only_section_key` |
| `ffa23e843` | `window_section_structure.rs` | −36 | `insert_section_break`, `merge_body_section`, `apply_section_columns` |
| `681dc0e9c` | `window_view_zoom.rs` | −44 | `prompt_zoom_percent`, `change_view` |
| `3b5637213` | `window_document_open.rs` | −110 | `open_file`, `open_file_with_picker`, `show_protected_file_metadata`, `open_document_path`, `finish_open_document` |

**건너뛸 때 함께 다룰 커밋.** 17개 커밋은 `f6ea90600`에 단독으로 깨끗하게 적용된다. 아래 3개는 기준에서 바로 옆에 있던 메서드를 먼저 옮긴 커밋이 있어야 깨끗하게 적용된다. 의미상 의존은 없고 merge 문맥만 맞닿는다. 뒤 커밋만 빼는 것은 항상 안전하다. 앞 커밋을 빼면 뒤 커밋도 빼거나 문맥 충돌을 직접 풀어야 한다.

| 커밋 | 먼저 있어야 하는 커밋 |
| --- | --- |
| `5db57aded` 메모 | `b9c1ac844` 각주·미주, `d8653417e` 책갈피, `c613993b7` 머리말·꼬리말 (셋 모두) |
| `e73eb5210` 읽기 전용 구역 키 | `c2a91e06c` 사각형 캐럿 |
| `3b5637213` 문서 열기 | `a7b9cb926` 최근 문서 |

이 셋은 커밋한 뒤 독립 검사에서 드러났다. 로컬 이력을 되감아 다시 만드는 `git reset --hard`가 자동 모드에서 거부되어 이력은 그대로 두었다. 빈 줄을 반대쪽에서 지워도 결과 트리가 같으므로, 독립으로 만들려면 해당 묶음을 빼야 한다.

**충돌 처리.** 다른 세션이 이번에 옮긴 메서드의 본문을 `window.rs`에서 고쳤다면 그 R12 커밋은 수정과 삭제가 부딪친다. 그 커밋을 건너뛰거나, 상대 변경을 새 파일의 같은 메서드에 옮겨 적으면 된다. 새 파일은 다른 세션이 만들 이름과 겹치지 않도록 모두 `window_` 접두어와 새 이름을 썼다.

**합본 빌드에서 확인할 것.** 새 시험은 없다. 먼저 `--bin jueony-editor-native` 컴파일이 통과해야 한다. 그다음 옮긴 영역을 지나는 기존 시험으로 회귀를 확인한다. 예를 들어 `window.rs`의 `tests` 모듈, 찾기·바꾸기(`window_cell_find_test`), 문서 탭(`window_tabs_test`), 각주(`window_footnote_test`), 책갈피(`window_bookmark_test`), 문단 스타일 모달(`window_body_style`)과 복구(`recovery_process_test`)의 격리 데스크톱 시험이다.

### 2회차: 통합 브랜치를 먼저 합친 뒤 옮김

통합 담당의 요청에 따라 추출마다 `git merge --no-edit claude/native-integration-20261201`을 먼저 실행했다. 첫 merge는 `449666f82`로 fast-forward였다. 그 뒤 일곱 번의 merge는 모두 “Already up to date”였다. 따라서 다른 세션이 이 구역에 넣은 변경은 모두 함께 옮겨졌다. 합친 시점에 `window.rs`는 9,820줄이었고 이번 회차 뒤 9,051줄이다. 옮기는 방식과 확인 방법은 1회차와 같다.

`02cec60cb` 이후 다른 세션이 바꾼 메서드는 `menu_command`, `dispatch_message`, `prepare_edit_menu`, `run_file_command`, `paint`, `create_with_menu`, `capture_replace_primary_request`, `start_model_request`, `finish_model_if_ready`, `open_macro_library_in`이다. 이 메서드들은 이번에도 옮기지 않았다.

| 커밋 | 새 파일 | `window.rs` 줄 수 | 옮긴 메서드 |
| --- | --- | --- | --- |
| `9d66f588d` | `window_view_profile.rs` | −88 | `load_view_profile`, `save_startup_view`, `transfer_startup_view`, `publish_settings_backup` |
| `edfdcaf01` | `window_header_footer_agent.rs` | −68 | `capture_header_footer_alignment_request`, `capture_header_footer_bold_request`, `capture_header_footer_text_request`, `select_header_footer_review` |
| `3e5b0c9ec` | `window_insert_commands.rs` | −74 | `insert_png`, `insert_table`, `insert_symbol`, `apply_png_path` |
| `026e2531a` | `window_document_audit.rs` | −136 | `show_cell_audit`, `compare_document`, `show_open_document_comparison` |
| `da9e70fff` | `window_document_save.rs` | −123 | `new_document`, `new_document_after_confirmation`, `save_file`, `confirm_document_change`, `ask_document_change`, `refresh_file_view` |
| `7f7facc50` | `window_key_routes.rs` | −129 | `route_text_box_enter`, `route_object_properties_key`, `route_cell_block_edit_key`, `route_table_equal_size_shortcut`, `route_clipboard_alias_shortcut` |
| `d0c9ff943` | `window_body_navigation_keys.rs` | −123 | `plain_body_line_key`, `route_canvas_page_shortcut`, `route_body_viewport_shortcut`, `route_body_navigation_shortcut` |
| `e435ac541` | `window_edit_clipboard.rs` | −52 | `run_edit_key`, `run_clipboard`, `select_all_body` |

`449666f82` 위에서 각 커밋을 단독으로 적용해 보면 6건은 깨끗하다. 나머지 2건은 같은 회차의 앞 추출과 문맥이 맞닿는다.

| 커밋 | 먼저 있어야 하는 커밋 |
| --- | --- |
| `edfdcaf01` 머리말·꼬리말 Agent 캡처 | `9d66f588d` 보기 설정 |
| `da9e70fff` 새 문서·저장·변경 확인 | `9d66f588d`, `edfdcaf01`, `3e5b0c9ec` (셋 모두) |

이번 회차의 마지막 세 건은 고르기 전에, 기준에서 앞뒤에 있는 메서드가 다른 추출 대상이 아닌지 확인했다.

**남은 것.** 완료 기준인 “shell은 조립·화면 연결만 소유, UI의 DB·LLM·WASM 직접 호출 없음”에는 아직 이르지 못했다. 다음 부분은 다른 세션이 같은 시간에 고치고 있을 가능성이 커서 옮기지 않았다.

- 메뉴 명령 분배 `menu_command`, 키 분배 `key`, `dispatch_message`, 편집 메뉴 준비 `prepare_edit_menu`, 파일 명령 분배 `run_file_command`
- 모델·Agent 요청과 완료(`start_model_request`, `finish_model_if_ready` 등 약 2,000줄): NR-21
- 매크로 목록(`open_macro_library_in` 약 1,700줄): NR-23
- 표 명령(`run_table_fill` 등): NR-12
- 그리기 `paint`

또한 `.dosa/window.md`가 `window.rs` 함수로 소개하는 `route_find_dialog`, `find_notification`, `reveal_search_match`, `begin_text_drag`, `extend_text_drag`, `cancel_text_drag`, `drain_tsf`는 이제 위 하위 모듈에 있다. 다른 세션과의 충돌을 줄이려고 계약 문서는 고치지 않았다.
