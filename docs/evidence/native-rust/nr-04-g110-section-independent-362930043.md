# NR-04 작업 12 · G110 읽기 전용 선택의 독립 명령

기준 `36293004386c98ad1c39fdcbe362731c872993c7`. main에 반영된 읽기 포트 위에 UI 후보만 `9c849c7db`로 이식했다. 기존 암호 사본 메뉴 1851, 붙여넣기 키 메시지와 메뉴, 두 문단 여백 키 처리가 있는 소스와 대조했다. 해당 명령 구현은 변경하지 않았다.

읽기 전용 선택 중 창·탭, 업무·채팅 패널, 집중 보기, 인쇄·미리보기·PDF, 암호 사본, 전역 찾기·탐색 및 명시 보기 명령은 선택을 해제한 뒤 각 기존 경로를 사용한다. 복사에는 현재 선택을 유지한다. 편집·붙여넣기·두 문단 여백 동작은 선택 중 차단한다. Ctrl+F6와 Ctrl+F7의 여백 키를 각각 집중 보기 및 참고 패널 포커스의 별도 조합과 구분한다.

```powershell
cargo check --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests --offline --locked -j 1
```

Windows GNU Rust 1.93.1와 기존 캐시·256패치 준비 엔진을 사용했다. 타입 검사 종료 코드 0. `document_menu.rs`의 메뉴 enum과 `window.rs`의 분류 함수·회귀를 그대로 추출해 `rustc --test`로 실행한 소형 시험은 1건 통과, 0실패, 종료 코드 0이었다. 1851 ID·인쇄·업무 패널·찾기 허용과 본문 편집 명령 차단을 확인했다. 격리 HWND 회귀에는 여백 키·붙여넣기 차단 및 이전 쪽 메뉴를 통한 읽기 전용 선택 해제를 추가하고 타입만 검사했다. 새 GUI 링크, 실제 인쇄·암호 사본 저장창, HWND 실행은 수행하지 않았다.

| 로컬 로그 (`build/nr17-restart-2e837f77`) | SHA-256 |
| --- | --- |
| `g110-menu-classifier.log` | `a588acf97a52e0dc20bc59c2b65d91f7d4840763da06b27df77a6d85f2f82a6f` |
| `g110-section-independent-check.log` | `0f31c7eb8bf6e384fdb259b4392a8bac5a5259325e0ee3169feef85b57e397c7` |
