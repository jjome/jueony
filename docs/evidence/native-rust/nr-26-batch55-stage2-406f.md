# 55차 2단계 정적 준비

기존 `406f87132c428d4718ece99558d386dc013e2bc5`를 보존했다. 54차 승인 제품 기준은 아직 적용하지 않았다.

| 순서 | 원본 | 적용 커밋 | 주 변경 파일군 |
| --- | --- | --- | --- |
| G038 앱 | `a3901855` | `7ee92a426` | `window_body_style.rs`의 혼합 셀 시험 |
| N006 | `8bfaa5c2` | `a4e0fc9ea` | 래퍼 `lib.rs`·`table_projection.rs`, 앱 선택 승인·편집 서비스와 시료 |
| N043 | `a8b6c2b8` | `b8c181486` | `window_protected_open_test.rs`의 게시 결과 검수 |
| N007 | `895c015b` | `9aae129ef` | 래퍼 `table_columns.rs`의 독립 probe |

충돌은 없었다. N006의 래퍼 `lib.rs`는 1단계 N016 공개 포트와 자동 병합됐으며 둘 다 등록된다. 네 stable patch ID가 원본과 같다. G038·N043·N007은 시험 변경이다. N006 제품 변경은 지원 조건을 충족하는 단일 상단 한글 캡션의 끝 한 글자 추가·삭제에 한정된다. 기존 동일 길이·이모지 및 녹음 매크로 포트를 유지한다.

## 정확 필터와 시료 순서

- G038은 1단계 래퍼의 `rhwp::nested_cell::tests::g038_export_mixed_direct_and_nested_order_fixtures`를 `--include-ignored`로 먼저 실행한다. 새 빈 `JUEONY_G038_MIXED_CELL_FIXTURES`에 정상·보호 HWP/HWPX 사본을 생성한다. 동일 환경으로 격리 앱 `window::window_body_style::tests::g038_native_mixed_direct_and_nested_style_order_hwp`, `window::window_body_style::tests::g038_native_mixed_direct_and_nested_style_order_hwpx`를 `--include-ignored`로 각각 실행한다. 기존 래퍼 혼합 소유자 양형식 대조를 유지한다.
- N006 래퍼 `--lib`의 `rhwp::table_projection::paper_boundary_tests::nested_caption_public_edit_probe`, 격리 앱 `window::window_selection_read::tests::native_n006_edits_positioned_caption_after_approval`. 저장소 합성 중첩 캡션으로 양형식의 한글 꼬리와 기존 승인·재열기·이력을 대조한다.
- N043 격리 앱 `window::window_tabs_test::window_protected_open_test::n043_save_as_rejects_same_bytes_when_published_target_identity_changes`. 별도 폐기 경로에서 게시 뒤 동일 바이트의 파일 ID 교체를 확인한다.
- N007 래퍼 `--lib`의 `rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_round_trip` · `--include-ignored`. 내부 합성 시료와 공개 거절 대조를 사용한다.

각 필터는 `--exact --test-threads=1 --nocapture`로 실행한다. 격리 앱은 `native-isolated-desktop-tests`를 켠다.

보류한 N018 `3fdf4c13`은 54차 `recovery_process_test.rs` 승인 후 격리·프로세스 경계를 재대조하고, N032 `cb90d1c3`은 54차 활동 기록/후보 시험 및 제품 경계 승인 후 적용을 검토한다. N016 앱 연결은 이 ref에 없다. 등록과 `git diff --check`만 확인했다. Cargo, 링크, 실행은 하지 않았다.
