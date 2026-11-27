# N016 네이티브 수락 범위 대조

기준 `9f345a7db7af593992f5539130c0ee1b42105fc1`. 체크리스트는 본문 미주, 셀 미주의 소유와 원본 바이트, 본문 및 깊이 1~8 누름틀의 전체·부분 방향 선택을 요구한다. Chrome·WASM의 실행 기록과 Win32의 제품 결과를 구분했다.

| 범위 | 실제 근거와 표적 | 현재 코드의 경계 |
| --- | --- | --- |
| 본문 직속 미주 | 21차 `window::window_footnote_test::endnote_view_win32_preserves_and_isolates_note_selection_after_restart` 통과. 같은 문단에 있는 두 미주의 별도 모델 시험 `view_preferences::footnote_view::tests::same_paragraph_endnotes_restore_only_the_saved_marker_and_page`는 20차 양형식 통과. | 단일 평문 문단, 표시 쪽과 마커 주소를 대조한다. 여러 문단·쪽이나 혼합 각주/미주는 이 근거에 포함되지 않는다. |
| 직접 셀 미주 | 57차 `--test cell_endnote_owner`의 `n016_page_items_bind_rendered_endnote_only_to_its_exact_cell` 및 `window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources` 통과. 58차 읽기/동명 교체 대조 통과. 59차 `n016_verified_file_generation_survives_process_restart`, `n016_cell_endnote_selection_restarts_with_exact_file_generation` 각각 통과, 동일 기원의 8개 입력 지문 유지. | scoped schema 1은 단일 직접 셀, 평문 미주 주소, UTF-8 방향 범위와 검증된 물리 파일 세대를 묶는다. 중첩 셀 미주·여러 줄 범위·쓰기 지원을 이 포트에서 추론할 수 없다. |
| 본문 누름틀 | `window::window_input_field_test::native_input_field_selection_survives_restart_in_both_formats` 양형식 실제 HWND 통과 기록은 `nr-18-n016-d31badc1-field-owner.md`에 있다. 보조 평면 문자의 역선택·빈 값 및 주소 거절을 확인했다. | 제한된 단일 본문 필드의 복원 양성이 있다. |
| 깊이 1 직접 셀 누름틀 | `window::window_input_field_test::cell_input_field_test::native_root_cell_input_field_view_reopens_in_both_formats` 양형식 HWND 통과는 `nr-18-n016-02234108-cell-field-reopen.md`에 있다. 같은 값의 이웃 격리는 `--test native_cell_input_field_read`의 `root_cell_input_field_keeps_block_view_boundary_across_processes`에서 양형식 통과했다. | `CellInputFieldAddress`는 루트 `CellParagraph`를 쓴다. 단일 비병합 셀의 평문 값, 읽기 모달, 정확 UTF-8 소유를 전제로 한다. 겹침은 같은 점에 있는 셀 프레임 수로 거절한다. 이 긍정은 깊이 1로 한정된다. |
| 깊이 2–8 누름틀 | `window::window_input_field_test::cell_input_field_test::native_deep_input_field_boundary_survives_restart`는 깊이 2 일반 셀 블록 및 본문 필드/미주 복원과 중첩 필드 보호를 확인했다. 캡션은 `native_caption_input_field_boundary_survives_restart`로 별도 거절 근거가 있다. | `view_cell_input_field`는 `hit.owners`가 비어 있지 않으면 즉시 거절한다. 일반 셀 보기의 `CellTablePath`가 받는 최대 8개 소유 단계는 누름틀 포트에서 사용하지 않는다. 깊이 2–8 양성은 미구현이며 깊이별 Win32 거절 행렬도 이번 대조에서 확인되지 않았다. |

직접 셀 누름틀의 좁은 보호 누락을 보완했다. 기존 루트 조회는 셀 좌표·병합 여부를 검증하지만 `table.common.locked`와 `cell.cell_protect()`를 확인하지 않았다. 클릭 후보와 주소 재검증이 공통으로 사용하는 `cell_input_field_in`에서 두 조건을 거절하도록 했다. 일반 셀 보기와 본문·셀 미주 포트에는 변경이 없다. `rhwp::cell_view::tests::n016_protected_root_cell_field_has_no_selection_source_after_reopen`는 양형식에서 보호값과 실제 ClickHere가 저장된 상태로 재열리고 조회가 거절되는지 및 파일 직렬화 불변을 검사한다.

57–59차 원시 실행 위치는 각 `nr-26-batch57-windows.md`, `nr-26-batch58-windows.md`, `nr-26-batch59-windows.md`에 기록돼 있다. 이 후속은 정적 대조와 `git diff --cached --check`만 실행했다. 전체 N016 완료를 권고하려면 깊이 2–8 누름틀의 실제 경로와 양형식 선택 복원, 잠긴 바깥 표를 포함한 별도 대조가 필요하다.
