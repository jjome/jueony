# R12 모델 완료 신호의 단일 소비

기준 `60d80fcd`. Win32의 인쇄·복구 타이머 분기는 그대로 두고, 이후 모델 완료 요청 ID 확인을 `ModelSession::finish_current`에 맡긴다. 일치하고 끝난 작업만 세션에서 꺼낸 뒤 Win32 텍스트 응답 창을 표시한다.

합성 프로필의 업무 없는 Ctrl+Shift+M 진입을 격리 Win32에서 사용한다. 두 요청 ID 사이의 잘못된 완료와 이미 소비된 완료, 탭 변경 후의 정상 텍스트 응답, 응답 창 닫기, 취소 완료를 점검한다. 단일 응답 창, 현재 탭·문서 버전, 업무 스냅샷 미생성을 대조한다. G006의 채팅 응답 소유권과 기록 저장은 별도 회귀에 있다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native native_keyboard_response_consumes_only_current_timer
git diff --check
```

물리 키보드, 외부 모델, 서로 다른 편집기 HWND 사이의 전달, 응답 직전 앱 종료는 범위 밖이다.

오프라인 격리 Win32 표적 검사 1개와 G006 재검사 1개가 통과했다.
