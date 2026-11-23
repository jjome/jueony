# NR-14 Win32 상속 머리말·꼬리말 편집 후보

통합 기준은 `81d2abc5`다. 편집 메뉴의 기존 머리말·꼬리말 명령은 표시 중인 쪽에서 실제로 렌더된 선언의 소유자를 조회한다. 상속된 선언을 편집하면 원래 선언 구역이 갱신된다. 대화상자의 적용 버튼을 누르면 문서 버전, 표시 쪽에서 해석한 선언 주소, 기존 텍스트를 다시 확인한다.

## 재현

Windows GNU Rust 1.93.1, 기존 LLVM MinGW, 오프라인 Cargo 캐시와 고정 rhwp 준비 소스를 사용한다. 워크트리에서 실행한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/notes-target --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests inherited_header_edit_restores_win32_body_focus_in_both_formats
cargo test --offline --locked --jobs 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/rhwp-wrap/notes-target --target x86_64-pc-windows-gnu --lib rendered_page_resolves_the_exact_inherited_parity_declaration
```

검사는 두 구역으로 구성된 `inherited-story.hwpx`를 사용한다. 첫 구역에는 모든 쪽에 적용되는 머리말이 있고, 둘째 구역은 이를 상속한다. HWP 입력은 같은 자료를 공개 API로 변환해 사용한다. 격리 Win32 테스트는 둘째 쪽으로 이동한 뒤 기존 메뉴의 `WM_COMMAND`를 보내고, 실제 모달 창의 편집 컨트롤에 한글·이모지를 넣는다. 본문 HWND 포커스, 커서와 선택, 한 번의 리비전 증가, 양형식 저장·재열기와 메뉴 Undo를 확인한다.

## 결과

- Win32 표적 1개가 HWP와 HWPX에서 통과했다. 둘째 쪽에서 편집하고 저장한 후 첫 구역 선언을 재열었다. 둘째 구역 본문과 편집 전 본문 위치·선택이 보존됐고, 대화상자가 닫힌 뒤 본문 HWND가 포커스를 받았다. 메뉴 Undo 한 번으로 원래 머리말을 복원했다. 로그는 `build/rhwp-wrap/notes-target/win32-inherited-story-desktop.log`이고 SHA-256은 `ce43f56765f9971c4a36affd97f3e852bb9aacd8ccf298fb7084d9935fed50ce`다.
- 래퍼 표적 1개가 통과했다. 두 형식에서 홀짝 선언과 다음 구역의 상속 소유자를 확인했다. 로그는 `build/rhwp-wrap/notes-target/win32-inherited-story-wrapper.log`이고 SHA-256은 `1a92d612e22c7b9b0dc3538045e9f41a8de89c6d97ff415d8e18f2879efebbd7`이다.

기본 샌드박스의 Win32 실행은 `CreateDesktopW`가 `0x80070005`를 반환했다. 위 성공 로그는 같은 테스트 바이너리를 승인된 실행에서 전용 데스크톱에 연결해 얻었다.

이 기준에서의 실제 창 검증 범위는 상속 머리말 한 줄 편집이다.

## 64033d63 통합 후보

기준 커밋은 `64033d632d10a478f51bf5d4ce926368a7a78d9e`다. 상속 머리말 후보의 두 커밋을 적용하고, 같은 고정 자료의 첫 구역 꼬리말을 모든 쪽 적용으로 설정했다. 둘째 구역에는 직접 선언이 없다.

Win32 검사는 둘째 구역 본문을 마우스로 눌러 0이 아닌 캐럿 위치를 만든 뒤, 종류별 기존 편집 메뉴를 호출한다. 저장·재열기 후 두 쪽 모두 첫 구역의 같은 선언을 가리키는지 대조한다. 다른 종류의 선언, 두 구역 본문, 둘째 구역의 직접 선언 목록도 비교한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/notes-target --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests --no-run
# 테스트 실행 권한이 있는 Windows 세션에서 Cargo가 출력한 바이너리를 실행
& $testExecutable 'window::window_inherited_story_test::' --nocapture --test-threads=1
```

실제 한글 앱 **NOT_RUN**. 실제 한글 IME 입력과 복합 선언 편집도 별도 검증 범위다.

최종 격리 Win32 표적 1개가 통과했다. 한 전용 데스크톱과 편집기 창에서 HWP·HWPX의 머리말·꼬리말 4개 조합을 실행했다. 각 조합에서 본문 HWND로 포커스가 돌아오고 둘째 구역의 캐럿과 선택이 유지됐으며, 메뉴 Undo 한 번으로 원래 선언 텍스트가 복원됐다. 처음 두 데스크톱을 연달아 사용한 실행에서는 공용 테스트 도우미의 `CloseDesktop` 검사에서 실패하여 최종 검사를 한 세션으로 묶었다.

빌드 로그는 `build/rhwp-wrap/notes-target/win32-inherited-stories-64033d63-final-build.log`다. 실행 로그는 `build/rhwp-wrap/notes-target/win32-inherited-stories-64033d63-final.log`이고 SHA-256은 `f534d2c71ce3fba781d9accdbcb31cb44acc6e41f5e9e9214b5241ce1e0dfed5`다.
