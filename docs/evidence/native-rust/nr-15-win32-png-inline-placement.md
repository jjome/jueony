# NR-15 / B065·B178 그림 속성에서 인라인 배치

화면에 투영되는 본문 직속의 **글 뒤로** PNG를 클릭하고 **편집 → 그림 크기 속성**을 실행한다. 부유 그림은 기존 텍스트 앵커에서 **글자처럼 취급**할지 확인한다. 취소하면 원래 배치를 유지한다. 인라인 PNG의 기존 크기 편집 화면은 그대로 사용한다.

Win32 미리보기는 그림을 본문 글자보다 먼저 그리므로 후보의 부유 그림 투영을 기존 레이어 순서에 맞는 **글 뒤로** 배치로 한정했다. 캡션·보호 등의 편집 제약은 [기존 인라인 배치 포트](nr-15-floating-png-inline-placement.md)를 따른다. 승인 직전에 활성 탭과 문서 버전, 그림 소유자 및 현재 부유 상태를 확인한다.

최신 main `03701a3c`의 공유 파일 변경을 확인했다. 후보는 기존 개체 커밋을 유지하기 위해 배치 포트 `68cc1fbd` 위의 독립 커밋으로 작성했다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --features native-isolated-desktop-tests --bin jueony-editor-native native_selected_png_placement_modal_recovers_both_formats -- --test-threads=1 --nocapture
git diff --check
```

격리 테스트는 실제 Win32 HWND와 메뉴를 사용한다. 엔진으로 만든 시험 파일 `floating-behind-text-png.hwpx`는 본문 `앞🙂뒤`의 이모지 뒤에 배치된 3000×1500 HWPUNIT PNG를 포함한다. HWP와 HWPX 각각에서 원래 그림을 클릭하고 모달 취소와 확인을 실행한다. 승인 후 소유자, UTF-8 앵커, 본문, 원본 이미지, 새 조판 경계와 좌표를 비교하고, 메뉴 Undo 한 번 뒤 이전 직렬화 바이트와 원래 투영을 확인한다.

[검증된 Windows GNU 캐시](nr-15-picture-selection-resize.md)와 현재 소스를 `rustc --test apps/editor-native/src/main.rs`로 링크하고 `modal_recovers_both_formats --test-threads=1 --nocapture`로 실행했다. 비활성 Win32 데스크톱에서 배치, 크기 속성, 표 캡션, 그림 캡션, 글상자까지 5건 모두 통과했다.

```text
Hwp: floating PNG cancel, inline approval, emoji anchor, layout and Undo passed
Hwpx: floating PNG cancel, inline approval, emoji anchor, layout and Undo passed
test result: ok. 5 passed; 0 failed; 0 ignored; 168 filtered out
```
