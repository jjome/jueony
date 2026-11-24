# NR-15 / B065·B079 선택한 본문 PNG의 캡션 편집

본문에 직접 배치된 인라인 PNG를 클릭하고 **편집 → 개체 캡션 마지막 문단 편집**을 실행한다. 페이지에 투영된 그림의 소유자 주소를 포인터 좌표에서 얻는다. 기존 표 경로는 셀 선택에서 소유자를 얻는다. 둘 다 같은 모달과 버전·탭·주소·원문 재검사를 사용한다. 지원 범위는 기존 캡션의 마지막 평문 문단이다.

## 격리 HWND 검증

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --features native-isolated-desktop-tests --bin jueony-editor-native caption_modal_recovers_both_formats -- --test-threads=1 --nocapture
git diff --check
```

[기존 격리 데스크톱 회귀](nr-15-win32-caption-isolated-desktop.md)와 같은 Windows GNU 캐시와 `rustc --test apps/editor-native/src/main.rs`로 빌드했다. 새 그림 테스트와 기존 표 테스트를 각기 별도 테스트 프로세스의 비활성 Win32 데스크톱에서 실행했다.

```text
Hwp: picture selection, modal cancel and apply, reopen and undo passed
Hwpx: picture selection, modal cancel and apply, reopen and undo passed
Hwp: cancel, stale selection, stale tab, apply, reopen and undo passed
Hwpx: cancel, stale selection, stale tab, apply, reopen and undo passed
test result: ok. 2 passed; 0 failed; 0 ignored; 168 filtered out
```

새 HWP/HWPX 테스트 파일은 본문 텍스트, 인라인 정적 PNG, 자동 번호가 있는 캡션 첫 문단과 평문 마지막 문단을 갖는다. 그림을 실제 마우스 메시지로 선택했다. 입력 후 취소가 버전과 원문을 보존했고, 정상 승인 후 같은 형식으로 저장·재열기해 그림 주소·PNG 바이트·크기·본문·인접 캡션 문단을 확인했다. 메뉴 Undo 한 번으로 편집 전 직렬화 바이트를 복원했고 입력 파일 바이트는 동일했다. 실제 한글 앱 비교는 남아 있다.
