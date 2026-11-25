# NR-22 G011 · OpenAI 호환 로컬 채팅 포트

기준 `257c987d761fe9261f8da45f8d8b16f4dcbf76e2`. 레거시 `3c35a1e87:apps/launcher/providers/openai-compatible.mjs`의 Chat Completions는 모델 ID, 비스트리밍 메시지, 선택적 Bearer 인증과 리디렉션 거부를 사용한다. [G011 기록](../../147-checklist-completion.md#L315)에는 레거시 조회 뒤 도구 결과도 있다. [NR-20 계획](../../149-native-rust-work-plan.md#L103)의 기관 폐쇄망 연결과 별개로, 이번 실행은 단일 Windows 호스트의 합성 서비스다.

`ModelSelection::openai_compatible_loopback`에 모델과 명시적인 0이 아닌 포트를 넘기면 검토 주소는 고정된 `http://127.0.0.1:<port>/v1/chat/completions`이다. 호출자는 사용자 확인 후 `NetworkConsent`와 선택적으로 검증한 `ModelReferenceData`를 `OpenAiCompatibleLoopback::generate`에 넘긴다. 두 승인 모두 선택한 모델과 포트에 묶인다. 포트는 입력 URL을 조합하지 않으며 WinHTTP는 프록시·쿠키·자동 인증과 리디렉션을 금지한다. 로컬 송신은 키를 받지 않는다.

요청은 사용자 역할 하나와 일반 텍스트 또는 승인된 발췌의 텍스트 블록으로 구성된다. 결과는 단일 완료 텍스트이며 실행 후보를 반환하지 않는다. 기관 관리 디스패치, 키 보관과 저장 채팅 설정에서는 로컬 선택을 거절한다. 실제 Win32 포트 입력·승인 화면과 일반 채팅 작업자의 분기는 후속 진입점이다. UI 연결 시 관리 정책 확인과 프로필·업무·채팅의 기존 승인 재확인을 먼저 적용해야 한다.

Windows GNU Rust 1.93.1 표적 명령은 기존 동일 Cargo.lock과 준비 엔진을 사용하는 격리 라이브러리 매니페스트에서 실행한다. 엔진의 `.jueony-prepared.json` SHA-256은 `2383ac127805aca0a183ff12d37e490f75a92194586ce97ea3b3557111371611`이다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path build/nr22-n033-c13a/Cargo.toml --target x86_64-pc-windows-gnu --lib --features model-loopback-tests -- openai_compatible_loopback_binds_port_and_sends_only_approved_references approved_citation_stays_in_a_separate_user_data_block_at_all_four_providers --ignored --test-threads=1
```

회귀는 실제 HWP·HWPX 인덱스에서 선택한 정확한 발췌만 보내는지 확인한다. 다른 포트에서는 이전 연결 승인과 인용 승인을 각각 거절하며, 두 번째 로컬 리스너는 리디렉션과 잘못된 승인 모두에서 연결을 받지 않아야 한다.

기본 샌드박스에서는 리스너가 연결을 받지 못해 첫 실행이 시간 초과됐다. 허용된 로컬 소켓 환경에서 같은 바이너리를 다시 실행해 새 어댑터와 기존 네 어댑터의 전송 회귀 2건이 통과했다. 주소·채팅 설정·기관 정책·격리 DPAPI 단위 검사도 18건 통과했다. 로그는 `build/nr22-g011-loopback`에 있다. `loopback-localhost.log` SHA-256은 `a341f5241f0f4053986a485479a31eaed9e8d3b06cd19e50f3c59103f1a1ec0e`다.

`cargo check --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native`에서 일반 채팅 작업자의 미지원 분기 오류 타입을 수정한 뒤 통과했다. `product-check-final.log` SHA-256은 `73399be33b5f7afdc802067de15003dcda53cd99104f98f4e048da37b2f9483b`다. 이 수정은 바이너리 분기에만 적용되어 앞선 라이브러리 시험 입력과 코드에 영향이 없다.
