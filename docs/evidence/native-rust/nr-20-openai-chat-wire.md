# NR-20 OpenAI 채팅 요청 전송 하니스

기준은 main `64033d63`이다. 이 하니스는 구조 요청 포트가 연결되기 전의 일반 텍스트 모드에서 저장소 승인부터 OpenAI Responses 어댑터와 WinHTTP까지 검사한다. 테스트용 어댑터는 연결 주소만 `127.0.0.1`로 바꾼다. 실제 서비스와 같은 JSON 직렬화, HTTP 메서드, 경로, 헤더 생성 및 취소 코드를 사용한다. TLS와 공개 서비스 인증은 실계정 검증 범위다.

## 재현 절차

고정 엔진, Windows GNU Rust 도구, 로컬 루프백 연결이 가능한 Windows에서 실행한다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr20-target --target x86_64-pc-windows-gnu --lib --features model-loopback-tests openai_chat_approval_controls_real_wire_dispatch_and_cancellation -- --include-ignored
```

1. 임시 업무 채팅에 모델을 저장하고 승인한 뒤 별도 저장소 인스턴스에서 모델을 변경한다. 승인 재평가는 리비전 불일치로 실패하고 테스트 서버에 연결이 도착하지 않는다.
2. 변경된 모델로 다시 승인한다. 테스트 서버가 `POST /v1/responses`, 합성 Bearer 헤더와 모델 ID, 한글·따옴표·줄바꿈이 있는 입력, `store: false`, 출력 토큰 한도를 확인한 뒤 일반 완료 응답을 돌려준다.
3. 별도 승인으로 다시 보내고 서버가 불완전한 응답을 쓰기 시작한 뒤 취소한다. 작업자가 `Cancelled`를 반환하고 서버의 소켓과 WinHTTP 요청 상태가 해제된다.

Windows GNU 1.93.1에서 검증된 기존 의존성과 `rustc --test`로 현재 라이브러리를 재컴파일했다. `nr20-openai-chat-wire.exe model_runtime --include-ignored --test-threads=1`에서 신규 하니스를 포함해 42개 통과, 0개 실패였다. 로그는 `build/rhwp-wrap/nr20-openai-chat-wire.log`이며 SHA-256은 `e857b0d86e0ea94234b942b488532d3a3020fbac6788d3e8d6b633ddee2625f8`이다.

## 사용자 테스트 준비

일반 모드는 업무·채팅 선택, 모델 선택, 외부 전송 확인, 응답 또는 취소 순으로 확인할 수 있다. 이번 하니스는 사용자 키나 외부 연결 없이 승인·직렬화·취소를 재현한다. 편집기 메뉴 동작은 [Win32 메뉴 통합](nr-20-nr-21-win32-integration.md)에서 로컬 더미 제공자로 검증했다.

`a8fd5c80`의 구조 응답 처리와 후속 요청 포트가 통합되면, 같은 테스트 서버에서 허용된 도구 스키마와 정상 호출·거절 응답을 검증할 수 있다. 해당 포트가 합쳐질 때까지 이 하니스의 사용자 테스트 범위는 일반 모드다. 공개 OpenAI 서비스 사용자 검증에는 승인된 API 프로젝트, 모델 및 비용 범위가 필요하다.
