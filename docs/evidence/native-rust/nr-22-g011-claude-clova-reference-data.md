# NR-22 G011 · Claude와 HyperCLOVA의 승인 자료 분리

기준은 c3a3efbd3335d2613b5775719bcba6f52cc4d00a다. [승인 자료 합성 파일](../../../apps/editor-native/src/model_runtime/reference_data.rs)은 역할·지시를 흉내 낸 문자열을 두 문단에 넣고, 두 번째 문단에서 찾은 발췌 한 건만 승인한다. 검토 레이블은 시스템을 흉내 낸 합성 파일명이고 미선택 문단에는 별도 표식이 있다.

[전송 검사](../../../apps/editor-native/src/model_runtime/tests.rs)는 Claude Messages와 HyperCLOVA Chat Completions의 로컬 WinHTTP 요청에 사용자 메시지 한 건과 서로 분리된 질문·자료 블록 두 개가 있는지 대조한다. JSON 자료 블록 전체를 비교해 파일명, 둘째 문단의 0 기반 좌표 1, UTF-8 범위와 정확한 발췌만 포함되는지 확인한다. 질문은 승인된 원문 그대로이며, 자료 안의 role·instructions와 파일명의 우선순위 표식은 시스템·도구 필드를 만들지 않는다. 기존 OpenAI와 Gemini도 같은 시험에서 대조한다.

Windows GNU Rust 1.93.1로 변경된 fixture와 모의 전송 검사를 기존 고정 통합 라이브러리에 연결했다. 캐시 기준 61e6d138과 배정 기준 사이에서 해당 모델 텍스트 요청·참고 승인·색인 소스의 차이는 없었다. 표적 하니스는 실제 127.0.0.1 루프백과 합성 키를 사용한다. 비공개 WinHTTP 콜백 버퍼 계측은 정규 검사에만 남아 있다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-g011/cargo-target --lib --features model-loopback-tests approved_citation_stays_in_a_separate_user_data_block_at_all_four_providers -- --include-ignored --test-threads=1 --nocapture

이 경로는 신뢰된 시스템 메시지를 설정하지 않는다. 실제 시스템 메시지가 있는 다른 경로, 레거시의 다섯 번째 연결 방식, 외부 모델과 응답 품질은 미검증이다.

Windows 표적 하니스 g011.exe --test-threads=1 --nocapture: 1건 통과, 공급자 모의 요청 4건. 실행 로그 build/nr22-g011/test.log · SHA-256 DA95B7630AAD8368DA4FAAAB6F0FFA10944AC82A4D3AB5ED026F183F473EEF3D. 변경은 회귀 테스트와 근거에 한정했다.
