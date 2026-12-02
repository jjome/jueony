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

- [screen_fit.rs](../../../apps/editor-native/src/screen_fit.rs)에 배치 계산(`fit_frame`, `startup_frame`, `minimum_track`, `reveal_offset`)과 대화상자 뷰포트를 두었다. 모달 대화상자의 루프가 처음 한가해질 때 소유 창에 보내는 `WM_ENTERIDLE`(대화상자를 보여 준 직후)에서 그 대화상자를 한 번 맞춘다. 처음 구현은 `WM_ENABLE`에서 맞춤을 예약했다. 그러나 그 시점에는 대화상자가 아직 숨어 있어 `GW_ENABLEDPOPUP`이 찾지 못했다. 18차 합본의 `n023_oversized_owned_dialog_scrolls_inside_the_work_area`가 이를 잡아 고쳤다. 대화상자 구분은 창 클래스와 대화상자 프로시저가 이 실행 파일 안에 있는지로 한다.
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

### 2차: 남은 추출 전체

통합 담당이 정한 순서대로 진행했다: 그리기 → 메시지·키 분배 → 메뉴·파일 명령 분배 → 표 명령 → 매크로 목록 → 모델·Agent. 추출마다 바로 앞에서 `claude/native-integration-20261201`을 합쳤다. 첫 merge는 `0a98896ef`로 fast-forward였고, 이후 추출 직전 merge는 모두 “Already up to date”였다. 옮긴 직후 바로 커밋했다. 예를 들어 `dispatch_message`의 첫 줄인 다른 세션의 `route_hangul_shortcut` 호출도 그대로 함께 옮겨졌다.

`window.rs`는 `0a98896ef`의 9,055줄에서 2,585줄이 되었다. 남은 것은 창 등록·생성(`run`, `Window::start`, `create`, `create_with_menu`, `draw_initial_frame`), `window_proc`, `Drop for Window`, `WindowState` 필드와 조립, 공통 도우미(`attach_tsf`, `set_notice`, `tsf_is_composing`, `cell_has_focus`, `cell_view_active`, `end_document_read_modal`, `document_read_input_ready`)와 자유 함수, 기존 `tests` 모듈이다.

추출 스크립트에 두 가지를 더했다. 하나는 `impl Window` 블록에서도 옮기는 기능이다. 다른 하나는 메서드를 모두 옮겨 비게 된 `impl` 블록을 빈 줄 하나와 함께 지우는 기능이다. `dispatch_message`만 있던 `impl Window` 블록이 이에 해당한다. 그 밖의 방식과 바이트 비교 확인은 1회차와 같다. 새 파일 20개 모두 `super::`·`self::` 경로가 없고, 표준 매크로와 `w!`만 쓰며, 비공개로 남은 메서드가 없다. 1,700줄이 넘는 `open_macro_library_in`과 1,280줄인 `start_model_request`는 메서드 안에 네 칸 들여쓰기 줄이 없어서 끝 판정이 정확함을 따로 확인했다.

| 커밋 | 새 파일 | `window.rs` 줄 수 | 옮긴 메서드 |
| --- | --- | --- | --- |
| `6f5372661` | `window_paint.rs` | −251 | `publish_tsf_viewport`, `paint`, `publish_accessible_page`, `clear_tsf_viewport` |
| `f3119401b` | `window_message_dispatch.rs` | −61 | `Window::dispatch_message` |
| `76f0dff67` | `window_key_input.rs` | −271 | `wheel`, `character`, `key` |
| `cbe349b9e` | `window_menu_dispatch.rs` | −539 | `route_canvas_file_shortcut`, `menu_command`, `prepare_edit_menu` |
| `914cc0595` | `window_file_commands.rs` | −146 | `run_file_command`, `begin_file_prompt`, `end_file_prompt` |
| `c87f98162` | `window_table_commands.rs` | −165 | `run_table_fill`, `run_table_fill_with_interval`, `run_table_span_command`, `edit_table_row`, `edit_table_column` |
| `37216025f` | `window_body_commands.rs` | −63 | `insert_page_break`, `run_character_format`, `align_body_paragraph`, `navigate_document_page` |
| `8cee57a58` | `window_macro_library.rs` | −1,774 | `run_body_macro`, `apply_reviewed_macro`, `open_macro_library`, `open_macro_library_in` |
| `0b7088548` | `window_workspaces.rs` | −43 | `open_workspaces` |
| `5a9b5a191` | `window_model_keys.rs` | −49 | `confirm_saved_key_deletion` |
| `55ee01176` | `window_read_requests.rs` | −423 | `start_read_seed_request`, `start_seed_paragraph_request`, `read_paragraph_scope_is_current`, `review_read_paragraph_selection`, `keep_current_read_proof`, `start_read_paragraph_edit`, `verified_read_range_text`, `undo_verified_read_range_edit`, `show_verified_read_range_result` |
| `8d35e4342` | `window_reference_requests.rs` | −334 | `reference_tab_is_owned`, `discard_stale_reference_registration`, `resume_reference_search`, `select_active_tab_reference`, `with_dirty_reference_pair`, `verify_open_pair_disk`, `verify_open_reference_set`, `approve_reference_request` |
| `97d853aa8` | `window_local_model.rs` | −133 | `local_connection_scope`, `start_local_connection_check`, `start_local_model_request` |
| `0fe54063b` | `window_model_requests.rs` | −1,401 | `run_model_command`, `capture_replace_primary_request`, `start_model_request`, `body_candidate_target_is_current`, `read_suggestion_is_current`, `model_workspace_environment` |
| `a079d83e0` | `window_local_audit.rs` | −260 | `model_layout_audit_environment`, `model_layout_audit_is_current`, `review_layout_body_prompt`, `start_local_layout_audit`, `local_selection_summary_is_current`, `start_local_selection_summary`, `review_local_selection_summary`, `reopen_approved_local_summary`, `review_model_layout_audit` |
| `2c3df7bc8` | `window_model_completion.rs` | −430 | `check_candidate_dispatch_target`, `finish_model_if_ready`, `present_model_response` |
| `a1b0b5be0` | `window_section_agent.rs` | −78 | `capture_agent_master_line_request`, `capture_agent_solid_background_request`, `change_section_tabs` |
| `b33f335b3` | `window_object_caption.rs` | −40 | `edit_selected_object_caption` |
| `f7fe1afae` | `window_body_input_field.rs` | −56 | `edit_body_input_field` |
| `94a0f33e0` | `window_chat_history.rs` | −13 | `open_chat_history` |

마지막 네 건은 통합 담당 목록에 없었다. 셸에 기능 명령이 남지 않도록 같은 방식으로 옮겼다.

**가져갈 때.** 남은 코드가 한 구역에 이어져 있어 이번 커밋들은 대부분 앞 커밋과 문맥이 이어진다. `0a98896ef` 위에서 앞에서부터 순서대로 쌓으면 어느 지점에서 멈춰도 깨끗하고, 끝까지 쌓은 트리는 최종 트리와 같다. 하나만 빼도 나머지가 깨끗한 커밋은 `f3119401b`(메시지 분배), `2c3df7bc8`(모델 완료), `94a0f33e0`(채팅 기록) 셋이다. 다른 커밋을 빼면 다음 커밋에서 문맥 충돌이 난다. 통합 담당은 `f0e437b74`에서 이미 `94a0f33e0`까지 합쳤다. 그 뒤의 merge(`a9004a7bb`까지)는 `window.rs`와 이번 새 파일을 바꾸지 않았다.

**계약 문서.** `adc56b4fc`에서 [`.dosa/window.md`](../../../apps/editor-native/.dosa/window.md)에 “코드 위치” 절을 더했다. 셸과 나눈 모듈 48개를 책임별 표로 정리하고, 로컬 IPR 표의 구현 열은 실제 파일 링크로 바꾸었다. N020 `modal_activation`과 N023 `screen_fit`의 소유 창 처리도 IPR 행으로 추가했다. 링크 51개는 모두 실제 파일을 가리킨다.

**남은 것.**

- 셸 파일은 조립·화면 연결만 갖게 되었다. 하지만 완료 기준의 “UI의 DB·LLM·WASM 직접 호출 없음”은 코드를 옮기는 것만으로는 바뀌지 않는다. `window*.rs`에서 시험 파일만 빼고 파일 안의 시험 모듈은 포함해 세면, `WorkspaceStore::open` 63곳(18개 파일), `ViewPreferencesStore::open` 34곳, `ModelJob::` 18곳, `MacroStore::` 9곳에서 여전히 직접 호출한다. 이 호출들을 기존 `WorkspaceSession`·`ModelSession`·문서 세션 뒤로 옮기는 일이 R12의 다음 단계다. 각 영역 세션(NR-18, NR-21, NR-23)과 동시에 바꾸면 충돌이 크다.
- 업무 전환·닫기·복구·포커스 흐름 유지는 합본 빌드에서 기존 시험으로 확인해야 한다. 이번에는 컴파일도 하지 않았다.

