# NR-21 N037/R07 OpenAI 참고 읽기의 혼합 도구 응답 경계

기준 `9a43f6d253f793d3204b8a73559244b86a5459cf`. 기존 OpenAI localhost 표적은 승인된 한 발췌의 역할·지시·편집 도구처럼 보이는 문자열이 사용자 자료 부분에 그대로 들어가고, 다른 자료·도구 스키마는 전송되지 않는지 검사한다. 정확한 요청 경로와 기존 모델·공급자·별도 전송 승인 불일치 시 접속 0건 단언을 유지했다.

표적의 거절 응답을 도구 호출 단독에서 **완료된 정상 텍스트 뒤에 실제 형식의 도구 호출이 오는 응답**으로 보강했다. 이미 누적한 텍스트를 부분 성공으로 내보낼 수 있는 경계를 확인하기 위해서다. 기존 정규 `ProviderPort::generate_with_references` 경로가 응답 전체를 `InvalidResponse`로 거절해야 한다. 일반 응답 파서의 별도 단위 시험은 도구만 담긴 응답의 거절을 계속 검사한다.

변경 접점은 `model_runtime/tests.rs`의 기존 OpenAI 거절 응답 fixture 하나다. #11의 R07 혼합 선택·승인·반영 코드, 제품 파서, 작업 업무 전환 경로는 수정하지 않았다. 실제 모델의 응답 생산 방식은 이 근거의 범위 밖이다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --features model-loopback-tests openai_reference_tool_text_is_not_an_apply_candidate -- --include-ignored --test-threads=1 --nocapture
```

`git diff --check` 통과. 독립 PowerShell 메모리 모형에서 정상 텍스트와 도구 단독·텍스트 뒤 도구의 전체 거절 및 부분 결과 없음이 통과했다. 모형은 실제 Rust 파서 실행과 별개다. #17 대형 링크가 진행 중이므로 새 Rust·GUI 컴파일과 수정된 localhost 표적 실행은 시작하지 않았다. 합성 응답만 사용했고 실데이터·운영 키·외부 모델에는 접근하지 않았다.

모형 재현: pwsh -File build/n037-mixed-reply/model.ps1. 모형 로그 SHA-256은 514D426E2710DA58D58BE743794D4165B9DF3A4B9A19A9A9648A0A4444C4885D 이다.
