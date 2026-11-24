# NR-21 G086 사용량과 한도 해석

기준 `4aa5ec852bf71b413365c82cd7752783603e024d`. OpenAI 텍스트 응답 어댑터의 새 `generate_with_usage`는 기존 결과와 함께 공급자가 보고한 입력·출력 토큰 수를 선택적으로 반환한다. `usage` 누락과 null은 미제공, 잘못된 필드·음수·분수·범위 초과·합계 불일치는 잘못된 값이다. 유효한 0도 보고된 값으로 유지한다. 기존 공급자 호출 계약은 기존 결과만 반환하며 사용량 해석 실패는 정상 텍스트 결과를 실패로 바꾸지 않는다. 이 API는 유효한 완료 텍스트 응답에만 사용량을 함께 반환한다.

G086 기존 한도는 공통 함수로 이동했다. 허용 호출 수, 누적 입력 문자, 시간 종료를 구분하는 `CandidateRunEnd`를 반환하며 기존 작업의 사용자 알림 매핑은 유지한다. 취소·오래된 대상·공급자 실패는 기존 경로에서 처리한다. 동의 화면, 채팅 기록, 공급자 연결 설정이나 영속 저장 형식은 변경하지 않았다.

가용 메모리가 2 GiB 미만이었다. 캐시의 Windows GNU Rust 1.93.1과 `serde_json`을 사용해 실제 `candidate_observation.rs`를 가져오는 소형 시험 루트만 링크했다. 두 단위 시험이 통과했다. 일반 앱·OpenAI 어댑터 전체는 소스 대조만 했고 외부 호출은 실행하지 않았다.

```powershell
& $rustc --edition 2024 --target x86_64-pc-windows-gnu --test $smallTestRoot `
  -L "dependency=$cachedDeps" --extern "serde_json=$cachedSerdeJson" `
  -C "linker=$mingw" -o $smallTestExe
& $smallTestExe --test-threads=1
```

시험 루트와 로그는 `build/rhwp-wrap/n045-app/g086-usage-contract`의 `test_root.rs`, `build.log`, `tests.log`에 있다.

## 87c71f8a 이식 검증

기준 `87c71f8a34c4b402af26a86a91329b535f77951f`에서 기존 255패치 엔진 Windows GNU 캐시로 라이브러리 표적만 링크했다. 표준 OpenAI 텍스트 어댑터의 localhost WinHTTP가 동일한 응답 텍스트를 유지하며 사용량 보고·누락·잘못된 값을 구분하는 세 합성 응답을 통과했다. 기존 텍스트 호출 및 한도 단위 검사도 통과했다. 일반 오프라인 `--bin` 검사도 통과했다. 실제 공급자나 동의·기록 API는 사용하지 않았다.

```powershell
& $testBinary --ignored openai_text_usage_distinguishes_reported_missing_and_malformed --test-threads=1
& $testBinary --ignored selected_model_bearer_and_korean_prompt_cross_real_winhttp --test-threads=1
& $testBinary candidate_observation::tests --test-threads=1
cargo check --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native
```

`build/rhwp-wrap/n045-app/g086-usage-verified`에 `build-lib-test.ps1`, `loopback.log`, `legacy-loopback.log`, `unit.log`, `cargo-check.log`가 있다.