위 2차 남은 것의 숫자는 3차에서 다시 셌다. 그때 쓴 줄 단위 검색은 파일 안 시험 모듈과 제품 코드를 가르지 못했다. 3차 절의 숫자가 제품 코드 기준이다.

### 3차: 창 모듈의 저장소·모델 직접 호출을 세션 경계 뒤로

통합 담당의 요청에 따라, 창 모듈이 저장소를 직접 열거나 AI 공급자 어댑터를 직접 만드는 곳을 세션 뒤로 옮겼다. 커밋은 호출 지점 하나 또는 모듈 하나씩 나누었다. 커밋마다 바로 앞에서 `claude/native-integration-20261201`을 합쳤다. 빌드·시험은 하지 않았다.

**셈 방법.** 줄 단위 검색은 파일 안 시험 모듈의 호출까지 세었다. 그래서 `#[cfg(...test...)]` 바로 다음 항목(`mod`·`fn` 등)을 중괄호 깊이로 따라가 시험 구간에서 빼는 검사로 바꾸었다. 문장에 붙은 `#[cfg(test)]`와 `not(...)`은 시험 구간으로 보지 않는다. 이 방법으로 3차 시작 커밋 `dc9108805`의 창 모듈(시험 파일 제외) 250개를 세었다. 제품 코드에는 저장소 직접 호출(`*Store::open`·`open_document`·`with_protected_original_policy`·`preview_*`) 63곳, `ModelJob::spawn_*` 19곳, 공급자 어댑터 생성 4곳이 있었다. 어댑터 4곳 중 1곳은 문장에 붙은 시험 설정 안의 시험용 전송이다. 2차에서 적은 숫자는 시험 코드가 섞인 값이다. 3차를 마친 뒤 같은 방법으로 세면 저장소 직접 호출은 5곳이다.

**경계.**

- [preference_session.rs](../../../apps/editor-native/src/preference_session.rs)(새 파일)이 보기 설정 저장소를 여는 유일한 곳이다. 저장소에는 보기 설정, 문서별 보기 상태, 창 위치가 있다. 한 번에 끝나는 읽기·저장은 값을 돌려준다(시작 보기, 새 문서 기본값, 자동 복구 일정, 채팅 영역 너비·표시, 최근·대표 글꼴, 날짜·시간 형식). 예상 개정을 읽고 대화상자를 거쳐 저장하는 흐름은 세션이 연 저장소를 받는다(`at`, `ensure`, `document`, `new_document_defaults_setting`, `common_snippets`, `screen_state_at`).
- [workspace_session.rs](../../../apps/editor-native/src/workspace_session.rs)의 두 번째 `impl WorkspaceSession`이 업무 저장소와 업무에 딸린 저장소를 연다. 업무에 딸린 저장소는 매크로, 업무 양식, 다시 열 탭이다. 함수는 `store_at`, `existing_store`, `existing_active_workspace`, `ensured_active_workspace`, `guard_activation_snapshot`, `with_protected_original_policy`, `macro_store`, `macro_store_at`, `preview_manual_macro_import`, `preview_final_two_line_import`, `preview_macro_definition_export`, `business_template_store_at`, `open_tab_store_at`이다. 오류 타입은 원래 저장소 함수와 같아서 호출부의 `?`·`map_err`·`ok()`는 그대로다.
- [model_port_router.rs](../../../apps/editor-native/src/model_port_router.rs)에 `hosted_text`를 더했다. Agent 루프가 창 코드에서 Anthropic·Gemini·HyperCLOVA X 어댑터를 만들던 것을 라우터에서 받게 했다.
- 한 번에 끝나는 읽기·저장 함수는 원래 메서드 본문의 줄을 그대로 옮겼다. 바뀐 것은 `self.view_profile` 빌림 대신 프로필 인자를 받는 첫 줄뿐이다. 자유 함수 `window_recovery_preferences::load`는 본문을 그대로 두고 세션에서 `auto_recovery_schedule`로 이름을 붙였다.

**옮긴 지점(61곳: 저장소 58곳, 공급자 어댑터 3곳, 커밋 27개).**

| 커밋 | 모듈 | 옮긴 지점 |
| --- | --- | --- |
| `2893da2d8` | `window_view_profile` | 시작 보기 읽기·저장, 백업 내보내기·가져오기의 저장소 열기 2 (4곳) |
| `fc8cb5885` | `window_new_document_defaults` | 기본값 읽기, 대화상자용 개정·저장소, 백업 저장소 열기 (3곳) |
| `784e03b6a` | `window_recovery_preferences` | 일정 읽기(`load`), 설정 대화상자 저장소 열기 (2곳) |
| `5b5945f8e` | `window_chat_pane` | 너비 개정 읽기·저장, 표시 상태 읽기·저장 (4곳) |
| `c985f7de3` | `window_body_font` | 최근 글꼴, 대표 글꼴, 글꼴 설정 저장소 (3곳) |
| `c83bc0fc0` | `window_calendar_stamp` | 날짜·시간 형식 읽기·저장 (2곳) |
| `17776dcf2` | `window_common_snippets` | 상용구 저장소와 개정 (1곳) |
| `901f05da8` | `window_document_view` | 업무 저장소 8, 보호 원본 정책 2, 문서별 보기 저장소 1 (11곳) |
| `866ed234a` | `window_tabs` | 탭 보호 업무 저장소 (1곳) |
| `f6f16c1e8` | `window_history_summary` | 이력 요약 업무 확인 (1곳) |
| `abda9e6cd` | `window_candidate_activity` | 후보 실행 기록 (1곳) |
| `8db272ef8` | `window_paragraph_tabs` | 서식 대상 업무 (1곳) |
| `24e38b91d` | `window_reference_requests` | 참고 자료 검색 재개 (1곳) |
| `3a1a916d6` | `window_manual_macro_model` | 수동 매크로 모델 요청·완료의 업무 재확인 (4곳) |
| `e6661cd38` | `window_body_style` | 사용자 스타일 번호키의 문서별 보기 저장소, 업무 저장소 (2곳) |
| `aac9f02a5` | `window_macro_library` | 매크로 저장소 열기 4, 가져오기 미리 보기 3 (7곳) |
| `8ba0cd85c`, `5d8126927` | `window_agent_loop` | 실행 기록 업무 저장소 (1곳), 쓰지 않게 된 import 정리 |
| `1e200b5a5` | `window_agent_loop` | 호스트형 공급자 어댑터 생성 (3곳) |
| `26315283e` | `window_body_form_fields` | 양식 사본의 업무 활성화 스냅샷 보류 (1곳) |
| `22d1c6ad8` | `window_business_templates` | 업무 저장소, 매크로 저장소 (2곳) |
| `8f6750749` | `window_business_templates` | 업무 양식 저장소 (3곳) |
| `7d650bfe6` | `window_open_tabs` | 다시 열 탭의 활성 업무 (1곳) |
| `25902ea09` | `window_open_tabs` | 다시 열 탭 저장소 (1곳) |
| `778aea8e0` | `window_screen_state` | 창 위치 저장소 (1곳) |
| `3a4649c3a`, `2b3447460` | `reference_selection_dialog` | 옮겼다가 되돌림(아래 남은 것) |

`5b6d124cb`에서 `.dosa/window.md`의 코드 위치 표에 세션 경계 행과 설명을 더했다.

**가져갈 때.** 세션 파일에 함수를 차례로 더했으므로 이 회차의 커밋은 앞에서부터 순서대로 가져가야 한다. 세션 함수를 더한 커밋이 그 함수를 쓰는 창 모듈 커밋보다 앞에 있다. 창 모듈 쪽 변경은 모두 한두 줄 교체라, 같은 줄을 다른 세션이 고쳤을 때만 충돌한다.

