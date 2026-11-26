# R12/N023 AI 구분선 접근성 이름

기준 `4309d343268683fcbfdeffa31fd7b1c8407978c5`, 공식 257패치. 기존 AI 구분선은 버튼 창의 이름으로 시각용 `↔`만 넘겼다. 동일한 HWND의 MSAA 클라이언트 이름에 ‘AI 채팅 영역 너비 조절’을 지정하고 창 파괴 시 해당 속성을 지운다. 기존 버튼 역할과 화면 표시, 레이아웃, 단축키는 유지한다.

기존 좁은 창 캡처 합성 표적에 실제 `AccessibleObjectFromWindow` 조회를 추가했다. 업무 트리의 outline 역할과 AI 구분선의 이름·버튼 역할을 단언한다. F6/Escape 및 숨김 후 포커스는 해당 UI 스레드의 Win32 `GetFocus`로 판정한다. 기존 시험은 캡처 해제, 배율별 재표시 및 설정 파일 보존을 계속 검사한다.

정확한 Windows 표적은 `window::window_chat_pane::tests::n023_narrow_dpi_releases_hidden_chat_splitter_capture`다. `cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native n023_narrow_dpi_releases_hidden_chat_splitter_capture -- --test-threads=1 --nocapture`로 재현한다.

26차 `build/nr26/batch26-final/approved-hwnd`에서는 업무 트리 역할, 구분선 이름·역할과 F6의 `GetFocus`가 먼저 통과했다. 비활성 격리 데스크톱에서는 표준 MSAA 프록시의 `STATE_SYSTEM_FOCUSED`가 0이어서 캡처 검증에 도달하기 전에 종료 101이었다. 같은 차수의 기존 너비·키보드·마우스·재시작 표적은 통과했다. 후속은 두 MSAA 포커스 비트를 DPI별 진단으로 기록하며 제품 포커스 동작은 그대로 둔다. 수정된 표적의 HWND 재실행은 남아 있다.

접근성 포커스 플래그까지 확인하려면 별도 폐기용 Windows 세션에서 시험 데스크톱을 입력 데스크톱으로 활성화하고, F6 전 `EVENT_OBJECT_FOCUS` 훅을 등록해 구분선 HWND의 `OBJID_CLIENT` 이벤트와 `Read State`에 해당하는 `get_accState(CHILDID_SELF)`를 대조한다. Escape 후의 문서 포커스도 Win32 조회와 같은 시점에 확인한다. 이번에는 입력 데스크톱 전환이나 외부 화면 읽기 장치를 사용하지 않았다.
