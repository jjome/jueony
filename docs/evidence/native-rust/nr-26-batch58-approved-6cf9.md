# 58차 57차 승인 기준 재적용

기준 6cf9c673b. 기존 58차 b649d238을 보존하고 8ffb019a2..b649d238의 12건만 순서대로 재적용했다. G113 → N007 선행·형식별·HWP 헤더 진단 → N022·G091 TSF 문서 → G091 typed 시험 → N010 순서와 각 근거를 유지한다. N044 d9041b8e의 동등 승인본 e80ef32c1가 기준에 있어 재적용하지 않았으며 후속 093397bf만 a50eed824로 적용했다. 13쌍의 stable patch ID가 일치했고 후속 지문은 3d86708abd203231fe382adab649f224fdc2f51a다. 수동 충돌 해소는 없었다.

공유 앱 window.rs의 N019 본문 미주 경계와 N010 안내, 래퍼 lib.rs의 N016 typed 읽기 내보내기와 N010 공개 계약을 대조했다. N043은 파일 저장 최종 probe이고 N044는 복구 목록의 표시 행 증표를 검사한다. 각 저장·복구 소유 경로와 시험 등록을 유지한다. 복구 공유 파일은 recovery_store.rs, recovery.rs, recovery_manager.rs, recovery_process_test.rs와 기존 조건부 폐기 근거 문서다. 57차 결과 문서는 추후 승인 기준에 포함된다.

격리 앱 native-isolated-desktop-tests를 켜고 다음을 각각 --exact --nocapture --test-threads=1로 실행한다.

- window::recovery_process_test::n044_stale_discard_preserves_the_new_checkpoint_in_both_formats. HWP/HWPX에서 표시 후 모달 전 갱신과 모달 중 갱신을 각각 시도한다. 만료, 같은 행 재선택·직접 명령 거절, 새로고침 후 재승인·정상 폐기, 이웃·원본·활성 탭 보존을 확인한다.
- window::recovery_process_test::recovery_menu_discards_only_v3_target_with_unusable_companion. 기존 정상 폐기와 손상된 보조 파일 대조.
- window::recovery_process_test::failed_discard_keeps_both_open_tabs_and_undo_history. 기존 실패 뒤 활성 탭과 Undo 보존 대조.
- window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources는 기존 양형식 시료 및 --ignored 필요. N019는 window::window_footnote_test::n019_endnote_edit_menu_follows_visible_owner_tab_and_protection, N043은 window::window_tabs_test::window_protected_open_test::n043_bound_save_rejects_same_bytes_at_final_source_probe.

앞선 58차 정확 목록과 실행 조건은 58차 단계별 준비 문서를 따른다. git diff --check, 적용 지문 및 소스 등록을 확인했다. Cargo·링크·Windows 실행은 하지 않았다.
