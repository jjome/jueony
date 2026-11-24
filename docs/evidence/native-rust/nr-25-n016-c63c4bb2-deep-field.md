# N016 깊이 2 셀·캡션·본문 누름틀 소유 경계

제품 기준은 `c63c4bb202eeaaa67e7da92222f5e5828030a5e1`이다. Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`을 사용했다. 준비 매니페스트의 패치 254개 SHA-256이 체크아웃과 일치했다.

합성 HWPX는 본문, 루트 표 캡션, 두 중첩 표를 거친 셀의 ClickHere 컨트롤에 같은 값을 둔다. 같은 문서를 HWP로 내보내 각 형식에서 세 컨트롤의 소유 스토리를 확인한다. 비표시 Win32 데스크톱에서 본문 누름틀의 역방향 선택과 별도 본문 미주의 접힌 캐럿을 만든다. Win32 마우스 메시지로 중첩 누름틀 셀의 영역을 누른 뒤 본문 누름틀 편집 메뉴가 거부되고 문서 버전이 유지되는지 검사한다. 같은 깊이의 옆 일반 셀은 클릭과 F5로 단일 셀 블록을 만든다.

두 번째 프로세스에서 일반 셀 블록의 전체 중첩 경로와 본문 누름틀·미주의 실제 모달 범위를 검사한다. 본문 누름틀만 편집한 사본을 별도 경로에 저장한 다음, 다시 연 사본의 캡션·중첩 셀에 원래 값과 필드 시작·끝 참조가 유지되는지 비교한다. 두 형식의 합성 원본은 바이트 단위로 비교한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native --no-run
& $testExe --exact window::window_input_field_test::cell_input_field_test::native_deep_input_field_boundary_survives_restart --nocapture --test-threads=1
& $testExe --exact window::window_input_field_test::cell_input_field_test::native_cell_input_field_boundary_survives_restart --nocapture --test-threads=1
& $testExe --exact window::window_footnote_test::g099_story_boundary_rejects_same_text_foreign_workspace_and_formatting_change --nocapture --test-threads=1
```

오프라인 빌드 및 세 표적 테스트가 종료 코드 0을 반환했다. 하니스 SHA-256은 `cbc7f7f41eed12ddb16d946aed104a79d94cf9a7c52bb8abe382abedeff54874`였다. 새 N016 검사는 6.75초, 깊이 1 회귀는 4.01초, G099 머리말·각주 회귀는 9.83초였다.

```text
hwp: depth two block, body input field, and endnote restored; edit preserved nested and caption controls
hwpx: depth two block, body input field, and endnote restored; edit preserved nested and caption controls
```

셀·캡션 누름틀의 전용 값 편집과 선택 저장은 별도 제품 범위다. 이 검수는 일반 깊이 2 셀 블록과 지원되는 본문 모달을 사용한다. 하니스가 본문 캐럿을 배치한다. 실제 사용자 프로필, 설치본, 물리 입력은 시험 범위 밖이다.
