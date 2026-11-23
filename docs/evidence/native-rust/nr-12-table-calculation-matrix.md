# NR-12 G122 계산 표시 형식 통합

main `24905af8`을 포함한 작업 브랜치 병합 `d9c871a2`에서 검증한다. HWP와 HWPX 각각의 표 계산 모달에서 프랑스어(프랑스) Windows 스레드 로캘을 사용한다.

| 계산식 `=1234.46` | 쉼표 해제 | 천 단위 쉼표 |
| --- | --- | --- |
| 정수 | `1234` | `1,234` |
| 소수 한 자리 | `1234.5` | `1,234.5` |
| 소수 두 자리 | `1234.46` | `1,234.46` |

각 조합에서 미리보기 문자열, 단일 Undo/Redo, 별도 저장·재열기 후 셀 문자열과 페이지 표시를 확인한다. 첫 시험에서 고정 엔진이 `=1234,46`의 앞부분만 계산했다. 래퍼가 최상위 쉼표를 오류로 처리하도록 보완했고 `=SUM(A1,1)`의 인자 구분은 유지한다. 오류 전에 유효한 미리보기가 있었더라도 식을 되돌린 뒤 다시 미리보기 전에는 적용되지 않는다. 표시 형식 변경과 오래된 셀 선택도 적용을 거절한다. 오래된 선택 거절 후 버전과 Undo 이력을 확인한다. 각 시험에서 원본 파일 바이트와 스레드 로캘이 유지되는지 확인한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 native_table_calculation_modal_round_trip native_formula_fill_menu_opens_and_saves_both_formats hidden_win32_equal_columns_menu_round_trips_both_formats inherited_story_edits_restore_win32_body_focus_in_both_formats win32_menu_ids_match_only_genuine_menu_commands
```

캐시 실행 파일은 `build/rhwp-wrap/table-spans-cached/win32_calculation_matrix_checked.exe`다. 격리 Win32 로그는 같은 디렉터리의 `calculation-matrix-checked-win32.log`, 정수·날짜·메뉴 ID 회귀 로그는 `win32_calculation_matrix_checked.log`다. `git diff --exit-code 24905af8 -- apps/editor-native/src/document_menu.rs`로 명령 ID 정의가 main과 일치함을 확인했다. `window.rs`와 기준의 차이는 기존 분할 표 시험 모듈 등록이다.
