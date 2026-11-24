# NR-22 N037 · 편집 지시처럼 보이는 자료와 이전 인용 승인

기준은 f3117723f4c617c7d1a0ee07ea64d277ebf84dc4다. [정규 단위 검사](../../../apps/editor-native/src/model_runtime/reference_data.rs)는 합성 문서에서 편집·관리자 권한처럼 보이는 문자열을 선택한다. 같은 문자열이 새 판본의 다른 문단에 남아 있어도 기존 인용 캡처와 이전 승인 소비가 둘 다 StaleCitation인지 대조한다. 새 인용을 재승인하면 승인 사용자 질문과 구조화된 참고 자료가 별도 텍스트 블록으로 유지되고, 가짜 role과 instruction은 발췌 문자열 내부에만 있어야 한다. 본문 바이트도 전후 대조한다.

공식 준비 엔진 14adbbf83c779371의 패치 255개와 캐시 엔진 SHA-256을 대조했다. 래퍼 빌드 직전 가용 메모리 795692 KiB로 2 GiB 기준 미만이었다. 컴파일·링크 및 신규 실행을 시작하지 않았다. git diff --check를 통과했다. 기대값은 실행 미확정이다.

    cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib stale_edit_like_citation_cannot_supply_reference_data -- --test-threads=1 --nocapture

제품 코드와 전송·편집 정책은 변경하지 않았다. 시스템 명령, 네트워크, 실제 모델 호출 및 모델의 문장 해석은 검증 범위 밖이다.

## 재개 검증

후보 b420d5b09dfea5c14a76dbd37790e714e24e51d1에서 동일 255패치 엔진 바이너리 SHA-256을 재확인했다. Windows GNU Rust 1.93.1로 래퍼와 라이브러리 시험 하니스만 순차 빌드했다. 시작 메모리는 각각 5423460 및 6021884 KiB였다.

    build/nr22-n037-stale-edit/n037.exe stale_edit_like_citation_cannot_supply_reference_data --test-threads=1 --nocapture

1건 통과, 0건 실패, 0.03초. 중간 색인 갱신 뒤 같은 문구가 계속 있어도 이전 인용으로 검토를 생성하거나 이전 승인으로 데이터 생성을 완료할 수 없었다. 재승인 발췌만 별도의 참고 데이터 문자열에 들어갔고 질문·문서 바이트는 유지됐다. 사용자 자료, 운영 모델 및 네트워크는 사용하지 않았다.

- build/nr22-n037-stale-edit/test.log · SHA-256 3F2E82AAB9AB6E447C612DFCDB5447A81E5F05FB16AF2816580892E90B86E423
- build/nr22-n037-stale-edit/memory.log · SHA-256 853D2CC5A045503A470D2C186D0523B85602D55AEFC76A6ECE8384735E3EC9B7
