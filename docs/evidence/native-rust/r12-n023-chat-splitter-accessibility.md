# R12/N023 AI 구분선 접근성 이름

기준 `4309d343268683fcbfdeffa31fd7b1c8407978c5`, 공식 257패치. 기존 AI 구분선은 버튼 창의 이름으로 시각용 `↔`만 넘겼다. 동일한 HWND의 MSAA 클라이언트 이름에 ‘AI 채팅 영역 너비 조절’을 지정하고 창 파괴 시 해당 속성을 지운다. 기존 버튼 역할과 화면 표시, 레이아웃, 단축키는 유지한다.

기존 좁은 창 캡처 합성 표적에 실제 `AccessibleObjectFromWindow` 조회를 추가했다. 업무 트리는 outline 역할이고 F6로 도달한 AI 구분선은 이름이 지정된 버튼 역할이며 접근성 상태에 포커스가 있어야 한다. 기존 시험은 패널 숨김 뒤 문서 초점 복귀, 캡처 해제, 배율별 재표시 및 설정 파일 보존을 계속 검사한다.

정확한 Windows 표적은 `window::window_chat_pane::tests::n023_narrow_dpi_releases_hidden_chat_splitter_capture`다. `cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native n023_narrow_dpi_releases_hidden_chat_splitter_capture -- --test-threads=1 --nocapture`로 재현한다. 이번 후보의 실제 MSAA 조회와 자동화 실행은 아직 검증하지 않았다.
