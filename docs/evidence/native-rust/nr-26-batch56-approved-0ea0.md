# 56차 55차 승인 기준 재적용

기준 0ea09044d5acce48c73282fecee77f1c9cc77339. 1e529ba12..1205ee33을 기존 순서로 재적용하고 N016 5bb6874b의 시험과 문서만 마지막에 적용했다. 이전 1205ee335314e7b503b5e162c04b2e6fd384c600 ref는 보존했다.

| 순서 | 이전 → 적용 |
| --- | --- |
| N044 | 861251e2 → dc02e3c4 |
| R10 | 7c894920 → 0ce87754 |
| G113 | 7d67e1d1 → 358298cb |
| R14 | 7df4d15f → 9c7bcb0e |
| N010 | 132da80a → f853d4cd |
| G038 래퍼 및 준비 문서 | c706f24d → c68ac1a6, 9f9716ee → ca54258d |
| G038 앱 및 생성기 | 27ba14a0 → ea8d810c, 마지막 커밋에서 열거형 통합 |
| G088, N016 문서 및 stage2 문서 | 12db0d3d → 4fd3e928, 7d4a309a → 0adae737, da857c2e → eca93416 |
| G091 및 stage3 문서 | 446ec09f → b6342f07, 641013bb → eb2c7650 |
| N007 선행 시험·진단·문서 | 79468c25 → 4f6f4037, e5b71c9a → 6f175360, 1205ee33 → 578c6852 |
| N016 동일 바이트 교체 시험·문서 | 5bb6874b → 94f4c605 |

17개 재적용 쌍 중 G038 앱을 제외한 16개는 stable patch ID가 같다. G038 앱의 기존 ID 1cca6009c1b50f527ff50173c58b02fc18a4e65c는 혼합 셀 시험과의 충돌 해소로 ea8d810c에서 06366d74e7d1a596dcf1bd6c187da88592353955가 됐다. 마지막 커밋에서는 중복 열거형을 제거해 MixedCells와 Rectangle을 한 열거형에 유지한다. 기존 혼합 셀과 Rectangle의 각 양형식 시험·ENV·파일 이름·보호 분기, 혼합 셀의 nested_pair 분류를 모두 보존했다. 래퍼는 기존 중첩/혼합 매핑 성공 경로를 유지하고 UnsupportedContent일 때만 직속 Rectangle을 시도한다.

N044 실행기에서 일반 복구는 양형식, 게시 후 검증 실패는 HWPX와 HWP 각각의 독립 등록이다. G035 동명·병합 및 N018 교체 복구 역할은 승인 기준에 유지했다. window.rs의 56차 변경은 G091 문자의 허용 집합과 N010 날짜 분기에 한정된다. B079 메뉴/캡션 시험과 N016 읽기 모드, G091 포커스 및 다시 그리기 가드를 유지했다. N016 46643f79 viewport 기능은 승인 기준의 시험에 이미 있으며 같은 바이트 교체 시나리오만 추가했다. N006·N032 실패 교정 및 55차의 원래 N007 단독 probe는 제외했다. N007 Rust 변경은 시험 모듈에만 있고 선행 코드를 거쳐 양형식 ignored 진단으로 귀결한다.

## 정확 표적

옵션·나머지 필터는 같은 ref의 nr-26-batch56-preflight-1e52.md, nr-26-batch56-stage2-9f97.md, nr-26-batch56-stage3-da85.md, nr-26-batch56-n007-diagnostic-6410.md를 따른다. 이 문서들이 가리키는 이전 ref는 보존용이다.

- N016 격리 HWND window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources. 기존 양형식 미주 시료로 viewport 클릭과 같은 바이트 파일 교체를 대조한다.
- B079 격리 HWND window::window_tabs_test::window_table_caption_test::b079_first_table_caption_menu_edits_only_the_first_paragraph 및 window::window_tabs_test::window_table_caption_test::b079_first_table_caption_menu_appends_one_verified_digit.
- G038 혼합 셀 래퍼 생성기 rhwp::nested_cell::tests::g038_export_mixed_direct_and_nested_order_fixtures. JUEONY_G038_MIXED_CELL_FIXTURES와 Rectangle용 JUEONY_G038_RECTANGLE_FIXTURES를 각각 다른 빈 경로로 지정한다. 격리 HWND window::window_body_style::tests::g038_native_mixed_direct_and_nested_style_order_hwp 및 window::window_body_style::tests::g038_native_mixed_direct_and_nested_style_order_hwpx를 각각 실행한다. 래퍼 대조 rhwp::nested_cell::tests::g038_mixed_direct_and_nested_style_order_hwp 및 rhwp::nested_cell::tests::g038_mixed_direct_and_nested_style_order_hwpx.
- N007 진단 rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_hwp 및 rhwp::table_columns::tests::n007_disjoint_column_in_a_vertical_merge_hwpx는 각각 --ignored --exact --nocapture로 실행한다. 통과 또는 지원 여부는 미확정이다.

Git diff --check, stable patch ID, 공유 파일 diff 및 시험 등록을 확인했다. Cargo, 링크 및 Windows 실행은 하지 않았다.
