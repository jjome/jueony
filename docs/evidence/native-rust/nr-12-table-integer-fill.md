# NR-12 정수 계열 채우기

G041의 래퍼와 Editing/Host 포트다. 한 행 또는 열을 선택 순서대로 읽고 첫 두 정수의 차이로 다음 셀의 값을 정한다. 12자리 이하의 정수와 최대 1,000셀을 다루며, 부호와 앞자리 0을 보존한다. `Jueony::preview_table_integers`는 제안 값을 읽기만 하고, `fill_table_integers`는 해당 문서 버전에 최대 한 건의 Undo 항목을 기록한다. 날짜와 정수는 같은 셀 검사 및 배치 롤백 경로를 사용한다.

Windows GNU Rust 1.93.1의 캐시를 연결해 래퍼와 편집기 라이브러리를 컴파일했다. 정수 검사에서는 HWP와 HWPX 입력으로 역방향 선택, 부호와 0 채움, 기존 값 덮어쓰기, 양형식 재열기, 단일 Undo/Redo를 확인한다. 같은 값을 다시 적용하면 버전·바이트가 보존된다. 마지막 대상이 병합 셀인 경우 앞서 쓴 셀이 복원되고 Redo가 유지된다. 12자리 범위를 벗어나는 결과는 쓰기 전에 거절한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --test native_table_integers
```

캐시 통합 검사 스크립트와 로그는 `build/rhwp-wrap/table-spans-cached/VerifyIntegerFill.ps1` 및 `all_integer_fill_tests.log`이다. 수식 참조 채우기(N010), Window·메뉴 연결, 한글 앱 비교는 후속 범위다.
