# 59차 N016 정적 준비

승인 기준 5defcf28c에서 818ad99f → 27f371c83, b347647d → e7aa7ec2d 순으로 적용했다. stable patch ID는 각각 a07775beb973d83b1bf7f85f1312109a72535393, 033c87521d64b68fcdf593bea5d336b17aec00c2로 원본과 일치한다.

전역 보기 설정 v9와 이전 버전 읽기 규칙을 유지한다. 58차 N015 v10 수식 후보와 공유하는 파일은 view_preferences.rs, preview.rs, window_document_view.rs다. 58차 승인 뒤 v10 수식 보기의 스키마·fallback과 N016 별도 모듈 등록 및 저장 경로를 재대조한다. N016은 기존 scoped schema 1의 cell-endnote-selection.json에 업무, 정규 경로, 저장 바이트, 검증된 파일 세대, typed 셀 미주 소유자와 문단, 원문 지문, UTF-8 방향 범위를 결속한다. 현재 저장된 한 쪽 문서와 다시 확인된 같은 소유자에만 복원하며, 확인 뒤에도 탭·개정·쪽·업무·파일 세대를 재확인한다.

## 실행 순서

1. 앱 --test native_view_source_generation에서 --exact n016_verified_file_generation_survives_process_restart. 내장 HWP/HWPX로 실제 파일 ID와 SHA 기반 세대의 재시작 및 동일 바이트 교체 거절을 확인한다.
2. 비어 있는 폐기 경로를 JUEONY_N016_CELL_ENDNOTE_FIXTURES로 지정하고 래퍼 --test cell_endnote_owner의 --exact n016_page_items_bind_rendered_endnote_only_to_its_exact_cell를 실행해 양형식과 좌표 JSON을 생성한다.
3. 같은 ENV로 앱 --test native_cell_endnote_selection의 --ignored --exact n016_cell_endnote_selection_restarts_with_exact_file_generation. 별도 프로세스에서 역범위, 접힌 캐럿, 동일값 이웃과 같은 바이트 다른 파일 거절을 검사한다.
4. 같은 ENV로 격리 앱 --bin jueony-editor-native, native-isolated-desktop-tests의 --ignored --exact window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources. 같은 소유자의 실제 EDIT 재열기, 범위·취소, 업무·원본 보호를 확인한다. 각 실행에 --test-threads=1 --nocapture를 사용한다.

Git diff --check, 지문과 스키마·시험 등록을 정적으로 확인했다. Cargo·링크·실행은 검수 대기다.