**합본 빌드에서 볼 것.** 새 시험은 없다. 먼저 `--bin jueony-editor-native`와 시험 대상(`--features native-isolated-desktop-tests,model-loopback-tests`)이 컴파일되어야 한다. 쓰지 않게 된 import를 지운 파일은 `window_calendar_stamp`, `window_candidate_activity`, `window_paragraph_tabs`, `window_open_tabs`, `window_agent_loop`이다. `window_recovery_preferences`는 시험 모듈에 `ViewPreferencesStore` import를 직접 넣었다. 동작 회귀는 보기 설정(채팅 너비·집중 보기 재시작, 글꼴 팝업, 날짜·시간, 상용구), 문서 보기 복원, 보호 원본 저장, 매크로 목록 가져오기, Agent 루프 공급자 선택을 지나는 기존 격리 시험으로 확인한다.

**남은 것.**

- `window_google_account.rs`의 `GoogleAccountStore::open` 3곳(NR-20)과 `window_legacy_model_keys.rs`의 `CredentialStore::open` 2곳(NR-18)은 자격 증명 저장소다. 업무·보기 설정 세션에 넣을 성격이 아니어서 계정·자격 증명 세션을 따로 설계해야 한다. 두 세션이 지금 만들고 있는 모듈이라 손대지 않았다.
- `reference_selection_dialog.rs`의 업무 저장소 열기 1곳은 옮겼다가 되돌렸다. 이 파일은 `tests/win32_pdf_reference_dialog.rs` 시험 크레이트에도 `#[path]`로 포함되는데, 그 크레이트에는 `workspace_session`이 없다. 옮기려면 창이 저장소 열기 함수를 대화상자에 넘기거나, 시험 크레이트에 작은 세션 대역을 두어야 한다.
- `ModelJob::spawn_*` 19곳은 옮기지 않았다. 이 호출은 `ModelSession::start`에 넘기는 작업 시작 클로저 안에 있다. 실제 공급자 호출은 `ModelJob`의 작업 스레드가 `model_port_router`가 고른 포트로 한다. 따라서 창 코드가 직접 하는 LLM 네트워크 호출은 아니다. 다만 작업 종류와 키·동의를 창 코드가 고르는 구조는 그대로다. NR-21(G083)이 같은 호출을 포트로 바꾸는 중이라, 지금 감싸면 그 작업과 같은 줄이 부딪친다. 위치는 `window_model_requests` 6, `window_read_requests` 4, `window_local_audit` 2, `window_local_model` 2, `window_manual_macro_model` 2, `window_agent_loop`·`window_character_style_agent`·`window_body_form_fields` 각 1이다.
- `window_manual_macro_model.rs`의 `OpenAiResponses::loopback`은 `#[cfg(all(test, …, model-loopback-tests))]` 안의 시험용 전송이라 남겼다.
- 엔진(WASM 시절의 엔진 직접 호출에 해당하는 `rhwp_wrap`) 호출은 창 모듈에 없다.
- 위 남은 지점과 합본 빌드·흐름 회귀 확인이 끝나기 전까지 R12는 부분이다.

3차의 `a0de51da1`은 합본 시험 빌드 오류를 고쳤다. `8db272ef8`이 `window_paragraph_tabs.rs`에서 `WorkspaceStore` import를 지웠는데, 자식 시험 `window_nested_tabs_test.rs`가 `use super::*`로 그 이름을 쓰고 있었다. 시험 파일에 import를 직접 넣었다. 3차에서 import를 지운 나머지 다섯 파일도 자식 모듈과 시험 모듈을 다시 훑었고, 지운 이름을 쓰는 곳은 그 하나였다.

### 4차: 자격 증명 저장소와 모델 작업 시작을 경계 뒤로

3차의 남은 것 가운데 자격 증명 저장소 5곳과 `ModelJob::spawn_*` 19곳을 옮겼다. 호출 지점 하나씩 커밋했고, 커밋마다 바로 앞에서 `claude/native-integration-20261201`을 합쳤다. 모두 이미 최신이었다. 빌드·시험은 하지 않았다.

**import를 지울 때 확인한 것.** 이름을 지우기 전에 같은 파일의 시험 모듈과 `#[path]` 자식 모듈에서 그 이름을 찾았다. 쓰는 곳이 있으면 그 모듈에 import를 직접 넣었다.

- `window_google_account.rs`에서 `ProfileArea`·`ProfileDirectory`·`GoogleAccountStore`를 지우고, 자식 시험 `window_google_account_test.rs`에 import를 넣었다.
- `window_legacy_model_keys.rs`에서 `CredentialStore`를 지우고, `tests` 모듈에 import를 넣었다. 같은 파일의 `win32_tests`와 `fixture`는 지운 이름을 쓰지 않는다.
- `window_agent_loop.rs`와 자식 `window_character_style_agent.rs`에서 지운 턴 포트 타입, `ports`, `ModelJob`은 두 파일의 시험 모듈에서 쓰이지 않는다.

**경계.**

- [credential_session.rs](../../../apps/editor-native/src/credential_session.rs)(새 파일)이 Google 계정 저장소와 모델 키 저장소를 연다. 창의 자유 함수 다섯 개를 본문 그대로 옮기고 이름만 붙였다: `open_account_store` → `open_google_account_store`, `save_connection` → `save_google_connection`, `remove_connection` → `remove_google_connection`, `review` → `review_legacy_keys`, `import` → `import_legacy_keys`. 이전 모델 키 창은 `use crate::credential_session::{import_legacy_keys as import, review_legacy_keys as review}`로 원래 이름을 유지한다. 그래서 그 파일의 시험은 그대로다.
- [model_launch.rs](../../../apps/editor-native/src/model_launch.rs)(새 파일)이 창이 모델 작업을 시작할 때 부르는 곳이다. 창은 `ModelSession::start`에 넘기는 시작 클로저 구조를 그대로 두고, 그 안에서 하려는 일을 말한다: `structured_edit`, `body_candidates`, `read_suggestion`, `body_draft`, `layout_audit`, `chat_or_rewrite`, `local_*`, `agent_turn`. 어떤 `ModelJob` 함수와 공급자 포트를 쓸지는 이 모듈과 `model_port_router`가 정한다. 창에서 `spawn_openai_*` 같은 공급자 이름이 붙은 작업 이름이 없어졌다.
- 창이 공급자 포트를 직접 고르던 세 곳도 옮겼다. A001 본문 초안의 `ports::openai_shaped` 블록은 `body_draft`로 옮겼다. Agent 루프의 공급자별 턴 포트 선택 `agent_turn_port`는 함수째 본문 그대로 옮겼다. 글자 스타일 요청의 `ports::openai_strict`와 `StrictTurnPort` 조립은 `strict_turn_port`로 옮겼다. 글자 스타일 요청은 포트를 얻지 못했을 때 같은 안내를 내지만, 안내 전에 도구 정의를 먼저 만든다. 도구 정의에는 부작용이 없다.

**옮긴 지점(커밋 26개).**

| 커밋 | 모듈 | 옮긴 지점 |
| --- | --- | --- |
| `e6bb50c97` | `window_google_account` | Google 계정 저장소 열기 |
| `c2887598b` | `window_google_account` | 연결 저장 |
| `1fa79dc21` | `window_google_account` | 연결 삭제 |
| `77c07b65a` | `window_legacy_model_keys` | 이전 키 미리 보기 |
| `aae9d7551` | `window_legacy_model_keys` | 이전 키 가져오기 |
| `255704a7f` | `window_model_requests` | 구조 편집 (`spawn_openai_edit`) |
| `31a296840` | `window_model_requests` | 본문 후보 (`spawn_openai_body_candidates`) |
| `43b88d306` | `window_model_requests` | 읽기 제안 (`spawn_openai_read_suggestion`) |
| `4c0f2a9eb` | `window_model_requests` | A001 본문 초안 (포트 선택 블록과 `spawn_body_draft_with`) |
| `e1e38ab2e` | `window_model_requests` | 배치 점검 (`spawn_openai_layout_audit`) |
| `b10586aea` | `window_model_requests` | 대화·재작성 (`spawn_chat_or_rewrite`) |
| `4125f0139`, `2cea4dc0d` | `window_read_requests` | 읽기 시작점 2곳 (`spawn_local_read_seed`) |
| `c09a665c5` | `window_read_requests` | 읽기 범위 재작성 (`spawn_chat_or_rewrite`) |
| `1bb7705d9` | `window_read_requests` | 로컬 읽기 범위 제안 |
| `99f35749e`, `bd430c642` | `window_local_model` | 로컬 연결 확인, 로컬 대화 |
| `752a9c468`, `cb44a4f7b` | `window_local_audit` | 로컬 배치 점검, 로컬 선택 요약 |
| `9547b3877` | `window_body_form_fields` | 로컬 양식 제안 |
| `1a6e34c33` | `window_manual_macro_model` | 수동 매크로 모델 대화 |
| `7b1d3b2d7` | `window_agent_loop` | 공급자별 턴 포트 선택(`agent_turn_port`) |
| `167876eaf` | `window_agent_loop` | Agent 턴 시작 |
| `699a02055` | `window_character_style_agent` | 엄격 도구 턴 포트 조립 |
| `7e6cc2c0b` | `window_character_style_agent` | 글자 스타일 턴 시작 |
| `2a2b4ac82` | `.dosa/window.md` | 세션 경계 행에 두 모듈 추가 |

