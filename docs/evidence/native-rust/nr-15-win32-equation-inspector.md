# NR-15 / B074 Win32 본문 수식 정보

페이지의 수식 조판 경계를 클릭한 뒤 **편집 → 선택 수식 정보**를 연다. Win32 대화상자는 원래 HWP 수식 스크립트와 페이지 기준 X·Y·너비·높이(DIP)를 표시한다. 선택한 수식 경계는 Direct2D로 강조한다. 선택은 현재 문서 버전, 페이지와 본문 소유자 주소에 묶이며 다른 개체를 클릭하면 해제된다. 본문 직속 수식만 선택 대상으로 삼는다.

후보는 수식 읽기·소유자 조회 커밋 `d999ab49` 위에 작성했다. 그림 속성이 합류한 main `24905af8`의 메뉴 ID를 확인하고 독립 수식 명령에 1515를 사용했다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native native_equation_inspector_picks_visible_body_bounds_and_preserves_both_formats -- --test-threads=1 --nocapture
git diff --check
```

테스트는 엔진 생성 HWPX를 HWP 및 HWPX로 열어 실제 HWND에 마우스 메시지를 보낸다. Direct2D HWND 렌더 타깃에서 선택한 수식과 옆 수식의 픽셀을 읽어 강조가 대상에만 적용되는지 비교한다. 실제 읽기 전용 모달의 텍스트 컨트롤에서 스크립트와 조판 크기를 확인한다. 표 셀 안의 수식은 본문 선택 명령으로 열리지 않는다. 조회와 닫기 뒤 문서 버전, 저장 바이트, 입력 파일 및 다시 열린 문서의 수식 소유자와 경계를 비교한다.

픽셀 검사의 대상은 수식 경계와 선택 강조다. 수식 기호 자체의 Win32 래스터 출력은 후속 범위다. 모달에서는 수식 입력 필드의 `ES_READONLY`와 입력 메시지에 대한 원문 보존을 확인했다.

[검증된 Windows GNU 캐시](nr-15-picture-selection-resize.md)와 현재 소스를 `rustc --test apps/editor-native/src/main.rs`로 링크했다. HWP와 HWPX를 포함하는 표적 HWND 테스트 1건이 통과했다.

```text
Hwp: equation HWND selection pixels, read-only modal, nested rejection and reopen passed
Hwpx: equation HWND selection pixels, read-only modal, nested rejection and reopen passed
test result: ok. 1 passed; 0 failed; 0 ignored; 205 filtered out
```

같은 바이너리의 `modal_recovers_both_formats` 5건과 메뉴 ID 검사 1건도 통과했다.
