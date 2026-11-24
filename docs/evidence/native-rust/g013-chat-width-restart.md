# G013 문서·채팅 창 너비의 재시작 회귀

기준 `52d5d8d5b12ee9f84ad47994c47e72da32e0d8f9`. 기존 격리 Win32 검사에 현재 DPI를 담은 합성 `WM_DPICHANGED`, 문서 집중 보기 왕복, 업무 스냅샷 바이트 비교를 추가한다.

검사는 마우스 드래그의 취소·확정, 키보드 구분선 조절, 좁은 창에서 채팅 창 숨김, 문서 뷰포트와 포커스 복원, 별도 프로세스의 저장 너비 복원을 점검한다. 같은 검사 모듈의 G015는 두 합성 HWP/HWPX 문서 원본 바이트와 집중 보기 재시작을 확인한다. G013 너비는 사용자 보기 환경의 `chat-pane-width-v1.txt`에 저장된다. G014 업무 대화상자의 높이는 별도 창 수명을 따른다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native window_chat_pane::tests
git diff --check
```

현재 DPI와 현재 창 좌표를 담은 합성 메시지를 사용한다. 실제 모니터 전환, 물리 마우스와 사용자 프로필은 검사 대상에서 제외한다.

오프라인 표적 실행 결과 4개 통과. 두 재시작 probe는 각각 상위 Win32 검사에서 별도 프로세스로 실행된다.
