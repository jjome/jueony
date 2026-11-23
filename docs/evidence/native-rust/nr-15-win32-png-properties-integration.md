# NR-15 / B065·B178 그림 속성 두 모드 통합

배정 브랜치에 main `6f4eed9a`를 `c16cef49`로 병합했다. 06의 캡션 검증 기록 `6724f53b`와 글상자 후보 `a3661e68`을 확인했다. 이 합류는 기존 캡션·글상자 커밋을 유지하고 그림 속성의 두 모드에 공통으로 진입하는 회귀를 추가한다.

HWP와 HWPX 각각에서 같은 그림을 선택하고 **편집 → 그림 크기 속성**을 두 번 연다. 부유 상태에서는 인라인 배치 확인을 취소한 뒤 승인한다. 전환한 그림을 선택하면 같은 명령이 크기 입력을 연다. 이 단계도 먼저 취소하고 이어 3750×2100 HWPUNIT를 승인한다.

저장·재열기한 배치 결과와 크기 결과에서 이모지 뒤 UTF-8 기준 앵커, 원본 PNG 바이트, 소유자와 주변 본문을 비교한다. 조판은 배치 직후 40×20 DIP, 크기 변경 후 50×28 DIP로 확인한다. 첫 Undo는 크기만 되돌려 **인라인 직후 파일 바이트**와 일치한다. 두 번째 Undo는 부유 배치를 복원하여 **원래 파일을 열었을 때의 직렬화 바이트**와 일치한다. 입력 파일은 별도로 비교한다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/nr-15-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native modal_recovers_both_formats -- --test-threads=1 --nocapture
git diff --check
```

실행은 검증된 Windows GNU 캐시와 최신 wrapper·editor를 `rustc --test`로 링크했다. `native-isolated-desktop-tests`와 `model-loopback-tests`를 켠 빌드에서 실제 HWND 모달 5건이 통과했다. 두 모드 연속 사용, 기존 크기 변경, 표 캡션, 그림 캡션, 글상자가 포함됐다. 메뉴 ID 검사 1건도 통과했다.

```text
Hwp: one property command, placement then resize, emoji anchor, PNG and two independent Undo steps passed
Hwpx: one property command, placement then resize, emoji anchor, PNG and two independent Undo steps passed
test result: ok. 5 passed; 0 failed; 0 ignored; 200 filtered out
```
