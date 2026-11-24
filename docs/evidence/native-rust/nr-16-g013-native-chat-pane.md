# NR-16 G013 채팅·문서 가변 너비

기준은 `b138a0c8fc4fdd13d5e6006afb83105830055cc4`, 검증한 구현은 `28b1d814ea510b9cda115f1b2b86b7afc16b1dd9`다. 이전 네이티브 진입점인 업무 메뉴의 ‘현재 채팅 기록’은 고정 너비 모달이었다. 같은 업무 메뉴의 ‘문서 옆 채팅 기록’에서 현재 업무·채팅의 읽기 전용 기록을 문서 옆에 열고 닫는다. 기존 모달도 계속 사용할 수 있다. 업무 관리 창을 열면 옆의 기록을 닫아 이전 업무의 기록이 남지 않게 한다.

- 경계를 좌우로 드래그한다. F6으로 경계에 포커스를 옮기면 방향키로 10 DIP, Shift와 함께 40 DIP씩 조절한다. Home/End는 최소·최대 너비이며 Enter 또는 더블클릭으로 기본 360 DIP로 돌아간다.
- 드래그 중 Esc는 조절을 취소한다. 경계에서 Tab은 기록에 포커스를 둔다. Esc는 문서로 돌아가며, 기록에서 F6은 경계로, 경계에서 F6은 문서로 이동한다. Ctrl+Tab은 문서 탭 전환 경로로 전달한다.
- 좁은 창에서는 문서에 공간을 주고, 창을 넓히면 설정한 기록 너비를 복원한다. 드래그가 끝났거나 키보드로 확정한 너비는 기존 ViewPreferences 프로필에 별도 버전 파일로 저장한다.
- 문서 탭 스트립, 본문 렌더링, 문서 클릭 좌표, TSF 뷰포트에는 같은 문서 너비를 사용한다. 너비를 바꿀 때 문서 리비전·용지 설정·채팅 승인을 갱신하는 경로는 호출하지 않는다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`, 기존 오프라인 캐시를 사용했다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

위 테스트 바이너리에 필터별 `--nocapture --test-threads=1`을 주고 격리 Win32 데스크톱에서 실행했다. 기본 제외 모달·루프백 테스트는 `--ignored`를 함께 사용했다.

일반 릴리스 및 격리 필터 15개 모두 종료 코드 0이었다. `native_chat_pane_width_keyboard_mouse_and_restart`는 키 조절·최소/최대·Enter 초기화, 마우스 캡처·드래그·Esc 취소, 좁은 창에서 숨김·복귀, F6·Tab·Ctrl+Tab과 대화상자 상태에서 포커스 가드, 문서 리비전 보존을 확인했다. 별도 프로세스에서 같은 합성 프로필을 열어 창에 복원된 실제 너비와 더블클릭 초기화를 확인했다. 실제 Windows TSF 컨텍스트·기하, 문서 탭 격리, 네 공급자 합성 WinHTTP, 자료·본문 승인과 미저장 본문 승인 스냅샷도 통과했다.

물리 IME 입력, 여러 모니터 간 DPI 전환, 스크린리더, 실제 계정·외부 서비스 및 전체 Cargo 타깃은 이번 실행 범위에서 제외했다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `g013-release.log` | `b2758b4aacb0ae31694fae4175091a1731000aeb581c6199303d96f1087eabb2` |
| `g013-featured.log` | `be907f35c771598e0d0187c9d0bed36f8b0fde4927d665fb107ce84f875b4802` |
| `g013-win32-status.log` | `90f46df8a16960162e025bb91e50a6632f87ef562cedc48f7550f0326c01e476` |
| `g013-pane.log` | `35cd228a1af579646f0208f53dcf2666b956f0310160553256cbcc9faa533a28` |
