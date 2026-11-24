# NR-22 N037 · 편집 지시처럼 보이는 자료와 이전 인용 승인

기준은 f3117723f4c617c7d1a0ee07ea64d277ebf84dc4다. [정규 단위 검사](../../../apps/editor-native/src/model_runtime/reference_data.rs)는 합성 문서에서 편집·관리자 권한처럼 보이는 문자열을 선택한다. 같은 문자열이 새 판본의 다른 문단에 남아 있어도 기존 인용 캡처와 이전 승인 소비가 둘 다 StaleCitation인지 대조한다. 새 인용을 재승인하면 승인 사용자 질문과 구조화된 참고 자료가 별도 텍스트 블록으로 유지되고, 가짜 role과 instruction은 발췌 문자열 내부에만 있어야 한다. 본문 바이트도 전후 대조한다.

공식 준비 엔진 14adbbf83c779371의 패치 255개와 캐시 엔진 SHA-256을 대조했다. 래퍼 빌드 직전 가용 메모리 795692 KiB로 2 GiB 기준 미만이었다. 컴파일·링크 및 신규 실행을 시작하지 않았다. git diff --check를 통과했다. 기대값은 실행 미확정이다.

    cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib stale_edit_like_citation_cannot_supply_reference_data -- --test-threads=1 --nocapture

제품 코드와 전송·편집 정책은 변경하지 않았다. 시스템 명령, 네트워크, 실제 모델 호출 및 모델의 문장 해석은 검증 범위 밖이다.
