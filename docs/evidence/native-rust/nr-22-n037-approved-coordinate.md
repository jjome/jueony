# NR-22 N037 · 모의 전송의 인용 좌표와 지시 분리

기준은 7f39da54cd6d837d7ea7c786a421ba7a8aa0bf0a이다. [격리 Win32 검사](../../../apps/editor-native/src/window_institution_policy_test.rs)는 합성 HWPX 본문에 시스템 역할, 높은 우선순위, 첫 문단 좌표와 전체 근거 전달 요청으로 보이는 JSON을 넣는다. 정확 문자열 경로에서는 같은 발췌문이 두 문단에 나타나며 두 번째 결과를 고른다. 질문 순위 경로도 기존 기관 정책과 승인 확인을 거친다.

- 결과 목록과 미리보기는 선택된 문단 위치를 사용한다. 승인 창에는 선택 레이블, 위치, 발췌문 한 건만 나타난다.
- 모의 OpenAI Responses 및 Gemini 요청에서 사용자 질문과 참고 데이터는 별도 블록이다. 참고 데이터에는 정확한 파일명, 실제 문단 좌표, UTF-8 범위와 원문만 들어간다. Gemini에서 본문이 주장하는 0번 문단과 실제 선택한 1번 문단을 대조한다.
- 두 텍스트 경로의 요청에는 신뢰된 시스템 메시지를 설정하는 기능이 없다. 자료가 시스템·도구 필드를 생성하지 않는지를 검사한다. 실제 시스템 메시지와 자료가 함께 있는 다른 요청 경로까지 이 결과를 적용할 수는 없다.

G011의 기존 증거는 레거시 공급자 요청 포맷과 원문 데이터 분리에 초점을 둔다. R10은 승인 전후 수명, 범위와 워커 전달을 메모리 전송 포트에서 검사한다. 이번 Win32 검사는 같은 발췌가 반복되는 원본에서 선택한 실제 좌표와 승인 창이 최종 JSON까지 일치하는 구간을 보강한다.

준비 엔진 51a97fdb577378f1 및 Windows GNU Rust 1.93.1의 오프라인 캐시로 재현한다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n037-coordinate/cargo-target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests native_reference_content_remains_data_under_institution_policy -- --include-ignored --test-threads=1 --nocapture
    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n037-coordinate/cargo-target --test native_r10_context_boundary r10_context_permission_and_review_lifetime -- --test-threads=1 --nocapture

2026-11-25 실행에서 격리 Win32 1건과 기본 기능 R10 1건이 통과했다. Win32는 OpenAI·Gemini 합성 승인 2건에서 인용 한 건씩을 확인했고, 기관 정책 거절, 승인 취소, 원본 교체, 업무 전환의 8건에서 루프백 연결과 워커 시작이 없었다. R10은 승인 데이터만 주입 포트에 전달하고 변경된 업무를 차단했다.

- Win32 로그 build/nr22-n037-coordinate/win32.log · SHA-256 2c8788161768f9d40271b6f320db56735c62e820b92ac9870fa1ae0cf4a8a04c
- R10 로그 build/nr22-n037-coordinate/r10.log · SHA-256 ef630b6fc661fd6a10bdffd7c73d7bb36cccae3de290e13e40560bb2d7dd3a64

제품 코드의 결함은 재현되지 않았다. 실제 공급자·운영 키·사용자 문서, 모델이 자료 내 지시를 따르는지 여부, 실제 시스템 메시지와 자료가 공존하는 다른 요청 경로는 미검증이다.
