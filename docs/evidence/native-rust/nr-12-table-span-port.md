# NR-12 편집기 병합·분할 트랜잭션

A005와 A047의 수동 실행 포트는 `Jueony::edit_table_span(version, table, edit)`이다. `TableSpanEdit::Merge`와 `Split`의 셀 좌표는 0부터 센다. 분할에는 병합 셀의 주 주소를 사용한다. Editing의 기존 버전 검사 및 이력을 거쳐 성공하면 새 문서 버전을 돌려준다.

Windows GNU Rust 1.93.1에서 준비 캐시로 편집기 라이브러리와 `native_table_spans` 표적을 컴파일했고 1건 통과했다. HWP·HWPX 입력에서 병합과 분할이 각각 한 번의 Undo/Redo로 복원됐고, 오래된 버전과 실패한 분할이 양형식 바이트와 Redo를 보존했다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --test native_table_spans
```

캐시 실행 스크립트와 결과는 `build/rhwp-wrap/table-spans-cached/VerifyEditorTables.ps1`, `native_table_spans.log`에 있다. Window와 메뉴는 이 포트를 호출하는 통합 단계에서 연결한다.
