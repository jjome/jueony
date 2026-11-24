# NR-12 G122 표 계산 표시 형식

표 계산 모달에서 정수, 소수 한 자리, 소수 두 자리와 천 단위 쉼표를 선택할 수 있다. 기본은 소수 두 자리와 쉼표 해제다. 승인에는 수식과 표시 형식이 함께 묶인다. 미리보기 뒤 둘 중 하나를 바꾸고 적용을 누르면 다시 미리 보도록 안내한다.

Windows 격리 시험은 프랑스어(프랑스) 스레드 로캘에서 HWP와 HWPX를 각각 연다. 기본 출력 `3.00`, 정수 `1234`, 소수 한 자리와 쉼표 `1,234.5`를 미리 보고 저장·재열기 후 비교한다. 계산 적용은 한 리비전을 만들고 단일 Undo로 기존 텍스트를 복구한다. Redo로 선택한 표시 형식이 복원된다. 시험은 각 적용 후 스레드 로캘을 확인한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 native_table_calculation_modal_round_trip
```

캐시 실행 파일 `build/rhwp-wrap/table-spans-cached/win32_calculation_formats.exe`로 실행한 격리 모달 시험 1건이 통과했다. 양형식에서 각각 기본, 정수, 소수 한 자리와 쉼표 및 선택 변경 거절을 확인했다. 로그는 같은 디렉터리의 `calculation-formats-win32.log`다.
