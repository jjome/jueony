# NR-22 N037 · OpenAI Responses 참고 데이터와 도구 응답 구분

기준은 a7b81141f55beab7a75eb11c9c9d5147ac123ee5다. [기존 localhost 시험](../../../apps/editor-native/src/model_runtime/tests.rs)의 승인 인용과 요청 관찰 경로를 재사용해 OpenAI Responses만 실행하는 단일 검사를 추가했다. 제품 코드 변경은 없다.

검사는 모의 역할·편집 지시·도구 표식이 승인 참고 문자열에만 있으며 최종 요청에 사용자 역할 외 메시지와 최상위 도구 사양이 없는지 대조한다. localhost 서버가 도구 호출만 담은 응답을 돌려주면 일반 참고 텍스트 경로는 InvalidResponse를 반환해야 한다. 모델 또는 공급자와 맞지 않는 승인과 별도 전송 동의가 없는 요청은 기존 비차단 localhost 청취 소켓으로 연결 0건을 대조한다.

git diff --check는 통과했다. 가용 메모리는 1332504 KiB에서 1336468 KiB로 확인됐으며 2 GiB 미만으로 새 링크와 실행을 보류했다. 실행 결과는 미확정이다. 가용 메모리가 확보되면 검증된 준비 엔진 14adbbf83c779371의 255패치 캐시에서 다음을 실행한다.

    cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --features model-loopback-tests openai_reference_tool_text_is_not_an_apply_candidate -- --include-ignored --test-threads=1 --nocapture

실제 모델·외부 키·사용자 문서를 사용하지 않았다. 별도 편집 후보 모드와 실제 편집 적용은 범위 밖이다.

## 재개 검증

후보 a5cbeb2f3ef037eec01d97f1d5a404ab6b340b73의 단일 검사만 실행했다. 준비 엔진 14adbbf83c779371의 패치 255개와 엔진 바이너리 SHA-256을 대조했다. Windows GNU Rust 1.93.1로 래퍼와 라이브러리 시험을 직렬로 빌드했고, 단계 시작 메모리는 3987276 및 3580208 KiB였다.

    build/nr22-n037-openai-only/n037.exe openai_reference_tool_text_is_not_an_apply_candidate --include-ignored --test-threads=1 --nocapture

1건 통과, 0.11초. 합성 사용자 질문은 그대로였고 승인 발췌는 단일 사용자 메시지의 참고 문자열에만 있었다. 자료의 역할 및 도구 표식은 상위 요청 권한 필드에 나타나지 않았다. 승인 바인딩 불일치 또는 전송 동의 누락 시 localhost 연결은 0건이었다.

- build/nr22-n037-openai-only/test.log · SHA-256 E516AA2CE8EEDF393780E7D4050C96B9478082061DAF761E0BB63F9F3515F499
- build/nr22-n037-openai-only/memory.log · SHA-256 431DE2EF9307F355FC9B0579C0DB9ED86EEB819B7FE01CAFB88696F339C8646E
