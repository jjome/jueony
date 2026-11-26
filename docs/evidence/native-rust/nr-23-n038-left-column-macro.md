# NR-23/N038 왼쪽 빈 열 업무 매크로

기준 `9a43f6d25`. 직접 편집 메뉴에는 왼쪽 빈 열 삽입이 있으며, 기존 업무 매크로는 오른쪽 삽입과 빈 열 삭제를 지원했다. 업무 목록에 **왼쪽 열 기록**을 추가하고 기존 **빈 열 기록 실행**에서 저장 명령에 따라 방향을 결정한다. 오른쪽과 삭제 기록의 스키마 16·17, 직렬화 필드 및 AI 명령 허용 범위를 유지한다. 새 로컬 왼쪽 기록은 스키마 30을 사용한다.

기존 단순 표 선택과 동형식 사본 preflight를 재사용한다. 실제 셀 주소와 인코딩 지문을 비교하고, 검토에 왼쪽 삽입 위치와 결과 격자를 표시한다. 승인 뒤 탭·업무·정의·편집 버전·원본·보호를 다시 검사한다. 게시 실패는 기존 원자 편집으로 복원한다. 삽입 뒤 선택한 원래 셀은 오른쪽으로 한 칸 이동하며 캐럿 위치를 보존한다.

## 표적과 결과

- 파일 표적 `cargo test --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --test manual_simple_table_column -- --exact left_column_recording_replays_and_preserves_legacy_shape --nocapture`. HWP/HWPX 별도 동형식 파일의 원본 보존, 잘못된 셀 거절, 게시 실패 원복, 스키마 및 방향 격리, 재열기와 한 번 Undo를 확인하도록 준비했다. 기존 오른쪽 필터는 `column_publication_rollback_preserves_grid_text_and_undo`다.
- HWND 필터 `--exact window::window_form_copy_test::native_left_column_macro_records_replays_and_undoes --include-ignored --test-threads=1 --nocapture`. 기존 오른쪽과 같은 검수 흐름에서 양형식 취소, 동일 바이트 원본 교체 거절, 승인 재생과 재열기를 검사한다.
- 소스 검사와 `git diff --check`는 통과했다. 소스 검사는 기존 직렬화 필드, 스키마 16·17·30 태그, 기존 AI 목록, 로컬 버튼 672 등록을 대조했다. 로그는 작업트리의 `build/n038-left-column/source-check.log`에 있다.
- #17의 18차 검수 링크와 GUI가 진행 중이어서 새 Rust 빌드, 파일 표적 실행 및 HWND 실행은 시작하지 않았다.
