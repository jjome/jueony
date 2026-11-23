# NR-12 계산·날짜 수동 실행 포트

G122, G121 및 N010의 날짜 범위에 `Jueony::edit_table_values(version, edit)`를 사용한다. `TableValueEdit::Calculate`는 대상 셀, 수식, 자릿수, 쉼표 옵션을 받고 결과 텍스트를 돌려준다. `FillDates`는 시드 셀, 마지막 행·열 주소와 일·월·년 간격을 받고 실제로 바뀐 셀 수를 돌려준다. 결과가 같으면 현재 버전을 유지한다. 여러 셀을 채우는 호출도 한 번의 Undo/Redo로 복원한다.

Windows GNU Rust 1.93.1에서 준비 캐시를 연결해 편집기 라이브러리와 `native_table_values` 테스트를 컴파일했다. 2건이 통과했다. HWP 및 HWPX 입력에서 수동 계산과 날짜 채우기를 실행해 원래 시드, 숫자 입력, 이웃 셀과 결과를 재열기로 확인했다. 잘못된 수식·날짜와 마지막 대상이 병합 셀인 경우에는 두 저장 바이트와 Redo 이력이 보존됐다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --test native_table_values
```

캐시 실행 스크립트와 결과는 `build/rhwp-wrap/table-spans-cached/VerifyEditorTables.ps1 -Test native_table_values` 및 `native_table_values.log`에 있다. 01번의 Window·메뉴 연결에는 이 포트와 `edit_table_span`을 사용한다.