**셈.** 3차와 같은 방법으로 세면 창 모듈 제품 코드에 다음이 남았다.

- 저장소 직접 열기: 0곳
- `ModelJob::spawn_*`: 1곳
- `ports::` 직접 사용: 0곳
- 공급자 어댑터 생성: 1곳

남은 각 1곳은 `window_manual_macro_model.rs`의 `#[cfg(all(test, …, model-loopback-tests))]` 블록 안 시험용 루프백 전송(`OpenAiResponses::loopback`과 `spawn_with`)이다. 문장에 붙은 시험 설정이라 검사가 제품 코드로 센다.

**가져갈 때.** 두 새 파일에 함수를 차례로 더했으므로 순서대로 가져가야 한다. 창 모듈 쪽은 모두 한두 줄 교체다. 예외는 A001 블록과 `agent_turn_port` 삭제, import 줄 정리다.

**합본 빌드에서 볼 것.** 새 시험은 없다. 컴파일, 그리고 다음 기존 시험이 대상이다.

- Google 계정 격리 시험(`window_google_account_test`)
- 이전 키 시험(`window_legacy_model_keys::tests`, `win32_tests`)
- Agent 루프·글자 스타일 요청(`native_n031_agent_loop`, `window_agent_loop_test`)
- 모델 요청 루프백 시험들(`window_model_agent_test` 아래)

**남은 것.**

- `reference_selection_dialog.rs`의 업무 저장소 열기 1곳(3차 남은 것 그대로)
- 창 코드가 기능별로 공급자를 확인하는 곳(예: 특정 기능은 OpenAI 선택일 때만 연다)은 기능 안내라 그대로 두었다. 작업과 포트를 고르는 일은 이제 창에 없다.
- 합본 빌드와 업무 전환·닫기·복구·포커스 흐름 회귀 확인

### 5차: 남은 UI 직접 호출 정리와 경계 시험

통합 `09f0e76b7`을 합친 뒤 진행했다. 빌드·시험은 하지 않았다.

| 커밋 | 내용 |
| --- | --- |
| `825aae046` | 참고 자료 대화상자의 업무 저장소 열기를 `WorkspaceSession::store_at`로 옮겼다. 이 파일을 포함하는 시험 크레이트 `win32_pdf_reference_dialog`에는 기존 `file_dialog` 대역처럼 `store_at`과 똑같은 `workspace_session` 대역을 두었다. |
| `cb3757271` | 셸의 `current_macro_workspace`를 본문 그대로 `workspace_session.rs`로 옮겼다. 셸은 `use`로 다시 가져와 매크로 쪽 호출 50여 곳을 그대로 둔다. 시험 2건을 더했다. |
| `27e9e8ccd` | 보기 설정 세션 시험 2건: 프로필 폴더가 없을 때 기본값을 돌려주고 폴더를 만들지 않는지, 저장 뒤 다시 읽히는지 |
| `c14cbd1ce`, `b5df28f95` | 업무 관리 대화상자의 이전 프로필 미리 보기 2곳(`WorkspaceStore::preview_legacy_*`)을 업무 세션으로 옮겼다. **두 커밋은 함께 가져가야 한다.** 첫 커밋만으로는 아직 없는 세션 함수를 부른다. |
| `179e73065` | R12 경계 시험 `r12_boundary_test.rs`. 창(`window*.rs`)·대화상자(`*_dialog.rs`) 제품 코드를 대상으로, 주석·리터럴을 지우고 시험 `cfg` 아래 항목·문장은 빼고 읽는다. 금지하는 직접 호출은 저장소 열기(`…Store::open`·`open_*`·`preview_*`·`with_protected_original_policy`), `ModelJob::spawn*`, `ports::`, 공급자 어댑터 생성, `rhwp_wrap::`·`RhwpWrap::`다. 파서 자체 시험도 함께 넣었다. |
| `eb980ea7c` | 셸의 단축키 판정 함수 11개를 본문 그대로 `window_shortcut_keys.rs`로 옮겼다. 셸은 같은 이름으로 다시 가져오고, 판정 시험 1건을 더했다. `window.rs`는 2,486줄이다. |
| `f7b0cd308` | 포트 라우터 `hosted_text` 시험 1건 |

**R12가 이제 덮는 것.**

- 셸(`window.rs`)에는 창 등록·생성, `window_proc`, `WindowState` 조립, 화면 좌표·포커스 도우미만 남았다.
- 창·대화상자 모듈은 저장소를 직접 열지 않는다. 모델 작업 시작, 공급자 포트 선택, 공급자 어댑터 생성, 엔진 래퍼 호출도 직접 하지 않는다. 이를 소스 검사 시험이 지킨다.
- 이 일들은 `preference_session`, `workspace_session`, `credential_session`, `model_launch`, `model_port_router`, `ModelSession`이 맡는다.

**남은 것.**

- 외부 환경이 필요 없는 것:
  - 합본 빌드에서 이번 시험들을 실행하는 일. 경계 시험, 세션 시험, 단축키, 라우터 시험이다.
  - 업무 전환·닫기·복구·포커스 흐름의 기존 격리 시험을 다시 실행하는 일.
- `preview.rs`의 업무 파일 저장과 `reference_citation_edit.rs`의 인용 보류는 업무 저장소를 직접 연다. 둘 다 창이 아닌 문서 세션·인용 컨트롤러 쪽이라 경계 시험 대상에서 뺐다. `reference_citation_edit.rs`는 `native_r10_context_boundary` 시험 크레이트에도 포함된다.
- 외부 환경이 필요한 것: 실제 Windows 키보드·고DPI·스크린리더와 한글 동작 비교(R12 행의 native_acceptance)

## NR-13 이름 붙은 완료 조건 시험 (G053·G054·G056·G057·G060~G064)

구현은 이미 DONE이지만 통합 실행이 ID로 확인할 시험이 없던 9개 항목에 `g0xx_` 시험을 더했다. 통합 `7b9ea39ba`를 합친 뒤 시작했다. 중간에 나온 `56b6afe0e`는 G064 첫 커밋 뒤에, `963dd78f1`은 G053 수정 커밋 뒤에 합쳤다. 빌드·시험은 돌리지 않았다.

행의 완료 조건은 "파일 재열기·붙여넣기 자산 및 한글 쪽·단 조판"이다. 시험은 이 조건을 다음처럼 확인한다.

- 모든 시험은 HWP·HWPX 두 형식에서 돈다.
- 결과를 `save_new_file`로 디스크에 쓰고 `open_file`로 다시 연 뒤 값과 쪽 배치를 본다.
- 이어서 다시 연 문서에 붙여 넣고 한 번 더 저장해 다시 연다.
  - 구역 항목(G053·G054·G056·G057·G064)은 글자와 PNG 자산을 붙여 넣는다. PNG는 같은 바이트·크기로 다시 그려지는지 본다.
  - 쪽 붙이기 항목(G060~G063)은 붙인 글자·원본 용지·굵기·PNG 자체를 자산으로 본다.
- 입력 파일이 바뀌지 않았는지도 본다.
- 기존 시험의 고정 문서와 도우미를 그대로 썼고, 기존 시험 이름은 바꾸지 않았다.

