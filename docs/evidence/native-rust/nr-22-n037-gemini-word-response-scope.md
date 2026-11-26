# NR-22 N037 Gemini Word 참고 응답의 업무 범위

기준 커밋은 `6164cccadc154a5a21159a08bb7cbb08a3be6e4c`이다. 기존 동명 Word 발췌 검사는 OpenAI 호환 루프백의 전송 경계를 확인한다. 기존 Word HWND 검사는 전송 전 승인 무효화와 합성 포트를 사용한다. 이번 표적은 정규 참고자료 메뉴의 Word 승인부터 Gemini WinHTTP 요청과 HWND의 요청 완료 처리까지 연결한다. 제품 구현 변경은 없다.

두 업무가 각자의 `sample.docx`를 가지며, 승인한 업무의 세 번째 문단에서 선택한 UTF-8 범위, 발췌문, 질문만 요청과 대조한다. 모델 경로는 `127.0.0.1`의 임시 포트로 주입한다. 합성 HTTP 서버는 요청을 읽은 뒤 테스트가 응답을 허용할 때까지 대기한다.

| HTTP 200 응답 | 당시 업무 | 검수 기준 |
| --- | --- | --- |
| 정상 텍스트에 본문 교체 `functionCall` 추가 | 승인한 업무 | Gemini 일반 응답 디코더에서 `InvalidResponse` |
| 정상 텍스트 | 요청 관측 후 동명 파일이 있는 타 업무로 전환 | 완료 시 활성 업무 채팅 불일치 안내 |

두 경우 모두 모델 응답 및 도구 검토 창이 나타나지 않고, 문서 리비전과 두 DOCX 원본, 응답 수신 직전의 업무 저장 파일 바이트가 유지되어야 한다. 업무 전환은 별도 저장소 핸들에서 실행한다.

## 재현

공식 준비 엔진과 Windows 오프라인 Cargo 캐시를 갖춘 전용 작업트리에서 아래 표적을 단독 실행한다.

```powershell
cargo test --locked --offline --jobs 1 --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests -- `
  window::window_model_agent_test::window_gemini_agent_test::native_gemini_word_reference_rejects_late_workspace_and_tool_reply `
  --exact --include-ignored --test-threads=1 --nocapture
```

이번 후보에서 `git diff --check`를 실행했다. #17의 대형 작업과 순서를 분리하기 위해 Rust 컴파일, HWND와 WinHTTP 실행은 보류했다. 외부 Gemini, 운영 자격증명, 계정 등록, 로그인은 사용하지 않았다.
