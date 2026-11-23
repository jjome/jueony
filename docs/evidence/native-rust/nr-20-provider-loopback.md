# NR-20 Windows 제공자 합성 회귀

대상은 G074–G078과 R09의 제공자 어댑터 및 전송 계층이다. 루프백 서버가 합성 키와 합성 요청만 받는다.

| 제공자 | 정상 요청에서 확인하는 항목 | 합성 제공자 거절 |
| --- | --- | --- |
| GPT | Responses 경로, 선택 모델, Bearer 헤더, 한글 입력 | 메시지의 `refusal` |
| Claude | Messages 경로, 선택 모델, API 버전과 키 헤더 | `stop_reason=refusal`이면 부분 텍스트도 폐기 |
| Gemini | 검증된 모델의 GenerateContent 경로, Google 키 헤더 | `promptFeedback.blockReason=SAFETY`, `finishReason=SPII` |
| HyperCLOVA X | v3 모델별 경로와 요청 한도, 단일 Bearer 헤더 | 응답 필터가 표시한 제한 |

네 제공자에서 HTTP 401·403은 `Authentication`, 429는 `RateLimited`, 451은 `HttpStatus(451)`로 전달한다. 이 상태들과 503에서 서버의 본문을 표시하지 않으며 302는 따라가지 않는다. 응답 본문 수신 중 취소 및 기한 초과는 각각 `Cancelled`, `TimedOut`으로 반환하고 루프백 연결을 닫는다. 이 검사는 HTTP 451 제한 처리와 제공자별 거절 형식을 합성한다. 실제 약관 적용 여부와 계정·기관별 허용 범위는 감독자의 자격 및 범위 확인 후 검증한다.

검증된 고정 엔진과 Windows GNU Rust 도구가 준비된 worktree에서 실행한다.
준비 매니페스트의 원본 커밋은 `1a76570e833917d15817415a53c09ad61ab3203f`다. 작업 트리의 패치 253개 이름·SHA-256과 빌드 스크립트로 계산한 소스 ID `1bf746d86ab660f6`가 일치했다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/nr20-target --target x86_64-pc-windows-gnu --lib --features model-loopback-tests model_runtime -- --include-ignored
```

실계정 호출(N025–N028), 브라우저 인증(N024), 기관 폐쇄망(N045)과 업무 채팅 통합은 별도 범위다.

## 2026-11-24 실행 결과

격리 Cargo 대상의 의존성 재컴파일이 지연되어 Rust 1.93.1 GNU에서 기준 작업 폴더의 기존 Cargo 지문과 일치하는 의존성 바이너리를 읽고, 이 worktree의 `apps/editor-native/src/lib.rs`를 `rustc --test`와 `model-loopback-tests` 기능으로 다시 컴파일했다. `./build/rhwp-wrap/nr20-cached-test.exe model_runtime --include-ignored`를 Windows 루프백 허용 상태에서 실행해 34개 모두 통과했다. 제한 샌드박스의 첫 실행에서는 22개 통과, 소켓 연결이 필요한 12개 실패였다.

통과 로그는 `build/rhwp-wrap/nr20-winhttp-test.log`에 있으며 SHA-256은 `97ac26d78d306c5af11265c8f59d3f90b970d02813add275eeda14fb1891d5e0`이다.
