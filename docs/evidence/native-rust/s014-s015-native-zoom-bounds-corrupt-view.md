# S014·S015 Win32 배율 한계와 손상 보기

기준 `c12e60998c3ada7d1bb25b7a4294e7c9279cb479`. HWP/HWPX 각각 폐기 프로필과 격리 HWND를 사용한다. Ctrl+휠의 Win32 메시지와 Ctrl+숫자패드 키의 기존 디스패치로 실제 배율 15%·300% 및 한계 초과 입력을 확인한다. 저장한 300%를 기존 문서별 저장소에서 먼저 읽은 뒤 같은 스냅샷을 손상시킨다. 새 HWND에서 기본 쪽 맞춤으로 열리는지, 보기 저장 호출과 정상 닫기 뒤 손상 스냅샷과 원본 문서가 바이트 단위로 보존되는지 단언한다.

제품 코드와 스키마는 그대로다. `git diff --cached --check`를 통과했다. 28차와의 경합을 피하기 위해 새 링크 및 HWND 실행은 보류했다.

28차의 첫 실행은 초기 Ctrl+1 후 쪽 맞춤이 유지되어 배율 한계에 도달하기 전에 실패했다. 일반 문서의 `WM_KEYDOWN`에서 기본 문단 스타일 처리기가 Ctrl+1을 ‘바탕글’ 슬롯으로 먼저 소비한다. 뒤쪽 일반 키 처리기에 실제 크기 분기가 있지만 이 문서 경로에서는 도달하지 않는다. 시험은 기존 `MenuCommand::ActualSize`로 초기화하고 Ctrl+휠·숫자패드 단계부터 실제 입력을 보낸다. 수정 표적과 기존 보기 모드 회귀가 `6701e5068`에서 모두 통과했다. [29차 Windows 검수](nr-26-batch29-windows-verification.md)

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native s014_s015_native_zoom_limits_and_corrupt_document_view -- --test-threads=1 --nocapture
```