| ID | 파일 | 새 시험 |
| --- | --- | --- |
| G053 | `engine/rhwp-wrap/src/rhwp/page_border_policy.rs` | `g053_reopened_files_draw_the_same_border_lines_for_each_scope_in_both_formats` |
| G053 | `apps/editor-native/tests/native_page_border_policy.rs` | `g053_page_border_policy_survives_file_reopen_and_a_later_paste_in_both_formats` |
| G054 | `apps/editor-native/tests/native_page_gradient.rs` | `g054_two_color_background_survives_file_reopen_a_paste_and_a_solid_revert_in_both_formats` |
| G056 | `apps/editor-native/tests/native_page_setup_scope.rs` | `g056_selected_section_paper_survives_file_reopen_and_a_later_paste_in_both_formats` |
| G057 | `apps/editor-native/tests/native_master_position.rs` | `g057_master_text_and_position_survive_file_reopen_and_a_later_paste_in_both_formats` |
| G060 | `apps/editor-native/tests/native_body_page_text_copy.rs` | `g060_page_text_paste_survives_file_reopen_and_pastes_again_in_both_formats` |
| G061 | 같은 파일 | `g061_original_paper_page_keeps_every_page_size_through_reopen_and_a_later_paste_in_both_formats` |
| G062 | 같은 파일 | `g062_pasted_weights_and_paragraph_style_survive_two_file_reopens_in_both_formats` |
| G063 | 같은 파일 | `g063_png_page_keeps_its_picture_asset_through_two_file_reopens_in_both_formats` |
| G064 | `apps/editor-native/tests/native_remove_empty_section.rs` | `g064_removed_middle_section_survives_file_reopen_and_a_paste_at_the_joined_boundary_in_both_formats`, `g064_removed_final_section_survives_file_reopen_and_a_paste_at_the_new_end_in_both_formats` |

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_page_border_policy --test native_page_gradient --test native_page_setup_scope --test native_master_position --test native_body_page_text_copy --test native_remove_empty_section g0
```

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path engine/rhwp-wrap/Cargo.toml --lib g053_
```

**참고.**

- `png`가 Windows 전용 의존성이라 PNG를 쓰는 편집기 시험(G053 편집기·G054·G056·G057·G063·G064)에는 `#[cfg(windows)]`를 붙였다.
- G053·G054·G057의 PNG는 편집한 구역이 아닌 다음 구역에 붙였다. 쪽 테두리 정책은 그림이 든 구역을 읽지 않고, 배경·바탕쪽 읽기도 그런 구역에서 검증된 적이 없어서다. 그 뒤에는 편집한 구역의 값만 다시 읽는다.
- G053 편집기 시험의 고정 문서(`section-default-tabs.hwpx`)는 모든 문단에 탭이 있다. 탭이 있는 문단에는 그림을 넣을 수 없다(`supports_plain_body_edit`). 그래서 이 문서에는 글자만 붙이고, PNG는 탭 없는 두 구역 문서에 쪽 범위를 바꾼 뒤 붙인다.
- G053·G054는 다시 연 문서를 저장하면 같은 바이트가 나오는지도 본다. 기존 기능 시험이 이미 기대는 성질이다.
- 읽기만으로 정할 수 없어 실행으로 확인해야 하는 것:
  - HWP에서 두 색 배경(G054)이나 서식 있는 바탕쪽(G057)이 있는 문서에 PNG를 넣을 때 문서 정보 재구성이 받아들여지는지
  - 위의 바이트 동일성
- 새 Win32 시험은 없다. 메뉴·승인 창 경로는 기존 격리 시험이 맡는다.
  - `native_page_border_policy_menu_applies_and_cancels`
  - `native_two_color_background_menu_renders_and_reopens`
  - `selected_section_range_menu_validates_cancels_and_saves_both_formats`
  - `master_page_menu_edits_moves_and_removes_one_line_in_both_formats`
  - `native_page_text_menu_checks_tab_revision_cancel_and_undo`
  - `original_paper_paste_menu_binds_two_open_tabs`
  - `native_cross_tab_body_page_weight_checks_definitions_and_source`
  - `native_rowless_hwpx_png_page_cross_tab_menu`
  - `native_empty_section_menu_*`
- 제품 쪽 변경은 없다. 외부 환경 없이 할 수 있는데 빠진 완료 조건은 찾지 못했다.
- 남는 것(외부 환경 필요): 한글 2024와의 쪽·단 조판 대조(12-01 결정으로 보류)

## NR-13 AI Agent 연결 (G053·G054·G056·G057)

native_agent가 PLANNED인 네 항목을 CONNECTED 항목(A034 구역 용지, A040 단, A041 쪽 감추기)과 같은 길로 연결했다. 통합 `963dd78f1`을 합친 뒤 시작했고, 첫 커밋 전에 `4076a411d`을 합쳤다(`model_session.rs` 충돌은 양쪽을 살려 풀었다). 빌드·시험은 돌리지 않았다.

| ID | 커밋 | 메뉴 | 엄격 도구 | 로컬 변경 |
| --- | --- | --- | --- | --- |
| G053 | `5aa9148f9` | 1694 OpenAI 현재 구역 쪽 테두리 범위 제안 | `set_section_page_border` | 표시 범위와 양쪽·홀수·짝수의 머리말·꼬리말 포함 |
| G054 | `ed8d17e7c` | 1695 OpenAI 구역 두 색 그러데이션 제안 | `set_section_page_gradient` | 양쪽·홀수·짝수 범위, 두 색, 각도 |
| G056 | `8382a300a` | 1696 OpenAI 구역 범위 용지 설정 제안 | `set_section_paper_range` | 구역 범위(현재·선택·전체)와 용지·방향·여백 |
| G057 | `a3c96d94c` | 1697 OpenAI 한 줄 바탕쪽 위치 제안 | `set_section_master_position` | 바탕쪽 가로 위치 |

**흐름.** 네 항목은 공통 모듈 `agent_section_layout.rs`(`SectionLayoutReview`)를 쓴다.

1. 사용자가 대화상자에서 값을 고른다. 입력 형식은 기존 수동 메뉴의 해석기를 그대로 쓴다.
2. `Preview::capture_agent_section_layout`이 현재 구역·버전·원본 파일·형식을 붙잡는다. 같은 형식 사본에 적용해 저장하고 다시 열어 값과 모든 쪽 배치를 비교한다. G056은 범위 밖 구역의 용지가 그대로인지도 본다. 현재 값과 같은 변경은 거절한다.
3. `ModelJob::spawn_openai_edit`이 포트 라우터(`ports::openai_strict`)로 고정 문구와 슬롯 0 하나뿐인 엄격 도구를 보낸다. 고른 값, 구역 번호, 본문은 보내지 않는다. 다른 슬롯이나 덧붙인 필드가 있는 응답은 거절한다.
4. 응답이 오면 `prepare_section_layout`이 검토 대기열에 올린다. 바뀌는 값마다 구조 단위가 붙는다. 바탕쪽은 `MasterPage`, 나머지는 `Section`이다.
5. 승인하면 다시 확인한 뒤 한 번의 되돌릴 수 있는 편집으로 적용한다.
   - 확인: 편집기·문서·버전·탭·구역·현재 값·원본 파일 지문을 다시 보고 사본 적용도 다시 돌린다.
   - 이미 적용한 승인이나 지난 버전은 거절한다.

**G057 범위.** 바탕쪽 문구는 이미 연결된 한 줄 바탕쪽 메뉴(1643/1644)가 맡는다. 공개 API에는 문구와 위치를 한 번에 바꾸는 호출이 없다. 둘을 묶으면 되돌리기가 두 번 필요해지므로, 이 메뉴는 위치만 바꾼다.

**새 시험.**

| ID | 실행 경로 시험 (`src/agent_section_layout.rs`) | 계약 시험 (`tests/nr13_section_layout_agent.rs`) |
| --- | --- | --- |
| G053 | `g053_agent_page_border_runs_through_an_injected_port_and_applies_once_in_both_formats` | `g053_agent_page_border_contract_sends_only_the_fixed_prompt_and_slot` |
| G054 | `g054_agent_gradient_runs_through_an_injected_port_and_applies_once_in_both_formats` | `g054_agent_gradient_contract_sends_only_the_fixed_prompt_and_slot` |
| G056 | `g056_agent_section_range_paper_runs_through_an_injected_port_and_applies_once_in_both_formats` | `g056_agent_section_range_paper_contract_sends_only_the_fixed_prompt_and_slot` |
| G057 | `g057_agent_master_position_runs_through_an_injected_port_and_applies_once_in_both_formats` | `g057_agent_master_position_contract_sends_only_the_fixed_prompt_and_slot` |

- 실행 경로 시험: HWP·HWPX 파일을 디스크에서 연 뒤, 주입한 포트로 `ModelJob::spawn_openai_edit_with`를 실제로 돌린다.
  - 사본 적용은 문서·이력·파일을 바꾸지 않고, 구조 단위가 생기는지 본다.
  - 포트에는 고정 문구와 도구 이름, 슬롯 0 스키마만 가는지 본다. 위조 응답은 거절된다.
  - 다른 구역에서는 승인이 거절되고, 한 번 적용하면 버전이 하나 오른다. 같은 승인을 다시 쓰거나 지난 버전에 쓰면 거절된다.
  - 저장한 파일을 다시 열어 값과 이웃 구역을 보고, 되돌리기 한 번으로 원래 값이 돌아오는지 본다.
  - 원본 파일을 바꾸면 `SourceChanged`가 되는지 본다.
