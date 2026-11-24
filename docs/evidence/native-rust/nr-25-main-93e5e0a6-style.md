# NR-25 새 문서의 문단 스타일 메뉴 검수

## 지정 기준 93e5e0a6

`cargo build --manifest-path apps/editor-native/Cargo.toml --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu`가 `E0599`로 실패했다. 앱의 일반 키보드 처리 코드인 `window.rs:1550`이 `Preview::paragraph_snapshot()`을 호출하는데, `preview.rs:834`가 그 메서드를 `#[cfg(test)]`로 제한한다. 고정 도구, 엔진, Cargo 캐시를 썼다. 이 기준의 설치 키트 생성과 설치 GUI 검수는 기본 릴리스 빌드가 가능한 앱 커밋을 기다린다. [릴리스 로그](nr-25-93e5e0a6-style/release-build.txt)

같은 기준에서 `cargo test --manifest-path apps/editor-native/Cargo.toml --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native --no-run`으로 제품 하니스를 빌드했다. 비활성 Win32 데스크톱에서 테스트 실행 파일에 `body_style_creation_and_popup_application_have_separate_history --include-ignored --nocapture --test-threads=1`을 전달해 1건이 통과했다. 하니스는 앱 스레드에서 Right 3회와 Shift+Left 2회로 TSF 선택 범위 `(1, 4)`를 만들고 명령 ID 1515의 팝업과 스타일 생성·적용 이력을 단언한다. [제품 하니스 로그](nr-25-93e5e0a6-style/style-harness.txt)

## 직전 설치본 2451266b 대조

기존 설치 키트를 빈 폐기 Known Folder에 풀고 파일 인자 없이 실행했다. 새 문서에 `ABC`를 입력하고 본문 찾기에서 `B`를 찾은 뒤 찾기 창을 닫았다. 상태줄의 1건 검색 결과와 캡처의 선택 표시를 확인했다. [입력 직후](nr-25-93e5e0a6-style/new-style-typed.png) · [선택 직후](nr-25-93e5e0a6-style/new-style-selected.png)

편집 메뉴는 Win32 메뉴 니모닉으로 열었다. 검수기가 창 소유 스레드의 메뉴 모드를 확인하고, 방향키로 ID 1515가 실제로 강조될 때까지 이동한 뒤 Enter를 보냈다. ‘새 문단 스타일’ 팝업이 열렸고 취소로 닫았다. 같은 선택에서 메뉴 항목 ID 1515를 직접 전달하는 대조 경로도 팝업을 열었다. [실제 메뉴 로그](nr-25-93e5e0a6-style/native-menu.txt) · [직접 명령 로그](nr-25-93e5e0a6-style/direct-command.txt) · [팝업 캡처](nr-25-93e5e0a6-style/new-style-dialog.png)

이전 설치 검수는 키를 보낸 뒤 실제 선택을 확인하지 못했다. 제품 하니스는 앱 스레드에서 Shift를 설정하고 TSF 범위를 확인한 뒤 ID 1515에 진입한다. 이번 대조 결과로 `2451266b`에서는 유효한 본문 선택을 만든 상태에서 실제 편집 메뉴와 팝업이 연결됨을 확인했다. 기존 키 입력이 선택을 만들지 못한 구체적인 Win32 전달 단계는 계측하지 않았다.

```powershell
pwsh -File scripts/native-verification/Test-InstalledKeyboardNotes.ps1 -BuildRun build/nr25/main-2451266b -ScratchDirectory build/nr25/main-2451266b/native-style-fresh -Mode NewStyle
pwsh -File scripts/native-verification/Test-InstalledKeyboardNotes.ps1 -BuildRun build/nr25/main-2451266b -ScratchDirectory build/nr25/main-2451266b/native-style-control-fresh -Mode NewStyle -StyleCommandOnly
```

각 명령은 별도의 빈 폐기 Known Folder에서 실행한다. 사용자 프로필·파일 연결·서명·외부 배포와 기존 설정 저장·루프백 조건은 이번 검수에서 다루지 않았다.
