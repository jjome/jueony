# 59차 조기 승인 기준 통합

6c441c350 기준에 5defcf28c..310c9b9e의 6건을 순서대로 재적용하고 G113 5fdf114e → aa41519b 및 6ceff3b6 → 1bd21b3f를 추가했다. 8쌍 stable patch ID가 일치하고 수동 충돌은 없었다. 310c9b9e를 보존했다.

공유 view_preferences.rs, preview.rs, window_document_view.rs를 대조했다. N015 v10 수식 선택과 기존 v9 읽기·fallback은 그대로이며 N016은 별도 scoped 파일에만 기록한다. 수식 보기 저장 분기와 셀 미주 확인·복원 분기를 각각 유지한다. 58차 N007 진단은 이 기준에 합류하지 않아 재적용하지 않았다. 59차 N007/G114는 단독 비무시 래퍼 시험이며 N012와 함께 기존 단계2 exact를 사용한다.

G113 격리 앱 bin jueony-editor-native, native-isolated-desktop-tests에서 각각 --exact --test-threads=1 --nocapture로 실행한다.

- window::window_body_font::tests::g113_representative_menu_adds_verified_hwp_hangul_run
- window::window_body_font::tests::g113_representative_menu_adds_verified_hwpx_hangul_slot
- 기존 대조 window::window_body_font::tests::g113_representative_menu_adds_verified_hwp_latin_run 및 window::window_body_font::tests::g113_representative_menu_only_adds_one_verified_hwpx_slot

보정은 Redo 뒤 같은 문단에서 실제 VK_RIGHT 경로로 이동시켜 삽입 전 논리 UTF-8 끝 및 anchor 없음부터 단언한다. 원래 이어쓰기 기대값, 보호·셀·원본·라틴 대조와 재열기 및 Undo/Redo 단언은 유지한다. 래퍼 exact는 rhwp::body_fonts::hwp::g113_hwp_hangul_context_rejects_non_composed_letters, rhwp::body_fonts::hwp_proof::g113_hwp_single_hangul_run_font_roundtrip_and_checkpoint_undo 및 rhwp::body_fonts::hwp_proof::g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo다.

N016 세 앱 표적과 시료 순서는 nr-26-batch59-preflight-5def.md를 따른다. N015 대조는 window::window_tabs_test::window_table_caption_test::n015_direct_equation_view_reopens_exact_painted_owner_in_both_formats 및 window::window_tabs_test::n015_inline_picture_pair_restarts_exact_click_order_in_both_formats다. Git diff --check 및 등록·지문을 확인했다. Cargo·링크·실행은 대기다.
