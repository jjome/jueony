# NR-12 A037·A038 단순 표 행·열 삭제

기준은 `f7568482`다. 한 쪽에 전부 표시되는 일반 본문 단순 표의 셀 하나를 선택하면 **선택한 행 삭제**(1751) 또는 **선택한 열 삭제**(1752)를 실행할 수 있다. 삭제 후 캐럿은 같은 행·열 위치에 들어온 셀로 이동한다. 삭제한 행·열이 끝에 있었다면 마지막 남은 셀로 이동한다.

래퍼는 기존 삽입 경로의 직접 표 앵커, 단순 격자, 원본 구역 재구성과 한 쪽 레이아웃 검사를 재사용한다. 엔진 삭제의 결과가 예상 모델과 일치하고 다른 구역·본문·리소스가 보존된 경우에만 편집을 기록한다. 병합·중첩·제목행 및 반복, 보호·복합 격자, 마지막 한 행 또는 열, 여러 셀 선택은 거절한다. HWP와 HWPX에 같은 보호 조건을 적용한다.

## 격리 Win32

각 형식의 3×3 표에서 중앙 행 삭제와 중앙 열 삭제를 각각 실행한다. 서로 다른 열 너비·행 높이와 셀 문자열로 삭제·생존 셀을 구별한다. 삭제 직후 후속 셀의 캐럿, 한 번의 Undo/Redo, 사본 재열기 후 남은 셀 주소·본문·크기와 표 바깥 본문, 최초 입력 파일 바이트를 대조한다. 기존 구조 Undo/Redo는 셀 주소가 다른 내용을 가리킬 수 있어 셀 포커스를 해제한다. 병합과 제목행 표의 일반 셀, 중첩 표의 실제 내부 셀, 마지막 행·열, F5 다중 선택에서 메뉴 비활성화 및 직접 명령 후 격자·버전·Undo 보존을 확인한다.

```powershell
$qa = 'build/rhwp-wrap/a037-a038'
& "$qa/editor.exe" native_delete_table_strips native_hwpx_rectangle_merge native_hwpx_equal_rows native_hwpx_equal_columns native_table_span_menus nested_horizontal_span_menus native_nested_caret window_table_pagination win32_menu_ids_match --include-ignored --test-threads=1 --nocapture
```

격리 Win32 **9건 통과, 실패 0건**. Windows GNU Rust와 준비 엔진 `51a97fdb577378f1`을 사용했으며 패치 SHA-256 254개가 매니페스트와 일치했다. 격리 프로필과 `prepared.log`, `build.log`, `relink.log`, `win32.log`는 `build/rhwp-wrap/a037-a038`에 있다. Cargo로 재현할 때는 `cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a037-a038/cargo --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests` 뒤에 `--`와 위 필터 및 옵션을 붙인다.

네이티브 Agent 직접 호출, 독립 한컴 한글, 물리 입력, 전체 Cargo 및 일반 릴리스는 이번 범위에서 실행하지 않았다.
