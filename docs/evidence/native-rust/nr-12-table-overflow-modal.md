# NR-12 G122·N010 표 밖 참조 오류가 있는 계산 모달

main `837175fd`와 작업 브랜치의 기존 계산 모달을 사용한다. HWP와 HWPX 각각에서 2행 3열 표를 열고 C1의 수동 계산에 `=SUM(A1:A3)`을 입력한다. A3는 표 밖이다. 고정 엔진의 수동 계산기는 해당 참조를 빈 셀처럼 읽을 수 있으므로, 래퍼가 범위 열거에 앞서 참조 좌표를 확인한다.

C1:C2의 수식 채우기에는 `=A2`를 입력한다. 첫 결과의 참조는 유효하지만 마지막 셀에서 상대 참조가 A3로 이동한다. 두 메뉴 모두 미리보기 오류를 표시한다. 적용을 눌러도 모달이 열려 있고 부모 창이 비활성 상태인지 확인한 뒤 취소한다. 버전, Undo 이력과 원본 바이트를 비교한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 native_table_overflow_keeps_calculation_and_formula_dialogs_open native_table_calculation_modal_round_trip native_formula_fill_menu_opens_and_saves_both_formats
```

캐시 실행 파일 `build/rhwp-wrap/table-spans-cached/win32_table_overflow.exe`로 실제 Win32 시험 3건이 통과했다. 양형식의 범위 오류 모달, 정상 수식 채우기 메뉴, 계산 표시의 저장·재열기 회귀를 실행했다. 로그는 같은 디렉터리의 `table-overflow-win32.log`다. 정수·날짜·메뉴 ID 회귀 5건은 `win32_table_overflow.log`에 있다. 전체 Cargo 시험은 실행하지 않았다.