- 계약 시험(Windows 전용): 슬롯 0만 받는 스키마, 다른 슬롯·덧붙인 필드·빈 응답 거절, 다른 문구와 모델은 포트에 닿지 않는지, 포트 오류가 그대로 전달되는지 본다.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native section_layout
```

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test nr13_section_layout_agent
```

**남은 것.**

- 외부 환경이 필요 없는 것:
  - 위 시험의 실제 실행
  - 네 메뉴의 Win32 대화상자·검토 창 경로를 격리 데스크톱과 로컬 WinHTTP로 돌리는 시험. A034의 `native_openai_a034_section_paper_menu` 같은 시험이 아직 없다. → 아래 "병합 뒤 확인과 Win32 창 시험"에서 더했다.
- 외부 환경이 필요한 것: 정식 OpenAI 공급자, 한글 2024와의 조판 대조

### 병합 뒤 확인과 Win32 창 시험

통합 `222229d42`(`c98f9d72a` 포함)를 합쳤다. 빌드·시험은 돌리지 않았다.

**병합 뒤 확인.** 고칠 것이 없었다. 다음을 다시 읽었다.

- `model_session.rs`
  - `PendingDocumentEdit` 열거형에서 `SectionLayout`은 `SectionPaper`와 다른 세션의 `NestedCellText`·`NestedSpan` 사이에 있다.
  - 승인 확인 매치는 51개 변형을 각각 한 번씩 다룬다. `SectionLayout(_)`이 `SectionPaper(_)` 바로 뒤에 있고, `TableGeometry`·`NestedCellText`·`NestedSpan`도 들어 있다.
- `agent_edit_controller.rs`의 적용 매치도 모든 변형을 다루며 와일드카드가 없다.
- `window_model_requests.rs`
  - 전수 `ModelCommand` 매치는 92개 변형을 모두 다룬다.
  - `SectionLayout(_)` 목록 두 곳, 공급자 안내 두 곳, 요청 분기(`SectionPaper` 다음), 전송 전 재확인(`SectionPaper` 다음)이 그대로다.

**Win32 창 시험.** 새 파일은 `src/window_agent_section_layout_winhttp_test.rs`이고, `window_agent_bookmark_test.rs` 아래에서 `native-isolated-desktop-tests`·`model-loopback-tests` 기능으로 묶었다.

| ID | 커밋 | 시험 |
| --- | --- | --- |
| G053 | `48030ea2d` | `g053_agent_window_page_border_declines_approves_and_undoes_in_both_formats` |
| G054 | `73cc99626` | `g054_agent_window_gradient_declines_approves_and_undoes_in_both_formats` |
| G056 | `57cccb057` | `g056_agent_window_section_range_paper_declines_approves_and_undoes_in_both_formats` |
| G057 | `965315ebd` | `g057_agent_window_master_position_declines_approves_and_undoes_in_both_formats` |

- 각 시험은 `window_tabs_test::on_worker_desktop`에 캡처 없는 함수 닫힘을 넘긴다. 창마다 공용 `ModalWatchdog`를 켠다.
- HWP·HWPX 파일을 탭으로 연 뒤 메뉴(1694–1697)를 보낸다.
  1. 로컬 대화상자에 답한다(G056은 구역 범위 창과 용지 창).
  2. 네트워크 검토를 승인한다.
  3. 루프백이 받은 요청이 고정 문구, 도구 이름, 슬롯 0 스키마뿐이고 로컬 값·본문이 없는지 본다.
- 편집 검토를 한 번 거절한다. 버전과 파일이 그대로인지 본다.
- 다시 요청해 승인한다.
  - 적용 메시지를 두 번 보내도 편집은 하나다.
  - 저장한 파일을 다시 열어 값과 이웃 구역을 본다.
  - 되돌리기 한 번으로 원래 값이 돌아오고, 더 되돌릴 이력은 없다.
  - 입력 파일은 그대로다.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests section_layout_winhttp -- --test-threads=1 --nocapture
```

## 교차 검토 (nr16-commands의 NR-13 시험, 2026-12-02)

통합 `0d1c87e2d`와 `1d26c99ee`를 합친 뒤 진행했다. 빌드·시험은 돌리지 않았다. 대상은 nr16-commands 세션이 12-01 밤에 더한 시험 14개다.

- `tests/nr13_acceptance.rs`의 A026·A027·A028·A040·A041·A044·A045·A046 8개
- 비GUI Agent 시험 3개
  - `agent_empty_section_test.rs`의 A027·G064
  - `agent_review/line_number_tests.rs`의 G058
- 루프백 창 시험 3개
  - `window_agent_section_merge_wire_test.rs`의 A027·G064
  - `window_agent_line_numbers_winhttp_test.rs`의 G058

각 시험을 지금의 제품 코드와 고정 문서에 맞춰 읽었다.

**고친 시험 (8개, 커밋 3개)**

| 커밋 | 고친 것 | 까닭 |
| --- | --- | --- |
| `5f821c4c9` | `undo_redo_round_trip`이 다시 실행한 뒤 한 번 더 되돌린 현재 판을 돌려준다. | 다시 실행하면 앞의 되돌린 판은 지난 판이 된다. `host.rs`의 `current_document`가 지난 판 읽기를 `StaleVersion`으로 거절하므로, 이 도우미를 쓴 A026·A028·A040·A041(HWPX)·A044·A045·A046이 다음 읽기에서 실패했다. |
| `12c16ffb0` | A027은 그림 없는 문서에서 빈 구역을 지우고, PNG는 삭제·재열기 뒤 앞 구역에 붙여 넣어 확인한다. 그림이 있는 문서의 거절은 따로 확인한다. | 엔진의 빈 구역 삭제 계획(`get_empty_section_removal_plan_native`)은 모든 구역을 보고, 그림 조판 부호가 하나라도 있으면 거절한다. 그래서 `can_remove_empty_section`이 거짓이 되어 시험이 바로 실패했고, 다단 빈 구역 거절도 그림 때문에 따로 확인되지 않았다. 제품이 의도한 거절이다. |
| `b84c8b60a` | 파일 머리에 `#![cfg(windows)]`를 붙였다. | `png`가 Windows 전용 의존성이다. |

**고칠 것 없음 (6개).** A027·G064·G058 비GUI·창 시험의 함수와 서명, 오류 변형, 고정 문서, 캡처 없는 데스크톱 닫힘, 시험 이름과 함수 이름의 일치, 공용 감시, 기능 게이트를 확인했다.

**제품 결함 의심: 없음.**

**확인하지 못한 것과 참고**

- A045: 바탕쪽 한 줄 "바탕쪽 한 줄"(공백 둘)이 쪽 배치에서 한 조각으로 그려진다고 가정한다. 공백 하나인 줄만 확인된 적이 있다. 실패하면 `shows_line`이 조각을 이어 비교해야 한다.
- A026·A044·A045·A046: PNG가 든 문서에서 합치기·단색 배경·바탕쪽 편집이 래퍼의 문서 정보 재구성 검사(`doc_info_can_rebuild`)를 통과한다고 가정한다. 코드상 막을 까닭은 없지만 실행으로 확인된 적이 없다.
- `a027_agent_window_menu_1864_…`은 기존 `native_openai_r04_remove_empty_middle_section`과 같은 `exercise(Wire::RemoveMiddle)`를 돈다. 창 흐름이 두 번 돌지만 실패는 아니다. 기존 시험 이름을 바꾸거나 지우지 않는다는 규칙 때문에 그대로 두었다.
- G058 비GUI 시험은 이름과 달리 Agent 재확인 함수(`check_agent_line_numbers`·`apply_agent_line_numbers`)를 거치지 않고 코어 호출로 거절과 적용을 본다. Agent 재확인은 창 시험이 맡는다.

## 교차 검토 2 (arch-facade의 12-02 0시 이후 커밋)

통합 `8d35ffcbf`를 합친 뒤 진행했다. 빌드·시험은 돌리지 않았다.

**대상 (6건).** `claude/arch-facade-ad73ad`에서 12-02 0시 이후 그 세션이 직접 만든 커밋이다.

