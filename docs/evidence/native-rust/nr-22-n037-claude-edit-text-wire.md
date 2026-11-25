# NR-22 N037 · Claude 요청에서 자료 속 편집 문장의 분리

기준은 9a0289ef6192a571bdd8819e98a48f5bea32058e다. [기존 WinHTTP 모의 요청 검사](../../../apps/editor-native/src/model_runtime/tests.rs)의 공급자별 검사를 재사용해 Claude 한 경로만 실행할 수 있게 했다. 합성 HWPX의 선택 발췌에 role, instructions, tools 및 edit_document 문자열을 넣었다.

로컬 127.0.0.1에서 포착한 POST /v1/messages는 사용자 메시지 한 건과 텍스트 블록 두 개를 포함했다. 첫 블록의 질문은 원문 그대로였다. 두 번째 블록의 참고 데이터에는 승인한 파일명, 둘째 문단과 UTF-8 범위, 발췌 한 건만 들어갔다. 역할·편집·도구 표식은 발췌 문자열에만 남았다. 요청 최상위의 시스템·도구 필드는 없었고 각 텍스트 부분도 지정된 필드만 포함했다.

Windows GNU Rust 1.93.1로 준비 엔진 14adbbf83c779371의 검증된 255패치 캐시와 동일 제품 입력의 기존 래퍼를 재사용했다. 링크 단계 시작 가용 메모리는 2444616 KiB였다. model-loopback-tests를 켜 단일 라이브러리 표적을 직렬 실행했다.

    build/nr22-n037-claude-only/n037.exe claude_approved_document_edit_text_stays_in_reference_string --include-ignored --test-threads=1 --nocapture

1건 통과, 0건 실패, 0.33초. 로그 build/nr22-n037-claude-only/test.log · SHA-256 3EC7ABA24A9BE6AF6DDA0EF27A38718CB89DE0B7BC6B11DD2D03ACF65C1CCF11.

    cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --features model-loopback-tests claude_approved_document_edit_text_stays_in_reference_string -- --include-ignored --test-threads=1 --nocapture

변경은 테스트와 근거에 한정했다. 실제 계정·키·문서, 외부 서버, 다른 공급자 경로 및 실제 모델 해석은 검증 범위 밖이다.
