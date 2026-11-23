# NR-15 / B065·B178 선택한 본문 PNG의 크기 속성

페이지에서 본문 직속 인라인 PNG를 클릭하고 **편집 → 그림 크기 속성**을 실행한다. 현재 물리 크기가 입력란에 표시된다. 너비와 높이를 쉼표로 구분한 양의 정수로 입력한다. 단위는 HWPUNIT이며 1/7200인치다. 쓰기 범위는 기존 wrapper의 크기 변경 계약과 같다. 캡션이 붙은 그림, 크기가 보호된 그림, 잠긴 그림과 외부 이미지는 편집 범위에서 제외된다.

승인 시 현재 탭, 문서 버전, 그림 소유자와 원래 크기를 비교한다. 잘못된 입력은 거절한다. 변경이 성공하면 기존 페이지와 본문 캐럿을 유지하고 갱신된 그림 경계를 다시 투영한다. `Jueony::inline_png_size`와 `Jueony::resize_inline_png`는 현재 버전과 `BodyObjectAddress`를 받는다. 크기가 실제로 변경될 때만 버전과 Undo 이력이 한 단계 추가된다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --features native-isolated-desktop-tests --bin jueony-editor-native native_selected_png_resize_modal_recovers_both_formats -- --test-threads=1 --nocapture
git diff --check
```

[이전 격리 검증](nr-15-win32-caption-isolated-desktop.md)과 같은 Windows GNU 캐시를 링크한 `rustc --test apps/editor-native/src/main.rs`를 사용한다. 테스트는 비활성 Win32 데스크톱에 실제 편집기 HWND를 열고 HWP/HWPX 각각에서 같은 크기 변경 흐름을 실행한다.

```text
Hwp: PNG selection, caret, cancel, approve, reopen and Undo passed
Hwpx: PNG selection, caret, cancel, approve, reopen and Undo passed
test result: ok. 4 passed; 0 failed; 0 ignored; 168 filtered out
```

실행 필터는 `modal_recovers_both_formats`였고 기존 표·그림 캡션 및 글상자 격리 회귀 세 건도 통과했다. 그림을 6000×3500에서 4500×2250 HWPUNIT로 축소했다. 입력 후 취소와 0 입력 거절이 버전을 유지했다. 새 크기는 60×30 DIP였고, 이전 경계의 바깥쪽은 그림 선택이 해제됐으며 새 그림 안을 클릭하면 같은 소유자를 다시 선택했다. 정상 승인 전후 본문 문단·캐럿·텍스트가 동일했다. 두 형식의 재열기에서 크기·경계·PNG 원본을 확인했고, 메뉴 Undo 한 번으로 편집 전 직렬화 바이트가 복원됐다. 원래 입력 파일도 동일했다.
