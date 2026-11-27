# 55차 정적 통합 준비

임시 기준 `fd65a4be59d003e8a8a36ece31a88c4ceb5ee377`에는 53차 통과 기록이 있다. 54차 승인 기준은 미확정이다.

| 순서 | 원본 | 준비 커밋 |
| --- | --- | --- |
| B079 | `b1c4c622`, `3f275485` | `210774d77`, `9a198cb1b` |
| N016 | `7124207a`, `9f70c5a3` | `838286985`, `3e6b6ec43` |
| N009 | `027fbf51` | `59d3dcccb` |
| N029 | `7ac43574` | `9c1fdc2b1` |
| G038 | `2253fde6` | `3e2f1131c` |

N016의 owner 시험 선행 `433b24441`은 기준에 이미 있어 중복 적용하지 않았다. 여섯 패치의 stable patch ID가 원본과 같다. B079 첫 커밋만 `objects.rs`에서 충돌해 지문이 다르다. 기존 직접 편집 진단, 기존 ignored 모델 실험, 신규 제품 포트의 성공 표적을 세 분기로 구분했다. 기존 모델 실험의 잠금·원본·레이아웃 단언과 새 제품 단언을 모두 유지했다. 제품 충돌은 없었다.

54차 G091 후보와 일치하는 파일은 `preview.rs`, `window.rs`, `window_table_caption_test.rs`, 래퍼 `lib.rs`, `rhwp.rs`, `objects.rs`다. 승인 54차에서 Rectangle 입력·렌더 증표, 캡션 메뉴 및 두 기능의 시험을 각각 재대조한 뒤 위 순서로 적용한다. 미도착 G038 앱 메뉴와 N016 앱 연결은 제외했다.

## 정확 필터와 시료

각 필터를 `--exact --test-threads=1 --nocapture`로 실행한다.

- B079 격리 앱 `window::window_tabs_test::window_table_caption_test::b079_first_table_caption_menu_appends_one_verified_digit`, 대조 `window::window_tabs_test::window_table_caption_test::b079_first_table_caption_menu_edits_only_the_first_paragraph`. 래퍼 `--lib`의 `rhwp::objects::tests::b079_staged_first_caption_digit_append_preserves_saved_neighbor`와 직접 대조 `rhwp::objects::tests::b079_first_table_caption_tail_preservation_probe`. 기존 모델 실험 `rhwp::objects::tests::b079_staged_first_caption_tail_keeps_saved_second_line`는 `--include-ignored`. 시료는 저장소 `object-stories.hwpx`에서 생성한다.
- N016 래퍼 `--test cell_endnote_owner`의 `n016_page_items_bind_rendered_endnote_only_to_its_exact_cell`과 대조 `n016_direct_cell_endnote_roundtrip_lacks_public_render_owner`. 합성 HWP/HWPX의 읽기 전용 주소 확인이다.
- N009 앱 패키지 Windows `--lib`의 `jueony::n009_formula_read_test::n009_hwp_same_width_refuses_refresh_with_or_without_a_current_file_binding`.
- N029 격리 앱 `window::window_history_summary::tests::saved_cell_vertical_alignment_is_shared_by_comparison_and_named_history`, 대조 `window::window_history_summary::tests::saved_cell_alignment_is_reported_only_for_a_matching_flat_table`.
- G038 래퍼 `--lib`의 `rhwp::nested_cell::tests::g038_mixed_direct_and_nested_style_order_hwp`, `rhwp::nested_cell::tests::g038_mixed_direct_and_nested_style_order_hwpx`. 시료 생성기 `rhwp::nested_cell::tests::g038_export_mixed_direct_and_nested_order_fixtures`는 `--include-ignored` 및 새 빈 `JUEONY_G038_MIXED_CELL_FIXTURES` 폴더가 필요하다. 앱 메뉴는 아직 이 범위에 없다.

격리 앱은 `native-isolated-desktop-tests`를 켠다. `git diff --check`, 소스 등록 및 patch ID만 확인했다. Cargo, 링크 및 실행은 하지 않았다.
