# NR-12 A050 병합 주 셀 문단 교체 메뉴

기준은 `51f9ca11`이다. 한 쪽 일반 본문 표의 가로 병합 셀을 선택하고 **병합 셀 문단 교체…**(1753)를 실행한다. 첫 대화상자에서 1부터 시작하는 문단 번호 하나를 입력한다. 두 번째는 그 문단의 원문 전체를 표시하며, 교체문을 입력하고 적용해야 편집이 한 번 기록된다.

기존 주 셀 교체 포트와 같은 검사로 원문을 읽는다. 지원 범위는 일반 본문 표의 가로 병합 주 셀, 정확한 주소와 원문이 있는 단순 문단이다. 범위·상대 표기, 존재하지 않는 문단, 세로 병합과 덮인 좌표는 거절한다. 대화상자 전후에 활성 탭, 편집기 식별자, 리비전, 쪽과 원래 셀 선택을 다시 확인한다. 취소와 동일 문구 확인은 새 이력을 만들지 않는다.

합성 HWP/HWPX 각 형식에서 두 번째 문단만 교체하고 한 번 Undo/Redo, 별도 저장과 재열기를 확인한다. 같은 문구를 가진 별도 표, 첫 문단과 최초 입력 바이트를 대조한다. 확인 모달이 열린 동안 다른 일반 셀로 선택을 바꾸거나 다른 탭을 열면 적용이 거절된다. 기존 포트의 덮인 좌표·불일치 원문 거절과 전체 직렬화 바이트 원복도 계속 검사한다.

## 재현

Windows GNU Rust, 기존 준비 엔진 `51a97fdb577378f1`과 격리 Win32 데스크톱을 사용한다. 준비 매니페스트의 254개 패치 해시가 일치했다. 실행 파일·폐기 프로필·로그는 `build/rhwp-wrap/a050-menu` 아래에 있다.

**8건 통과, 실패 0건.** 로그는 `build.log`, `relink.log`, `win32.log`, `prepared.log`에 있다.

```powershell
$qa = 'build/rhwp-wrap/a050-menu'
& "$qa/editor.exe" native_merged_primary_paragraph native_hwpx_rectangle_merge native_table_span_menus nested_horizontal_span_menus native_table_cell_size_modal native_hwpx_cell_padding native_table_default_padding win32_menu_ids_match --include-ignored --test-threads=1 --nocapture
```

Cargo 재현 시 `cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a050-menu/cargo --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests` 뒤에 `--`와 위 필터를 전달한다.

Agent, 복합·중첩·여러 쪽 자료, 독립 한컴 한글, 물리 입력, 일반 릴리스 및 전체 Cargo는 이번 검증 범위 밖이다.
