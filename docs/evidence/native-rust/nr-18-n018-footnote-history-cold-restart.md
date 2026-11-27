# NR-18 N018 각주 이력의 새 Windows 프로세스 검수

90차 교정 소스 `d6d0e10fcdec8e35a869366d6507fb0edfd92f94`를 Windows GNU 일반·격리 전체 타입 검사와 격리 앱으로 검수했다. 실제 각주 편집 대화상자를 통해 합성 HWP·HWPX의 각주를 수정·저장하고 창을 정상 종료했다. 다른 PID로 저장본을 다시 열었을 때 저장된 각주, 본문과 이웃 각주가 유지되고 이전 Undo/Redo는 비어 있었다.

새 프로세스에서 새 편집은 한 번 Undo·Redo됐으며 별도 사본 재열기는 양형식 저장본 바이트를 보존했다. 정확 표적 `window::recovery_process_test::n018_saved_footnote_history_starts_empty_after_cold_restart`와 기존 `window::recovery_process_test::n018_saved_cell_history_starts_empty_after_cold_restart`는 각각 한 건 종료 0이었다. 격리 앱에서 `--exact --include-ignored --test-threads=1 --nocapture`로 실행했다.

`build/nr26/preserved-batch90-retry/approved-hwnd`의 stdout SHA-256은 각주 `357b736c1ae8f847e289ad7ddf4e732928dad97b9a0688420b72d546bfe95092`, 표 셀 `8b849ac5dccc44d68cb87165f889f77a0527d49869ef2d728594a65e121c78c4`다. 이 통합은 시험 범위다. 강제 종료 및 외부 원본 변경 이후의 이력 범위는 별도 검수 대상으로 둔다. [표 셀 검수](nr-18-n018-cell-history-cold-restart.md)
