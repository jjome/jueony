# NR-12 G041 정수 채우기 메뉴 후보

기준 main `81d2abc5`의 F5 셀 블록과 기존 편집 이력을 재사용한다. F5를 누르고 방향키로 같은 행이나 열의 셀 3개 이상을 선택한 다음 편집 메뉴의 **정수 채우기...**를 실행한다. 확인창은 대상 셀 수와 처음 최대 8개 결과를 표시한다. 적용 직전에 문서 버전, 쪽, 표 주소, 선택의 시작·끝을 다시 확인한다.

Windows GNU Rust 1.93.1 준비 캐시로 Win32 테스트 바이너리를 빌드했다.

- `integer_fill_menu_flow` 2건 통과. F5 선택, 미리보기 뒤 선택 변경 및 직사각형 선택·숫자 범위 초과 거절, 바이트 보존, 한 건의 Undo/Redo, 실제 임시 HWP·HWPX 파일 저장 및 재열기를 확인했다.
- `win32_menu_ids_match_only_genuine_menu_commands` 1건 통과. 실제 Win32 메뉴의 ID와 메시지 매핑을 확인했다.
- 병합 후 편집기 `native_table_integers` 3건 통과. 양형식 포트와 실패 원복을 다시 확인했다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native integer_fill_menu_flow
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native win32_menu_ids_match_only_genuine_menu_commands
```

캐시 검사 스크립트 및 로그는 `build/rhwp-wrap/table-spans-cached/VerifyWin32IntegerFill.ps1`, `win32_integer_fill.log`, `win32_integer_menu_id.log`, `native_table_integers.log`에 있다. 대화형 확인창 조작은 별도 화면 검증 범위다.

후보는 `a067880e` 정수 포트와 `81d2abc5`의 셀 블록 상태에 의존한다. 작업 브랜치에서 두 경로를 합친 로컬 기준은 `0effaeb3`이다. 공용 적용 시 포트 계열을 준비한 뒤 메뉴 커밋을 적용한다. 날짜·수식 채우기 및 계산 메뉴 연결은 후속 후보로 남는다.
