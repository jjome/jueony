# NR-12 G122 계산 모달 승인 순서와 취소

기준 main은 `2162ff69`다. HWP와 HWPX에서 정수, 소수 한 자리, 소수 두 자리와 천 단위 쉼표 사용 여부를 모두 조합한다. 12개 조합 각각에서 실제 Win32 모달을 열어 결과를 미리 보고 취소한다. 취소 후 버전, 셀 텍스트, Undo/Redo 이력과 원본 파일 바이트를 비교한다.

같은 모달을 다시 열면 미리보기 전에는 적용할 수 없다. 수식, 표시 형식, 미리보기 오류와 다른 수식의 미리보기는 이전 결과의 적용을 막는다. 마지막 미리보기 승인만 한 리비전을 만들며, 단일 Undo/Redo와 별도 저장·재열기 후 셀과 페이지의 표시를 확인한다. 프랑스어(프랑스) 스레드 로캘과 `=1234,46` 오류, 양형식의 오래된 셀 선택 거절도 반복 확인한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 native_table_calculation_modal_round_trip native_formula_fill_menu_opens_and_saves_both_formats win32_menu_ids_match_only_genuine_menu_commands
```

캐시 실행 파일은 `build/rhwp-wrap/table-spans-cached/win32_calculation_approval_order.exe`이며 실제 Win32 실행 로그는 `calculation-approval-order-win32.log`다. 기존 계산 모달을 사용하며 명령 ID 정의는 main 기준과 동일하다.
