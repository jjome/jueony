# NR-21 작업 12 · R10/G083 구조화 본문 재작성의 공통 실행 경계

기준 `6b263002b806ca61d03c2431e19c818ff71a5a29`. 정규 OpenAI 재작성과 합성 WinHTTP가 각각 창 쪽에서 호출하던 `generate_body_tools`를 `ModelJob::spawn_openai_rewrite` 한 곳으로 옮겼다. 두 호출자는 공식 또는 합성 `OpenAiResponses` 어댑터와 기존 승인 입력을 전달한다. 공통 진입점은 기존 `spawn_tool_rewrite_with`에서 워커를 시작하고 기존 구조화 응답 변형을 반환한다.

정규 60초와 합성 5초 제한, 키 소유권, `NetworkConsent`, 취소 토큰, 승인 큐와 적용 경계는 유지된다. 일반 텍스트 `ProviderPort`, 승인 참고 자료와 G086, 기타 OpenAI 명령 및 읽기·편집 파사드를 변경하지 않았다.

```powershell
$common = @('--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--offline','--locked','-j','1')
cargo check @common --bin jueony-editor-native --test native_r10_context_boundary
cargo check @common --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests
```

Windows GNU Rust 1.93.1, 기존 `ccf528d99a449241` 257패치 엔진과 전용 캐시에서 두 검사 모두 종료 코드 0. 다음 정확 HWND 표적은 기존 합성 문서만 쓰며 두 기능 플래그로 빌드한 앱 시험 EXE에서 실행한다.

```powershell
& $testExe --exact window::window_model_agent_test::native_openai_rewrite_wire_integration --ignored --nocapture --test-threads=1
```

전송 거절에는 작업·편집 검토·loopback 연결이 0이라는 단언을 추가했다. 기존 왕복은 승인 프롬프트와 strict 도구·슬롯, 합성 응답, 진행 중 취소, 오래된 문서, 부분 응답과 잘못된 슬롯, 편집 거절, 최종 적용과 한 Undo, 원본 및 채팅 보존을 검사한다. 현재 후보에서는 타입만 확인했다. 새 링크, HWND 및 루프백 실행, 실제 계정 호출은 하지 않았다.

| 로컬 로그 (`build/nr17-restart-2e837f77`) | SHA-256 |
| --- | --- |
| `r10-rewrite-6b263002b-check.log` | `f5f985cc377c3c74d8122990d166fc2868e592f229189f29b2d856b296b7f7d2` |
| `r10-rewrite-6b263002b-loopback-check.log` | `dd126a041b9978f369991fdc9ba7909a7f3cf86dde64ed60b1e2650f3afccd8d` |
