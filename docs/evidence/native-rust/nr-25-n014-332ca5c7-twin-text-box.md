# N014 정상 저장본의 같은 값 직접 글상자 선택

기준은 `332ca5c72b38efdd9a3cacf24f6aefbd8fe7e6e5`다. 합성 HWP와 HWPX에 같은 텍스트 `가😀다`를 가진 직접 Rectangle 글상자를 첫 쪽에 두 개 배치한다. 두 번째 글상자를 Win32 마우스 메시지로 선택하고 P 속성 모달에서 역방향 범위를 저장한다. 새 프로세스에서 문서가 열릴 때는 글상자 포커스가 없고, 같은 글상자를 다시 누르면 현재 페이지의 정확한 소유 주소에서 범위가 복원되는지 검사한다.

기존 정상 저장본 복원 조건은 선택한 소유자에 해당하는 렌더 항목이 현재 페이지에 정확히 하나 있고, 그 항목이 기존 복원 요건을 만족하는지 검사한다. 같은 페이지에 다른 소유자의 글상자가 있어도 각 주소를 구분한다. 검사에서 같은 텍스트의 첫 글상자와 바이트가 같은 별도 경로의 문서는 두 번째 글상자의 저장 범위를 받지 않아야 한다. 첫 번째 글상자만 같은 길이로 바꾼 파일을 원래 경로에 쓰면 두 번째 글상자의 주소와 텍스트가 같아도 파일 지문이 달라 이전 범위를 받지 않아야 한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native --no-run
& $testExe --exact window::window_tabs_test::window_table_caption_test::twin_textbox_selection_restores_only_for_the_selected_owner --nocapture --test-threads=1
& $testExe --exact window::window_tabs_test::window_table_caption_test::textbox_view_restores_in_a_new_process_in_both_formats --nocapture --test-threads=1
```

첫 명령은 Cargo 재현용이다. 실제로는 Windows GNU Rust 1.93.1과 고정 엔진 `51a97fdb577378f1`의 오프라인 캐시로 현재 래퍼·앱 라이브러리·하니스를 직접 빌드했다. 준비 매니페스트의 패치 254개 SHA-256이 소스와 일치했다. 하니스 SHA-256은 `99e232406015df7a00d043484cd5dd742f5201e7b4bd49ab59f8fef7576169b8`다.

두 글상자 재시작 검사는 3.61초, 단일 글상자 회귀는 3.14초로 모두 종료 코드 0을 반환했다.

```text
hwp: second direct text box restored; equal-text owner, file copy, and changed disk fingerprint rejected the range
hwpx: second direct text box restored; equal-text owner, file copy, and changed disk fingerprint rejected the range
```

비표시 Win32 데스크톱과 임시 업무 프로필을 사용했다. 복원 대상은 다시 선택한 글상자의 모달 범위다. 미저장 복구, 다음 쪽의 글상자, 회전·그룹 개체, 설치본 및 실제 사용자 프로필은 이 검증 범위 밖이다.
