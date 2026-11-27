# 60차 N015 인라인 그림 paint 증표

245ab158을 보존하고 67b18eb4 → 4436d0c3d를 적용했다. stable patch ID 8a5aa14670fcad31a430f9e935c90c33b14a9e85가 일치한다. 부모 ed367dc1은 기존 03142fae와 stable patch ID가 같아 제외했다.

현재 렌더가 해당 개정·쪽에서 완전히 그린 인라인 그림 소유자가 각각 한 번 확인된 경우에만 single/pair 저장 증표를 만든다. 프레임 무효화·실패 후 캡처는 거절되며 성공적으로 다시 그릴 때 재개한다. 수식·그림 소유 증표는 구분되며 기존 보기 저장 스키마는 유지된다. G091 Rectangle 캐럿의 별도 paint 플래그와 N016 셀 미주 읽기 분기는 유지했다. N016 후속과 공유하는 preview.rs 및 window_document_view.rs는 승인 기준에서 다시 대조한다.

격리 앱 bin, native-isolated-desktop-tests, 각각 --exact --nocapture --test-threads=1.

- window::window_tabs_test::window_table_caption_test::n015_equation_and_inline_picture_independent_owner_proofs_in_both_formats. 양형식으로 같은 화면의 수식·PNG 증표와 새 프레임 전 거절 및 성공 재그리기를 대조한다.
- window::window_tabs_test::picture_boundary_restarts_only_the_last_explicit_owner 및 window::window_tabs_test::n015_inline_picture_pair_restarts_exact_click_order_in_both_formats.
- render::target_loss_test::d2d_target_loss_recreates_the_window_target_and_repaints_the_same_document. E_FAIL에서 증표 비움, D2DERR_RECREATE_TARGET 재그리기에서 이전 목록 및 실제 픽셀 일치. 이 시험의 목록 비교 자체는 최초 목록의 비어 있지 않음을 별도 단언하지 않는다. 위 양형식 HWND 표적에서 알려진 PNG 소유자의 실제 증표를 별도로 단언한다.
- 기존 G091 window::window_tabs_test::window_table_caption_test::g091_rectangle_canvas_selection_returns_after_forced_restart. N016 window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources는 기존 fixture ENV 및 --ignored 필요.

git diff --check와 패치 지문, 정적 등록을 확인했다. Cargo·링크·Windows 실행은 검수 대기다.
