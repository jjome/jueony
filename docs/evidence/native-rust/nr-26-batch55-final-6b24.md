# 55차 최종 정적 준비

54차 승인 기준 `6b24c9fda`에서 `fd65a4be5..8a82d45a`의 55차 제품·시험·준비 문서 15건을 순서대로 다시 적용했다. 기존 `8a82d45a`는 보존했다. 승인된 G091 및 G113은 기준의 커밋을 그대로 사용한다.

N016의 `window.rs` 충돌은 창 상태와 초기값에 Rectangle 캐럿/paint 영수증 및 N016 읽기 요청을 모두 남겨 해결했다. 현재 WM_LBUTTONDOWN은 Rectangle 모드를 먼저 닫고, 명시적으로 켠 N016 요청만 클릭을 소비한다. 나머지는 기존 포인터 경로로 간다. G091 F2/재그리기/WM_CHAR, B079 메뉴 1861 및 N016 메뉴 1862를 소스로 대조했다. N016의 존재하지 않는 `WindowState.profile` 접근은 `view_profile`로 정정했다(`f6bc62aed`). 실제 동작은 통합 실행에서 확인한다.

| 추가 순서 | 원본 | 적용 |
| --- | --- | --- |
| N018 | `3fdf4c13` | `2ce43d1d8` |
| N032 | `cb90d1c3` | `5adcd0057` |
| N011 | `fe38e7a0` | `d42544adb` |
| G035 | `d5046d5e` | `6698eef83` |

N032는 기존 busy 시험·중복 완료·연결 0·원본 단언을 보존하고 적용/기록 실패·취소 안내의 후기 단언을 합쳤다. 기존 검증 문서는 유지하고 후기 안내와 저장소 대조를 덧붙였다. N011과 G038은 `window_body_style.rs`에 각각 별도 구간으로 남고, G113 글꼴 파일군은 새 diff에서 변경되지 않는다. N018과 G035는 승인된 복구 역할·폐기 프로필·자식 실행 경계를 재사용한다.

## 실행 순서와 추가 정확 필터

기존 [1단계](nr-26-batch55-preflight-fd65.md), [2단계](nr-26-batch55-stage2-406f.md), [3단계](nr-26-batch55-stage3-4d2d.md)의 정확 필터를 유지한다. N016과 G038은 각각 독립 빈 환경 디렉터리에 래퍼 시료를 먼저 만들고 같은 환경을 격리 앱에 전달한다. N032는 모델 루프백 시험 기능을 추가하고 합성 localhost만 사용한다. 각 부모 표적을 별도 프로세스에서 실행한다.

- N018 `window::recovery_process_test::saved_history_restart_starts_empty_in_both_formats`, `agent_review::tests::n018_old_approval_cannot_apply_to_reopened_or_restored_document`.
- N032 `window::window_model_agent_test::window_agent_candidates_test::wire_test::native_agent_candidate_record_busy_does_not_replay_applied_edit`, 대조 `window::window_model_agent_test::window_agent_candidates_test::wire_test::native_agent_candidate_activity_save_dialog`, 읽기 대조 `window::window_model_agent_test::n032_model_replan_test::n032_regular_menu_reads_and_replans_without_document_edits` · `--include-ignored`.
- N011 `window::window_body_style::tests::native_style_export_save_dialog_and_import_roundtrip`.
- G035 `window::recovery_process_test::recovery_merged_table_test::g035_merged_table_recovers_after_forced_exit` · `--ignored`.
- 공유 입력 대조 `window::window_tabs_test::window_table_caption_test::g091_drawn_rectangle_story_run_utf16_caret_roundtrip`, `window::window_tabs_test::native_page_break_updates_caret_and_round_trips_both_formats`.

54차 결과 문서는 이 소스 ref에 별도 결합하지 않았다. `git diff --check` 및 소스 등록만 확인했다. Cargo, 링크, 실행은 하지 않았다.