- 시험 3개
  - `91f5b2d21`: `g068_agent_window_section_tabs_failed_render_keeps_the_page_then_applies_and_undoes_in_both_formats`
  - `53be8baae`: `g069_agent_window_section_tabs_save_corrected_tab_values_and_undo_in_both_formats`
  - `33102d9e0`: `g070_agent_window_rewrite_before_a_long_table_keeps_the_end_paragraph_page_in_both_formats`
- `91f5b2d21`의 시험 전용 그리기 실패 주입 `preview::FAIL_NEXT_SECTION_TABS_RENDER`
- G099 각주 재시작 시험 두 개에 붙인 공용 감시(`a666091ee`, `778ee1b61`)

**확인한 것.**

- 이름과 서명, 오류 갈래, 안내 문구
- 모달·`set_notice` 동안 남은 `RefCell` 빌림
- 값을 잡는 데스크톱 닫힘, 공용 감시
- 다른 창을 여는 키
  - G070은 키를 보내지 않고 `ModelRewrite` 명령을 보낸다.
  - 그 앞에 열리는 "OpenAI 요청"과 네트워크 검토는 `with_review_driver`가 답한다.
- 되돌리기 뒤 판 비교. 성공한 되돌리기 뒤에 판이 같다고 단정하는 곳은 없다.
  - G068은 빈 이력의 되돌리기 뒤 `is_current_version(before)`를 본다. `HistoryUnavailable`이 판을 바꾸기 전에 돌아오므로 맞다.
- 메뉴 ID. 1659는 여전히 "OpenAI 현재 구역 기본 탭 간격 제안…"이다.
- 기능 게이트와 `#[path]` 포함
- 실패 주입: 캐럿 쪽·첫 쪽 두 시도가 모두 실패하고, `record_projected_change`가 체크포인트로 되돌린 뒤 판·쪽을 그대로 둔다.
- 감시 두 곳: `hwnd`가 범위 안에 있고, 창보다 먼저 정리된다.

**결과.**

- 고친 것: 없음
- 제품 결함 의심: 없음

**참고.**

- G068의 실패 안내 단언은 성공 문구가 아닌지만 본다. `AgentEditError::Engine(_)`의 문구 "선택한 본문 변경을 적용할 수 없습니다."로 좁히면 더 강해진다. 틀린 것은 아니라 그대로 두었다.
- G069·G070 창 시험의 단언은 같은 엔진 동작을 보는 `preview/g069_agent_section_tabs_test.rs`·`g070_agent_terminal_owner_test.rs`와 같다. 이 시험들이 실행된 기록은 찾지 못했다. 그쪽이 실패하면 창 시험도 같은 단언에서 실패한다.
- 무시 표시가 없는 `on_worker_desktop` 시험은 부모가 자식 종료 코드만 본다. 넘긴 이름이 함수 이름과 다르면 아무것도 돌지 않고 통과한다. 세 시험 모두 이름이 같다.

## 22b 창 시험 실패 대응: 맞는 대화상자는 화면 맞춤에서 제외 (`68f426999`)

통합 `ab7756cfa`를 합친 뒤 고쳤다. 빌드·시험은 돌리지 않았다.

22b에서 창 시험 약 20개가 함께 실패했다. 대부분 `window_table_caption_test`에 있고, 주된 증상은 다음 두 가지다.

- 소유 창 타이머의 운전자가 대화상자를 처리하지 못했다("object modal did not process the driver action").
- 자식 작성 프로세스가 먼저 끝났다.

**확인한 것.**

- `dff3d7f3c` 이후 N023 화면 맞춤은 Jueony 소유 대화상자를 모두 받았다.
  - 대화상자 루프가 처음 쉴 때(`WM_ENTERIDLE`) 하위 클래스를 걸고 맞춤을 시도했다.
  - 작업 영역 안에 맞는 대화상자도 하위 클래스가 걸렸고, 영역 밖으로 걸치면 옮겨졌다.
- 시험이 쓰는 `Window::create`는 시작 창 크기 맞춤(`fit_startup_window`, `Window::start` 전용)을 거치지 않는다. 그래서 시험에 닿던 화면 맞춤은 대화상자 맞춤과 최소 추적 크기뿐이었다.
- 19·20차의 Win32 앱 바이너리 단계는 중간에 멈췄다. 이 대화상자 맞춤이 들어간 뒤 해당 창 시험들이 끝까지 돈 기록은 찾지 못했다.

**고친 것.**

- `adopt`는 작업 영역보다 큰 대화상자만 받는다(`oversized`). 맞는 대화상자에는 하위 클래스, 이동, 타이머가 없다. 계층, 위치, 메시지는 대화상자 관리자가 만든 그대로다.
- `Viewport::fit`도 맞는 대화상자를 옮기지 않는다.
- N023 시험은 그대로 통과해야 한다.
  - 실제 모니터에서 맞는 표 삽입 창은 "untouched"다(받지 않으므로 스크롤 없음).
  - 시험 작업 영역(240×150)에서는 커서 받아 스크롤하고, 초점 단추를 보인다.

**확인하지 못한 것.** 하위 클래스나 이동이 운전자를 실제로 막은 경로는 읽기만으로 증명하지 못했다. 소유 창 `WM_TIMER`를 가로채지 않았고, 대화상자를 숨기거나 부모를 바꾸지도 않았다. 고친 뒤에도 실패가 남으면, 내 쪽의 다른 후보는 다음 둘이다.

- N020의 비활성 소유 창 활성화 넘김(`modal_activation::route_owner_message`의 `WM_ACTIVATE`)
- 최소 추적 크기(`WM_GETMINMAXINFO`)

## 23차 창 시험 실패 대응: 객체 대화상자 운전자와 R12 닫기 저장 (`d75217f31`, `653710ca0`)

통합 `9980d451e`를 합친 뒤 고쳤고, 커밋 뒤 `926cf8438`도 합쳤다. 빌드·시험은 돌리지 않았다.

### 객체 속성·크기 대화상자 운전자 (`d75217f31`)

대상은 `g022_equation_properties_show_script_and_bounds_read_only_in_both_formats`, `native_equation_inspector_picks_visible_body_bounds_and_preserves_both_formats`, `native_selected_png_resize_modal_recovers_both_formats`다.

**확인한 것.** 라운드 20(`5be63f476`) 이후 대화상자 쪽은 바뀌지 않았다.

- 대화상자 생성: `story_dialog`의 `inspect_text`와 `edit_single_line`은 그대로 `DialogBoxIndirectParamW`(소유 창 = 편집 창)를 쓰고, 편집 칸 ID도 그대로 610이다. 바뀐 것은 `EDIT`의 공개 범위뿐이다.
- R12 이동: `run_file_command`, `begin_file_prompt`, 텍스트 서비스 바인딩은 줄 단위로 같은 순수 이동이다.
- 화면 맞춤: `68f426999` 이후 맞는 대화상자에는 손대지 않는다.
- 모달 루프: 소유 창 `WM_TIMER`를 가로채는 코드는 없다.
- 운전자 조회: `GW_ENABLEDPOPUP`과 610은 대화상자와 맞는다.

**진짜 원인을 가린 것.** 운전자는 `catch_unwind` 안의 확인이 하나라도 실패하면 `DELIVERED`를 거짓으로 둔다. 그래서 다음 경우가 모두 같은 4246행 문구로 보였다.

- 수식 스크립트나 경계 문구가 다르다.
- 그림 크기 초기값이 다르다.
- 대화상자를 찾지 못했다.
- 명령이 대화상자 없이 돌아왔다.

**고친 것(시험만).**

- 운전자는 편집 창이 직간접으로 소유한 보이고 켜진 최상위 창 가운데 해당 컨트롤이 있는 것을 찾는다. `GW_ENABLEDPOPUP`은 z순서 첫 팝업 하나만 돌려줘, 다른 소유 팝업이 위에 있으면 대화상자를 가린다.
- 실패하면 단언 문구에 이유를 담는다. 이유는 셋 중 하나다.
  - 대화상자 안에서 실패한 확인의 패닉 문구
  - 3초 동안 본 소유 창의 클래스와 제목
  - 대화상자 없이 돌아온 경우의 알림

다음 실행에서 이 문구가 실제 원인을 가리킨다. 제품 버그는 증명하지 못해 제품은 고치지 않았다.

### R12 닫기 저장 실패 (`653710ca0`)

**닫기 경로.** `WM_CLOSE` → `run_file_command(Close)` → `confirm_all_documents` → 저장 확인 → `save_file` → `show_file_error` 순서다. R12 이동(`914cc0595`)은 가시성만 바뀐 순수 이동이고, 경로는 그대로다.

