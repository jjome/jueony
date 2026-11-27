# 56차 독립 정적 준비

기준 `1e529ba12bd381f0322d1accbd5aac018b185f8f`. 55차 `48f560c12` 및 #17 ref를 보존했다. 여섯 패치는 충돌 없이 적용됐으며 원본과 stable patch ID가 일치한다.

| 순서 | 원본 → 적용 | 범위 |
| --- | --- | --- |
| 1 | `eb2cede9` → `861251e2c` | N044 HWP 재시작 시험 |
| 2 | `1b60c819` → `7c8949203` | R10 공급자 진입 전 모델 동의 검사와 시험 |
| 3 | `184e25ae` → `7d67e1d1b` | G113 HWP 한글 원시 시험 |
| 4 | `d360a18e` → `7df4d15f8` | R14 v1 탭 복원 거절 시험 |
| 5 | `55b00653` → `132da80a7` | N010 엄격한 한국어 날짜와 양형식 시험 |
| 6 | `8798630b` → `c706f24d6` | G038 직속 Rectangle 스타일 순서 래퍼 및 시험 |

55차와 공유하는 파일은 `recovery_process_test.rs`, `window.rs`, `domain/services/editing.rs`, 래퍼 `lib.rs`와 `objects.rs`다. 55차 승인 뒤 N044의 HWP/HWPX 형식 배열·역할과 기존 G035/N018 부모·자식을 다시 대조한다. G038은 `paragraph_alignment.rs`의 매핑과 `objects.rs`의 직접 Rectangle에 한정된다. 55차 G038 혼합 셀 및 `window_body_style.rs` 등록은 보존하되 새 Rectangle 앱 후보는 제외한다. 기존 G113 라틴 제품과 N044 HWPX 시험을 재적용하지 않았다. HWP N044는 별도 이름으로 등록하고, G113 한글은 기존 라틴 시험과 별도 이름을 쓴다.

## 고정 정확 필터

각 필터는 Windows GNU 오프라인 고정 엔진에서 `--exact --test-threads=1 --nocapture`를 사용한다.

- N044 격리 앱 `window::recovery_process_test::n044_hwp_published_unverified_save_reopens_without_retry_after_crash`와 HWPX 대조 `window::recovery_process_test::n044_published_unverified_save_reopens_without_retry_after_crash` · `--ignored`. 기존 개인 데스크톱과 폐기 TEMP·합성 형식 파일.
- R10 앱 `model_job::tests::r10_generation_rejects_foreign_consent_before_entering_provider_port`, 대조 `model_job::tests::generation_runs_off_the_window_thread_with_only_the_approved_prompt` · 합성 포트, 네트워크 없음.
- G113 래퍼 `--lib` · `rhwp::body_fonts::hwp_proof::g113_hwp_single_hangul_run_font_roundtrip_and_checkpoint_undo`, 라틴 대조 `rhwp::body_fonts::hwp_proof::g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo`. 한글 제품을 추가하지 않는다.
- R14 `--test native_workspace_import` · `mixed_legacy_imports_preserve_workspace_and_document_selection_after_restart`. 폐기 데이터만 사용한다.
- N010 래퍼 `--test table_dates` · `date_series_cross_leap_day_month_end_and_year_boundaries`, `invalid_date_and_out_of_range_series_are_rejected`. 래퍼 `--lib` · `rhwp::table_dates::korean_date_fill_rejects_a_protected_last_cell_in_both_formats`. 앱 `--lib` · `editing::n010_date_fill_retains_seed_separator_in_both_formats`.
- N010 격리 앱·합성 루프백 · `window::window_model_agent_test::window_agent_bookmark_test::month_fill_winhttp_test::native_openai_n010_month_fill_menu_uses_a_local_plan`, `window::window_model_agent_test::window_agent_bookmark_test::month_fill_winhttp_test::native_openai_n010_date_interval_fill_uses_a_local_plan` · `--include-ignored`.
- G038 래퍼 `--lib` · `rhwp::objects::tests::g038_direct_rectangle_style_order_hwp`, `rhwp::objects::tests::g038_direct_rectangle_style_order_hwpx`. 내부 합성 시료이며 외부 경로 환경변수가 필요 없다.

격리 앱에는 `native-isolated-desktop-tests`, 합성 WinHTTP에는 `model-loopback-tests`도 켠다. `git diff --check`, patch ID·파일 교집합·등록만 확인했다. Cargo, 링크와 실행은 하지 않았다.
