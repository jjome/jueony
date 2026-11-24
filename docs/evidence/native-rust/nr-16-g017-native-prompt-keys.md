# NR-16 G017 네이티브 모델 입력 키

기준은 `639c8fa4fdbb691f2f6c654faf7f3e419c61d0c1`, 검증 구현은 `7e7e695eaa07af590f4dfe830a5951a3113075f9`다. 기존 모델 요청 모달의 ‘보낼 내용’ 입력란에서 Enter는 입력을 검사하고 기존 외부 전송 확인을 연다. Shift+Enter는 네이티브 여러 줄 입력의 줄바꿈을 사용한다. 단축키를 입력란 라벨에 표시했다. 외부 전송 확인의 기존 승인, 취소, N045 및 모델 워커 진입점은 그대로 사용한다.

표준 Win32 EDIT의 호환 조합 시작·종료 메시지를 입력란에서 추적한다. 조합 키다운과 조합 확정에 속한 Enter를 외부 전송 확인에 사용하지 않는다. Shift 상태를 키다운 시점에 읽어 후속 문자 메시지까지 유지한다. 다른 모달과 읽기 전용 채팅 기록 패널은 기존 입력 경로를 유지한다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `51a97fdb577378f1`, 로컬 오프라인 캐시를 사용했다.

```powershell
cargo build --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run
```

위 앱 테스트 바이너리의 `native_model_prompt_enter_reviews_multiline_before_transfer`를 비활성 Win32 데스크톱과 합성 프로필에서 `--ignored --nocapture --test-threads=1`로 실행했다. 빈 입력 오류 표시, Shift를 먼저 놓아도 줄바꿈 유지, 조합 중과 종료 직후 Enter 차단, 다음 Enter의 네이티브 대화상자 라우팅, 확인 창의 두 줄 표시를 검사했다. 확인 창 취소 뒤 워커가 없고 로컬 소켓 연결도 없었다. 새 요청 창을 열었을 때 초안은 비어 있었으며, 명시적으로 승인한 뒤에만 합성 WinHTTP 요청에서 동일한 두 줄을 수신했다. 진행 알림과 HTTP 503 오류 표시, 워커 종료도 확인했다.

실제 한국어 IME 키 입력과 TIP, 제품 재실행 후 미완성 프롬프트 저장·복원, 외부 공급자·실계정, 전체 Cargo 타깃은 이번 실행 범위에서 제외했다.

일반 릴리스와 격리 표적 모두 종료 코드 0이었다. 표적 26개에서 36건이 통과했다. 네 공급자의 합성 WinHTTP, 전송 전 취소와 전송 중 취소, 구조화 오류, N045, 자료 승인, 채팅 기록 저장 승인, 문서 탭 및 보기 회귀를 포함했다.

| `build/rhwp-wrap` 로그 | SHA-256 |
| --- | --- |
| `g017-final-release.log` | `d4056edef323842b721c7b09dcaf550bf101c1cea136c80bf8ef9e3d4fcfccda` |
| `g017-final-featured.log` | `d8216356152857ecfe5acb8f8326596b0c8604e7621a3ab86d0836923946a3bb` |
| `g017-final-prompt-keys.log` | `fd6bc504bd9654be9352a7ff402d59da4f74c265260d7a03936d45a63963c548` |
| `g017-final-win32-status.log` | `791c23f5ce7f76831039fa689ca2d5c6af545616e2c11cbff321548c092e719a` |