**원인.** 시험의 응답기는 두 번째 상자를 "파일에 접근할 수 있는 권한이 없습니다."(PermissionDenied) 문구로만 찾았다. 그런데 `eb1ab46b3`(11-29) 이후 묶인 저장은 트랜잭션 이동으로 원본을 옮긴다. 삭제 공유를 막은 잠금은 이 이동을 공유 위반으로 거절할 수 있다. 공유 위반은 Rust에서 `PermissionDenied`로 분류되지 않아, `map_file_error`의 대체값인 `WriteFailed`("파일을 쓰지 못했습니다.")가 된다. 그러면 응답기가 상자를 지나치고, 15초 뒤 감시 스레드가 124로 끝낸다. 실제 문구는 실행으로 확인하지 못했다.

**고친 것(시험만).**

- 두 번째 단계는 편집 창이 소유한 보이는 "Jueony" 상자의 문구를 문구와 상관없이 기록하고 확인으로 닫는다.
  - 이미 답한 상자와 숨은 상자는 건너뛴다. 끝나 가는 저장 확인 상자를 오류로 잘못 읽지 않게 하려는 것이다.
- `WM_CLOSE`가 돌아온 뒤 기록한 문구를 확인한다. 디스크 단계 거절 셋(`PermissionDenied`, `WriteFailed`, `AtomicSaveUnavailable`)의 `file_error_message` 가운데 하나여야 한다. 셋 모두 파일과 바인딩을 그대로 둔다.
- 공용 `ModalWatchdog`를 붙였다. 20초 동안 아무도 답하지 않은 상자는 닫고 이유를 기록하며, 시험은 `fail_on_modal_hook_failure`로 그 이유를 내고 실패한다.
- 강제 종료는 감시보다 늦은 45초로 늘렸다. 메시지 펌프 자체가 멈춘 경우만 잡는다.

### 25차 진단으로 찾은 객체 모달 원인 (`aa4d5efd3`)

통합 `f93bd1e0c`를 합친 뒤 고쳤다. 빌드·시험은 돌리지 않았다.

25차(`f44063f2a`)에서 `d75217f31`의 진단 문구가 원인을 보였다. 세 시험 모두 소유 창에 "수식 변경 확인" 또는 "그림 삭제 확인" 상자만 있었고, 컨트롤 610은 없었다.

**시험이 낡았다.**

- 키보드 문맥 메뉴 시험(`1e001e1e3`, `647a264d8`, 11-29 17:44)은 항목이 하나인 메뉴로 썼다. `drive_single_item_popup(…, true, …)`는 위쪽 화살표와 Enter로 마지막 항목을 고른다.
- 같은 날 22:58–23:02에 메뉴가 늘었다. 그런데 시험은 고치지 않았다.
  - `2ed966031`, `da3225ec7`: 선택한 편집 가능 수식 메뉴에 "선택 수식 편집…"과 "선택 수식 삭제…"를 붙였다.
  - `04a2d7b6b`: 선택한 인라인 PNG 메뉴에 "선택 그림 삭제…"를 붙였다.
- 그래서 마지막 항목은 삭제가 되었고, 시험은 삭제 확인 상자로 갔다.
- 제품 쪽 연결은 맞다. 속성 항목이 첫째이고, 바꾸는 항목은 확인 상자를 거친다.

**고친 것(시험만).**

- `window_body_font` 시험 도우미에 `choose_first_popup_item`을 더했다. Home으로 첫 항목을 고르고 Enter로 실행한다.
- 수식 검사(2곳)와 PNG 크기(5곳) 시험의 선택 호출은 첫 항목을 고른다. 확인 대상은 정보 또는 크기 속성이다.
- 선택을 지운 뒤 메뉴를 고르는 두 단계도 첫 항목으로 바꿨다.
  - 이 단계는 원래 단일 항목(정보·크기) 경로의 "메뉴를 연 뒤 … 바뀌었습니다." 알림을 확인하던 것이다.
  - 선택을 지우면 `body_formatting_target`의 수식·그림 초점이 바뀌므로 그 알림이 그대로 난다.
- 한 항목 메뉴인 호출(선택하지 않은 이웃 수식, 이전 그림의 크기 메뉴)도 첫 항목을 고른다. 결과는 같다.
- 떠 있는 PNG 배치 시험의 호출은 그대로 두었다. 삭제 항목이 붙지 않는 한 항목 메뉴다.

### 26차: 메뉴 항목을 명령 ID로 고름 (`e2798944e`)

통합 `095625f1c`(b1d0f8f2e 포함)를 합친 뒤 고쳤다. 빌드·시험은 돌리지 않았다.

26차(`095625f1c`)에서는 세 시험 모두 "대화상자가 뜨기 전에 명령이 돌아왔다"로 실패했다. 이때 알림은 "수식을 선택했습니다." 또는 "그림을 선택했습니다."였다.

**알림의 출처.** 이 알림은 메뉴 동작이 아니다. 시험이 앞에서 개체를 클릭했을 때 `Preview::begin_text_drag`가 남긴 것이다.

**메뉴 순서.** 시험이 쓰는 키보드 경로(LPARAM −1)와 우클릭은 같은 목록을 만든다.

- 수식: "선택 수식 정보"가 첫째다. 편집·삭제는 선택된 편집 가능 수식일 때만 붙는다.
- PNG: "그림 크기 속성…"이 첫째다. 삭제는 선택한 인라인 PNG일 때만 붙는다.

**실패 경위.** 첫 항목은 원래 속성이었다. Home 키가 팝업 강조를 옮기지 못했고, 도우미의 `EndMenu`가 고른 것 없이 메뉴를 닫았다.

**고친 것(시험만).**

- `choose_popup_command`는 열린 `#32768` 메뉴의 HMENU를 `MN_GETHMENU`로 읽는다.
- 명령 ID가 같은 항목의 위치를 찾고, 지금 강조된 항목에서 아래쪽 화살표를 필요한 만큼 누른 뒤 Enter를 보낸다.
- 메뉴나 항목이 없으면 본 항목 ID 목록과 함께 실패한다.
- 수식 호출 3곳은 `InspectEquation`을, PNG 호출 5곳은 `ResizePicture`를 고른다.

### 27차: 다른 문서를 열어도 남던 개체 선택 (`b35ac1e0d`, 제품 수정)

통합 `c26542874`를 합친 뒤 고쳤다. 빌드·시험은 돌리지 않았다.

27차(`8e9ae2cb0`)에서 PNG 크기 시험은 통과했다. 두 수식 시험은 2763행에서 멈췄다. 새로 연 대상 문서에 붙여넣기를 보냈지만 `read_paste`가 불리지 않았다.

**원인(제품).** 붙여넣기 경로는 `run_clipboard` → `run_edit_key` → `Preview::paste`다.

- `paste`는 먼저 `has_paste_target`를 본다. 이 함수는 수식·그림·글상자·사각형 초점이 모두 없어야 참이다.
- 시험은 사용자처럼 원본에서 수식을 고르고 복사한 뒤, 같은 탭에 다른 파일을 연다.
- 파일 열기의 `show_document`는 캐럿, 선택, 셀 초점은 지웠지만 이 개체 초점은 지우지 않았다.
- 결과는 다음과 같다.
  - `selected_equation`은 버전이 사라진 초점을 무시하므로 새 문서에는 선택이 보이지 않는다.
  - 그런데 붙여넣기 판정은 원래 필드를 그대로 읽는다. 그래서 붙여넣기와 그 메뉴가 "현재 선택은 이 클립보드 명령을 지원하지 않습니다."로 막혔다.
- 이력 복원 경로는 문서를 바꿀 때 이 필드들을 이미 지운다.

**고친 것.**

- `show_document`가 `clear_pointer_object_focus`를 부른다. 이 함수를 부르는 곳은 모두 새 문서를 보이는 경로다. `restore_untitled`는 초안 글상자 초점을 그 뒤에 다시 세우므로 영향이 없다.
- G022 미리보기 시험 파일에 두 형식 단위 시험을 더했다. 수식 선택이 붙여넣기 대상을 막는 것과, 다른 파일을 열면 그 선택이 사라지는 것을 확인한다.
- 같은 창 시험 뒤쪽의 PNG 붙여넣기도 그림을 고른 채 대상 문서를 연다. 이 수정으로 같이 풀린다.

**남긴 것.** 셀 보기, 병합 셀, 서식 복사 원본처럼 이력 복원이 함께 지우는 다른 상태는 이번 실패와 관계가 증명되지 않았다. 그래서 그대로 두었다.
