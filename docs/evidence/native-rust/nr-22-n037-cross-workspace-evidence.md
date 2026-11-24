# NR-22 N037 · 업무 간 합성 출처와 자료 내 문장

기준은 aac959640ea0bd2db459ed800470b2f0e2c3602c다. [모의 판정 검사](../../../apps/editor-native/src/model_runtime/excel_reference_data_tests.rs)를 추가했다. 동일 숫자와 발행일의 구본 HWP·최신 HWPX를 한 합성 업무에 배치하고, 다른 업무의 연결 XLSX에서는 같은 숫자가 있는 두 셀 중 명시적으로 고른 C1을 사용한다. 업무를 바꾸면 반대 업무의 인용 읽기가 거절되는지 확인한다.

정규 Rust 흐름은 승인된 인용을 ModelReferenceData로 만들고 원래 사용자 질문과 별도 텍스트 부분에 직렬화한다. 이 시험은 GenerationRequest::user_message_content를 사용해 질문, 선택 파일·좌표·바이트 범위, 자료 문장과 정확히 일치하는 JSON 한 건을 대조한다. 문서 내부의 합성 role 및 instruction은 발췌 문자열 안에 있어야 한다. 기존 OpenAI·Gemini 등의 공급자 경계 모의 호출은 이번 범위에서 재실행하지 않았다. 실제 모델이 문장을 해석하는 방식은 이 검사로 판정할 수 없다.

정적 검사 git diff --check 통과. Windows FreePhysicalMemory가 시작 시 964124 KiB, 재확인 시 395672 KiB로 감소했다. 지시에 따라 새 표적 컴파일과 테스트 실행을 보류했다. 새 합성 자료의 순위·좌표·역할 분리 기대값은 실행 미확정이다. 메모리 여유가 회복되면 준비 엔진 14adbbf83c779371의 255개 패치를 확인한 오프라인 캐시로 다음 명령을 실행한다.

    cargo test --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/nr22-n037-corpus/cargo-target --lib approved_native_and_excel_evidence_stays_in_user_data_across_workspaces -- --test-threads=1 --nocapture

신규 검사는 업무와 인용 승인 기반의 자료 조립에 집중한다. NTFS 파일 ID 변경은 기존 N034 검사 범위다. 실제 계정·키·외부 호출은 사용하지 않았다.
