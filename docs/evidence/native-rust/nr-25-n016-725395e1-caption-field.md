# N016 표 캡션 누름틀 읽기와 편집 보호

기준은 `725395e14d0e083b0660f5aed023305e5c3c6ef2`다. Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`, 합성 문서·업무 및 비표시 Win32 데스크톱을 사용했다. 준비 매니페스트의 패치 SHA-256 254개를 체크아웃과 대조했다.

두 루트 표의 캡션과 본문에 같은 값의 ClickHere를 둔 HWPX를 만들고 HWP로 내보낸다. Win32 마우스 메시지로 각 표의 셀을 선택한 뒤 캡션의 읽기 대상과 서로 다른 소유 주소를 확인한다. 표 선택 상태에서 본문 누름틀 편집 명령은 거절된다. 첫 번째 캡션의 캡처는 두 번째 표를 선택한 뒤 기존 적용 포트에서 거절된다. 두 번째 캡션의 일반 텍스트 모달에서 다른 값을 제출하는 경우도 기존 구조 보호에서 거절되며, 포커스·선택·문서 버전이 유지돼야 한다.

본문 모달에서 같은 길이의 다른 값을 적용하고 Undo를 한 번 실행한다. 변경 중에는 저장된 범위를 제공하지 않는다. Undo가 원래 값을 되돌리는지 확인하고, 디스크 원본을 다시 열었을 때 및 별도 프로세스에서 본문의 역방향 범위가 복원되는지 확인한다. Undo 직후 저장 필요 상태를 지우는 동작은 요구하지 않는다. 이후 본문 누름틀은 그대로 두고 첫 번째 캡션 값만 다르게 만든 합성 파일을 같은 경로에 두면 기존 본문 범위도 파일 지문 검사에서 거절돼야 한다.

```powershell
cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native --no-run
& $testExe --exact window::window_input_field_test::cell_input_field_test::native_caption_input_field_boundary_survives_restart --nocapture --test-threads=1
& $testExe --exact window::window_input_field_test::cell_input_field_test::native_deep_input_field_boundary_survives_restart --nocapture --test-threads=1
& $testExe --exact window::window_input_field_test::cell_input_field_test::native_cell_input_field_boundary_survives_restart --nocapture --test-threads=1
```

첫 명령은 Cargo 재현용이다. 실제 실행에서는 같은 도구체인과 잠금 파일 기반 오프라인 라이브러리 캐시를 읽어 현재 래퍼·앱 라이브러리·Win32 하니스를 직접 컴파일했다. 하니스가 본문 캐럿을 배치했고, 캡션 소유자 전환에는 실제 Win32 창 메시지를 사용했다. 캡션 누름틀 전용 값 편집과 캡션 범위 저장은 별도 제품 범위다. 설치본, 물리 입력과 실제 사용자 프로필은 시험 범위 밖이다.

세 표적 테스트 모두 종료 코드 0을 반환했다. 캡션 검사는 4.41초, 깊이 2 회귀는 5.83초, 깊이 1 회귀는 2.75초였다. 하니스 SHA-256은 `5fa8d5c6e984299e5d28be124f81b33e0bfb4dde48189babb3b72f7900c20cd9`다.

```text
hwp: distinct caption owners, stale owner and controlled edit refused, body Undo restored value, reopen restored range, caption-only replacement rejected range
hwpx: distinct caption owners, stale owner and controlled edit refused, body Undo restored value, reopen restored range, caption-only replacement rejected range
```
