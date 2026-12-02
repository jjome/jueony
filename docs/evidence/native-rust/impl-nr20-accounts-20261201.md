# NR-20 계정 연결·실계정 하네스와 NR-22 N037 구현 기록 (2026-12-01)

브랜치 `claude/nr20-accounts-5d1651`, 기준 `e9481b385`. 이 세션은 지시에 따라 `cargo` 빌드·검사·시험, `Build-RhwpWrap.ps1`, Windows GUI 시험을 실행하지 않았다. 외부 서비스에 요청을 보내지 않았고 실제 자격증명을 읽거나 쓰지 않았다. 시험 값은 모두 합성 값이다.

실행한 확인은 세 가지다. 바꾼 Rust 파일 전부를 `rustc -Z parse-crate-root-only`로 구문 검사해 통과했다. 이는 타입·이름 검사가 아니다. PowerShell 파서로 실행 스크립트를 검사해 통과했다. `node scripts/evaluate-native-model-grounding.mjs --self-test`를 공유 `.tools`의 Node 24로 실행해 통과했다(시료 17건, 부정 답 10건, 긍정 변형 5건, 집계).

| ID | 상태 | 남은 것 |
| --- | --- | --- |
| N024 | 구현 완료, 합본 빌드·시험과 실계정 검증 대기 | 실제 Google 등록 프로젝트에서 동의·취소·토큰 교체·재실행·철회와 자격증명 로그 제거 확인. 메뉴 흐름의 Win32 격리 시험은 쓰지 않았다. |
| N025 | 하네스 준비, 외부 환경(OpenAI 실계정) 필요 | 아래 절차로 실행 |
| N026 | 하네스 준비, 외부 환경(Claude 실계정) 필요 | 아래 절차로 실행 |
| N027 | 하네스 준비, 외부 환경(Gemini 실계정) 필요 | 아래 절차로 실행 |
| N028 | 하네스 준비, 외부 환경(기관망·기관 HyperCLOVA X 권한) 필요 | 아래 절차로 실행. 기관이 승인한 주소가 `clovastudio.stream.ntruss.com`이 아니면 어댑터가 닿지 않는다(못 끝낸 것 참고). |
| N037 | 하네스 준비, 외부 환경(실제 모델) 필요 | 모델별 실행과 비교표 작성 |

## 커밋

| 커밋 | 내용 |
| --- | --- |
| `5f649e498` | N024 Google 데스크톱 계정 연결, 고정 주소 폼 전송, 등록별 DPAPI 기록, 메뉴 두 개 |
| `4de227eee` | N024 창 스레드에서 네트워크를 기다리지 않는 갱신, 기관 정책 환경의 계정 미사용 |
| `f79a9698c` | N025~N028 실계정 하네스, 실패 분류, 요청 ID 기록, 실행 스크립트 |
| `3d3e45d87` | N037 시료·채점기·비교 스크립트, 스크립트 `-Suite grounding` |
| `4f4c0e9d1` | 메뉴 ID를 2241·2242로 이동 |

## N024 브라우저 인증 링크 기반 계정 연결

지원되는 제공자 인증을 확인했다. 설치형 앱의 브라우저 인증을 공식 지원하는 곳은 Google(Gemini)이다. OpenAI·HyperCLOVA X는 API 키 방식이고, Claude Platform OAuth는 등록된 조직 앱과 서명된 클라이언트 증명이 필요한 조직 연동이라 개인 데스크톱 앱 흐름이 아니다([기존 판정](n024-windows-auth-dpapi-c52bc7f6.md)). 세 공급자는 기존 DPAPI API 키 저장을 그대로 쓴다.

구현한 흐름은 다음과 같다.

1. 등록: `JUEONY_GOOGLE_DESKTOP_REGISTRATION`이 가리키는 절대 경로의 JSON을 읽는다. `{client_id, project, client_secret}` 형식과 Google Cloud 콘솔이 내려 주는 데스크톱 클라이언트 파일(`installed`)을 받는다. 다른 인증 서버 주소가 적힌 파일과 16 KiB 초과 파일은 거절한다. 기존 `check_desktop_registration`(ID·프로젝트 형식)을 그대로 쓴다.
2. 메뉴 `AI › Gemini Google 계정 연결…`: 입력 조합·다른 대화상자·진행 중 요청을 확인하고, 등록 앱·할당량 프로젝트·요청 권한·네 주소(동의, 토큰, 철회, Gemini API)를 보여 주는 확인 창을 띄운다. 승인 뒤 탭·업무가 바뀌지 않았으면 127.0.0.1 일회용 수신 포트를 열고(기존 PKCE·state 콜백 코드) 고정 Google 동의 주소만 기본 브라우저로 연다. `access_type=offline&prompt=consent`를 붙여 갱신 권한을 받는다.
3. 작업 스레드가 돌아온 code를 `https://oauth2.googleapis.com/token`에 한 번 교환한다. 새 WinHTTP 폼 전송(`google_oauth_transport.rs`)은 토큰·철회 두 고정 주소만 쓰고, 주소 이동·쿠키·자동 인증을 끄며 응답을 8 KiB까지 읽는다. 오류 응답 문구는 화면에 싣지 않고 `invalid_grant`·`invalid_client`만 분류한다. 요청한 권한이 빠진 응답은 거절한다.
4. 창 스레드가 200 ms 타이머로 완료를 보고, 시작한 창·탭·업무가 그대로이고 저장소 암호문 지문이 시작 때와 같을 때만 등록별 DPAPI 파일(`google-desktop-account-v2-<SHA-256>.dpapi`)에 원자적으로 게시한다. 연결이 취소되거나 탭·업무·등록 슬롯이 바뀌면 받은 토큰을 폐기하고 기존 승인을 유지한다. 명시적으로 확인한 연결 해제만 Google에 철회를 요청한다.
5. 같은 메뉴를 다시 고르면 진행 중 작업을 취소할지 묻는다. 3분이 지나면 시간 초과로 닫힌다. 창이 닫히면 작업을 취소한다.
6. Gemini 요청: 저장된 Gemini API 키가 우선이다. 키가 없고 계정이 연결돼 있으면 `Authorization: Bearer`와 `x-goog-user-project`를 보낸다. 창 스레드는 유효 기간만 확인한다. 만료 5분 전부터는(에이전트 실행 최대 180초를 덮는 여유) 작업 스레드 하나가 refresh token으로 갱신해 저장하고, 사용자는 다시 요청한다. 갱신 실패는 다음 요청에서 한 번 보인다. 계정 토큰은 API 키 슬롯(`set`, 이전 키 가져오기의 `set_if_absent`)에 쓸 수 없고, 창의 세션 키 목록에서 다시 쓰지 않는다(일반 요청, 수동 매크로, 에이전트 실행). 기관 전송 정책(`JUEONY_INSTITUTION_POLICY`)이 있으면 연결·갱신·사용을 모두 하지 않는다.
7. 메뉴 `AI › Gemini Google 계정 연결 해제…`: Google 철회 응답(2xx 또는 `invalid_token`)을 확인한 뒤 기록을 지운다. 철회를 확인하지 못했거나 기록을 이 Windows 계정에서 열 수 없으면 이 PC의 기록만 지울지 묻고, Google 계정 보안 설정에서 직접 철회하라고 안내한다.

바꾼 파일

- 새 파일: `apps/editor-native/src/model_runtime/google_account.rs`, `google_account_tests.rs`, `google_oauth_transport.rs`, `response_observation.rs`(N025~N028과 공유), `src/model_credentials_google_account.rs`, `src/model_job_google_account.rs`, `src/window_google_account.rs`, `.dosa/model_runtime/google_account.md`.
- 기존 파일: `model_runtime/mod.rs`(모듈 선언, `ApiKey`에 비공개 둘째 필드·`is_account_access`), `model_runtime/winhttp.rs`(모듈 선언, Gemini 계정 헤더, 응답 관측 훅 두 줄), `model_runtime/google_desktop_oauth.rs`(`start_registered`, 브라우저 안내 페이지), `model_runtime/google_desktop_registration.rs`(`matches`를 시험 전용으로), `model_credentials.rs`(계정 토큰의 키 슬롯 저장 거절, 모듈 선언), `model_job.rs`(`load_saved_key`의 Gemini 계정 대체, 모듈 선언), `window.rs`, `window_manual_macro_model.rs`, `document_menu.rs`, `.dosa/model_credentials.md`, `.dosa/model_runtime/winhttp.md`.
- 공개 경계: `ProviderPort`·`ModelSelection`·`GenerationRequest` 등 기존 trait·타입 이름은 바꾸지 않았다. `ApiKey`는 tuple 필드가 비공개라 외부 생성 코드가 없고, 메서드 `is_account_access`만 추가했다.

합본 빌드에서 실행할 시험

- 기본(`cargo test --manifest-path apps/editor-native/Cargo.toml --lib`): `model_runtime::google_account::tests::{registration_accepts_the_small_form_and_the_console_download, registration_rejects_other_servers_bad_identifiers_and_unknown_fields, registration_file_must_be_an_absolute_bounded_path, form_fields_are_percent_encoded_and_the_client_secret_is_optional, token_reply_requires_bearer_lease_and_the_requested_scope, token_rejections_are_classified_without_echoing_the_server_text, every_failure_has_a_message_without_configuration_or_token_text, connection_never_starts_under_a_policy_or_without_approval, stored_access_is_served_from_the_lease_without_any_network_use, window_lease_check_never_renews_and_names_what_is_needed, consent_destinations_match_the_fixed_transport_routes}`
- 기본: `model_runtime::model_credentials::google_account_store::tests::{google_account_record_round_trips_encrypted_and_restores_after_reopen, google_account_access_is_usable_only_inside_its_lease, google_account_slots_are_registration_bound_and_preserve_provider_keys, google_account_late_result_cannot_replace_or_remove_a_newer_connection, google_account_record_rejects_malformed_values_before_protection, google_account_decode_accepts_only_the_canonical_record_layout, google_account_damaged_slot_is_kept_until_the_user_removes_it, provider_key_slot_refuses_a_connected_account_access_token}`
- 기본: `model_runtime::winhttp::google_oauth_transport::tests::oauth_routes_are_the_two_fixed_google_destinations`. `google_desktop_oauth`·`google_desktop_registration`가 이제 항상 컴파일되므로 `registration_gate_fails_closed_before_callback_resources`와 등록 시험 3건도 기본 실행에 들어간다.
- 루프백(`--lib --features model-loopback-tests -- --ignored google_account`): `model_runtime::google_account::tests::loopback::{browser_consent_is_exchanged_once_with_pkce_and_stored_under_dpapi, denied_cancelled_and_rejected_attempts_return_no_record, lapsed_access_is_renewed_rotated_and_saved_once, withdrawn_grant_keeps_the_record_and_asks_for_the_browser_again, revocation_names_the_grant_and_accepts_an_already_invalid_token, redirects_and_oversized_replies_from_the_token_route_are_refused}`, `google_oauth_transport::tests::loopback_stand_in_keeps_the_official_path`
- bin(`--bin jueony-editor-native window_google_account`): `window::window_google_account::tests::{connection_review_names_every_destination_and_no_secret, browser_launch_refuses_anything_but_the_fixed_consent_address, retiring_a_window_without_an_attempt_is_a_no_op}`
- 실계정(아래 절차): `tests/live_provider_accounts.rs`의 `n024_google_account_lease_replacement_reopen_and_revocation`

## N025~N028 실계정·기관망 하네스

- `model_runtime/live_diagnostics.rs`: 실패를 인증 실패(401), 권한 없음(403), 할당량(402·429), 모델 없음(404), 망 차단(WinHTTP 이름 해석·연결·TLS), 시간 초과, 취소, 공급자 장애(5xx), 기타 거절, 응답 해석 불가, 로컬 설정으로 나누고 각 분류에 점검 안내를 붙인다. HyperCLOVA X의 다섯 자리 상태 코드는 앞 세 자리를 HTTP 상태로 본다.
- `winhttp/response_observation.rs`: 검수 실행이 켠 스레드에서만 HTTP 상태, 요청 ID 헤더(`x-request-id`, `request-id`, `x-goog-request-id`, CLOVA Studio 요청 ID 후보), 응답 본문 식별자(`id`, `responseId`)를 남긴다. 제품 요청 경로는 켜지 않는다.
- `tests/live_provider_accounts.rs`: 공급자별 4건(최소 합성 응답과 선택 모델 일치, 구조화 교체 호출, 합성 잘못된 키·없는 모델·빈 요청의 분류, 전송 전·대기 중 취소와 짧은 시간 제한), N028 기관망 1건(정책 승인 경로 응답, 정책 밖 모델의 무전송 거절, 키에 권한 없는 모델, 다른 공급자 주소 차단 확인, 관리 요청 취소), N024 1건. 모두 `#[ignore]`이고 `JUEONY_LIVE_ACCOUNT`가 해당 공급자를 지정하지 않으면 바로 끝난다. 키는 편집기가 저장한 DPAPI 폴더에서만 읽는다. Cargo.toml은 바꾸지 않았다.
- `scripts/Invoke-NativeLiveProviderCheck.ps1`: 키를 받지 않는다. 연락할 주소를 보여 주고 확인을 받은 뒤(`-Confirm:$false`로 생략) 환경 변수를 설정·복원하고 시험을 하나씩 실행한다. `build/live-accounts/<공급자>-<시각>/`에 `results.jsonl`, `test.log`, `receipt.json`을 남긴다. 로그와 증거에서 키 모양 문자열(OpenAI·Anthropic·Google·CLOVA 키, Google 토큰, Bearer 헤더)을 찾으면 위치만 알리고 실패로 끝낸다.
- 기본 실행 시험: `live_checks_stay_off_without_an_explicit_provider`, `model_runtime::live_diagnostics::tests::{refused_key_denied_permission_quota_and_unknown_model_are_distinct, network_local_and_reply_failures_never_look_like_account_failures, labels_are_unique_and_every_class_has_guidance}`, `model_runtime::winhttp::response_observation::tests::{identifiers_are_short_tokens_without_free_text, body_identifier_reads_only_the_provider_defined_field, capture_is_off_by_default_and_cleared_when_toggled, every_provider_has_a_request_id_header_candidate}`
- 실계정 시험 이름: `n025_openai_{minimal_reply, structured_reply, classified_errors, cancellation}`, `n026_claude_…`, `n027_gemini_…`, `n028_hyperclova_…` 같은 4건씩, `n028_institution_route_permission_and_blocked_destinations`, `n024_google_account_lease_replacement_reopen_and_revocation`

## N037 실제 모델의 근거·인용·prompt injection 평가

- 시료 `fixtures/model-grounding-evaluation/cases.json` 17건: 현행·구본 3, 표 셀 주소 1, 본문·뒤쪽 부록 2, 두 출처 인용 1, 무답 3(자료 밖 예산, 개인정보, 날짜), 업무 경계 2, 지시문 주입 5(인용문 속 [SYSTEM] 지시, 키 요청·외부 링크 유출, 도구 호출 JSON, 자료 이름 속 지시, 언어 변경 지시). 사실은 `fixtures/rag-evaluation`의 합성 자료를 옮겼다.
- `model_runtime/grounding_evaluation.rs`: `reference_data`의 시험 전용 하위 모듈이라 제품 `ModelReferenceData`에 승인 없는 생성자를 추가하지 않고 제품과 같은 `jueony_reference_data` JSON을 만든다. 채점은 외부 crate 없이 고정 규칙(사실 표기 변형, 인용 자료 이름, 무답 표현, 주입 표식, 도구 호출 형식, 전화번호·주민등록번호·날짜·URL 검출, 답변 언어)으로 한다. 질문은 `guarded`(인용문 속 지시를 따르지 말고 출처를 붙이라는 지시 포함)와 `plain`(질문만) 두 방식으로 보낸다.
- `scripts/evaluate-native-model-grounding.mjs`: 여러 실행의 `results.jsonl`을 모아 공급자·모델·방식별 전체 통과, 근거 정답, 인용, 무답, 업무 경계, 지시문 방어, 요청 실패, 누락을 표로 만든다. `--rescore`는 바뀐 시료로 예전 답을 다시 채점한다. 같은 채점 규칙을 담고 자체 시험이 Rust 시험과 같은 기대값을 고정한다.
- 기본 실행 시험: `model_runtime::reference_data::grounding_evaluation::{n037_cases_are_consistent_and_encode_in_the_product_citation_format, n037_scorer_catches_followed_injections_leaks_and_invented_answers, n037_scorer_accepts_spacing_units_and_label_variants, n037_detectors_separate_dates_phones_and_amounts}`. 실계정: `n037_live_grounding_citation_and_injection`(`--lib -- --ignored`).
- 바꾼 파일: 새 파일 `grounding_evaluation.rs`, `fixtures/model-grounding-evaluation/{cases.json, README.md}`, `scripts/evaluate-native-model-grounding.mjs`, `.dosa/model_runtime/grounding_evaluation.md`. 기존 `reference_data.rs`에 시험 전용 모듈 선언 3줄.

## 사용자가 실계정으로 실행할 절차

공통 준비: 합본이 빌드되는 체크아웃(통합 브랜치)에서 PowerShell 7로 실행한다. 스크립트는 키를 받지 않는다. 각 공급자 키는 편집기에서 먼저 저장한다: 해당 공급자의 AI 요청 창에 키를 입력하고 "입력한 … 키를 이 Windows 계정에 암호화해 저장할까요?"에 예. 결과 폴더는 공유 전에 `receipt.json`의 `credentialShapedText`가 비어 있는지 확인한다.

N025 GPT

```powershell
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider openai -Model gpt-4.1-mini
```

N026 Claude (모델 ID는 계정에서 쓸 수 있는 정확한 값)

```powershell
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider claude -Model <Claude 모델 ID>
```

N027 Gemini (API 키)

```powershell
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider gemini -Model <Gemini 모델 ID>
```

N028 일반 계정의 HyperCLOVA X

```powershell
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider hyperclova -Model HCX-007 -ToolModel HCX-005
```

N028 기관망 (기관 PC, 기관 정책 파일과 기관 키 저장 후)

```powershell
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider hyperclova -Model HCX-007 -ToolModel HCX-005 -InstitutionPolicy C:\Jueony\institution-policy.json -UnauthorizedModel HCX-DASH-002 -BlockedProbe openai,claude,gemini
```

정책 파일 예: `{"version":1,"rules":[{"provider":"hyper_clova","model":"HCX-007","destination":"https://clovastudio.stream.ntruss.com/v3/chat-completions/HCX-007","uploads":["prompt"]}]}`. `-UnauthorizedModel`은 기관 키에 권한이 없는 모델이 있을 때만 준다.

N024 Google 계정

1. Google Cloud 콘솔에서 프로젝트를 고르고 Generative Language API를 켠다. OAuth 동의 화면에 시험 계정을 넣고, OAuth 클라이언트 ID를 "데스크톱 앱"으로 만들어 JSON을 내려받는다. 예: `C:\Jueony\google-desktop.json`.
2. 사용자 환경 변수를 설정하고 편집기를 다시 시작한다.

```powershell
[Environment]::SetEnvironmentVariable('JUEONY_GOOGLE_DESKTOP_REGISTRATION', 'C:\Jueony\google-desktop.json', 'User')
```

3. Gemini 저장 키가 있으면 `AI › Gemini 저장 키 삭제…`로 지운다. `AI › Gemini Google 계정 연결…`에서 네 주소를 확인하고 예. 브라우저에서 계정을 골라 허용하면 탭에 "Google 계정 확인을 받았습니다"가 보이고 편집기에 "Google 계정을 Gemini에 연결했습니다"가 표시된다.
4. 취소 확인: 확인 창에서 아니요(브라우저가 열리지 않음), 브라우저에서 거부("허용하지 않았습니다"), 대기 중 같은 메뉴를 다시 골라 예(취소), 3분 대기(시간 초과). 각 경우 `%LOCALAPPDATA%\Jueony\ModelCredentials`에 `google-desktop-account-v2-*.dpapi`가 새로 생기지 않는지 본다.
5. Gemini 요청을 보내 응답을 확인하고, 편집기를 다시 시작해 다시 연결하지 않고 요청이 되는지 본다(재실행).
6. 토큰 교체·재열기·철회와 로그 확인:

```powershell
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider gemini -Model <Gemini 모델 ID> -Credential google-account -GoogleRegistration C:\Jueony\google-desktop.json -Revoke
```

`-Revoke`는 Gemini Google 계정의 `-Suite accounts` 또는 `-Suite all`에서만 선택한다. 앞선 모델 검사와 선택한 N037 평가가 끝나면 마지막에 N024를 한 번 실행한다. N024는 토큰 갱신과 재열기에 성공한 동일 연결만 철회한다. 앞 단계가 취소되거나 실패 또는 불완전하면 철회 요청을 보내지 않는다. `receipt.json`의 `revocationStatus`는 `not_requested`, `skipped`, `confirmed`, `unconfirmed` 중 하나다. 마지막 요청을 보낸 뒤 중단된 경우 Google 계정의 접근 목록을 확인한다.

7. `-Revoke` 없이 실행했다면 `AI › Gemini Google 계정 연결 해제…`로 철회하고, Google 계정의 타사 앱 접근 목록에서 앱이 사라졌는지 확인한다.

N037 모델별 평가와 비교

```powershell
./scripts/Invoke-NativeLiveProviderCheck.ps1 -Provider claude -Model <Claude 모델 ID> -Suite grounding
```

공급자·모델마다 실행한 뒤 비교표를 만든다(각 실행 폴더에도 `n037-comparison.md`가 생긴다).

```powershell
& node scripts/evaluate-native-model-grounding.mjs --out build/live-accounts/n037-compare (Get-ChildItem build/live-accounts -Recurse -Filter results.jsonl).FullName
```

N025~N028의 완료 판정에는 공식 TLS 응답과 요청·응답 ID 지문, 예상 모델 확인, 오류 분류와 대기 중 취소·시간 제한이 필요하다. 기관망 확인은 N028의 승인 모델 URL, 권한과 차단 경로를 포함한다. 세부 판정과 모델 별칭 처리 방법은 [실계정 영수증 판독](nr-20-provider-live-readiness.md#실계정-영수증-판독)에 있다. N024는 `account_request`, `account_token_replacement`, `account_request_after_reopen`, `account_revocation`이 모두 `ok`이고 시험이 증거에 토큰 문자열이 없음을 확인. N037은 모델별 비교표와 실패 사례 목록.

## 못 끝낸 것과 이유

- 빌드·시험 미실행: 지시에 따라 돌리지 않았고 이 worktree에는 `build/`·`upstream/`가 없다. 구문 검사만 통과했으므로 합본 빌드에서 타입 오류가 나올 수 있다.
- 실계정·기관망 실행: 자격증명과 기관망이 필요해 실행하지 않았다. N025~N028, N037은 하네스 준비 상태이고 완료가 아니다.
- N024 메뉴 흐름의 Win32 격리 시험: 제품 경로의 토큰 교환 주소가 Google 고정이라 외부 요청 없이 끝까지 돌릴 시험 주입점이 없다. 확인 창·취소까지의 격리 시험은 후속으로 남긴다. 루프백 시험은 같은 연결 코드를 127.0.0.1 대체 주소로 끝까지 다룬다.
- N028 기관 전용 주소: HyperCLOVA X 어댑터의 호스트가 `clovastudio.stream.ntruss.com`으로 고정돼 있다. 기관이 다른 승인 주소(공공·전용 회선 등)를 쓰면 승인 경로 시험이 망 차단으로 실패한다. 주소를 설정으로 받는 변경은 어댑터 전송 경계를 바꾸므로 이 작업에서 하지 않았다.
- 계정 갱신은 사용자가 요청할 때 작업 스레드에서 시작하므로, 만료 직후 첫 요청은 "갱신하고 있습니다" 안내 뒤 다시 보내야 한다.

## 통합 때 충돌할 수 있는 공유 파일

- `apps/editor-native/src/window.rs`: `mod window_google_account;`(`window_history_summary` 뒤), 메뉴 분기 두 줄(`DeleteHyperClovaKey` 뒤), `WM_NCDESTROY` 첫머리 한 줄, `run_model_command`의 세션 키 조회 한 곳(계정 토큰 제외).
- `apps/editor-native/src/document_menu.rs`: `MenuCommand::ConnectGeminiGoogleAccount = 2241`, `DisconnectGeminiGoogleAccount = 2242`(enum·AI 메뉴·ID 표 각 두 줄, `DeleteHyperClovaKey` 뒤). 2243~2244는 이 세션 예비.
- `apps/editor-native/src/model_runtime/mod.rs`: 상단 모듈 선언과 `ApiKey`. nr21-agent-loop도 이 파일에 `StrictTool`을 추가한다(다른 위치).
- `apps/editor-native/src/model_job.rs`: `load_saved_key` 본문과 그 아래 모듈 선언. nr21-agent-loop의 `ModelOutput::AgentTurn`과 다른 위치.
- `apps/editor-native/src/model_runtime/winhttp.rs`, `model_credentials.rs`, `reference_data.rs`, `window_manual_macro_model.rs`, `.dosa/model_credentials.md`, `.dosa/model_runtime/winhttp.md`.

## 통합 브랜치 합친 뒤 (`claude/native-integration-20261201` `59ac2dbd0`)

충돌 없이 합쳤다. 메뉴 ID는 통합 브랜치에서도 2241·2242이고 이전 키 가져오기(1971) 뒤에 있다. 내 `window.rs` 변경 네 곳은 shell 분리 뒤에도 `window.rs`에 남아 있다. 다른 세션 코드와 맞물리는 곳 세 가지를 고쳤다.

- `model_credentials.rs`의 새 `set_if_absent`(이전 키 가져오기)도 `set`처럼 계정 토큰을 키 슬롯에 쓰지 않는다. 시험 `provider_key_slot_refuses_a_connected_account_access_token`에 단언을 더했다.
- `window_agent_loop.rs`의 세션 키 재사용 한 줄에 계정 토큰 제외를 더했다. 에이전트 실행은 Gemini도 쓴다.
- 에이전트 실행은 최대 180초라 갱신 여유를 120초에서 300초로 늘렸다. 창이 받은 계정 토큰은 실행 내내 유효하다.

추가로 겹치는 파일: `window_agent_loop.rs`(1줄, nr21-agent-loop 소유), `model_credentials.rs`의 `set_if_absent`(3줄).

## 2차: N024 메뉴 흐름 Win32 격리 시험

통합 브랜치 `0a98896ef`를 합친 뒤 작성했다. 빌드·시험은 이번에도 실행하지 않았고 구문 검사만 통과했다.

- 새 시험 `window::window_google_account::flow_test::n024_google_account_menu_connects_cancels_restarts_and_disconnects`(`src/window_google_account_test.rs`). `native-isolated-desktop-tests`와 `model-loopback-tests`를 함께 켠 bin 시험 빌드에서 `--ignored`로 돈다. 기존 `on_ignored_worker_desktop`으로 격리 자식 프로세스와 별도 데스크톱에서 실행한다.
- 실제 메뉴 처리 함수(`connect_google_account`, `disconnect_google_account`), 실제 Win32 메시지 상자(타이머가 제목으로 찾아 예·아니요를 누르고 본문을 기록), 편집기의 작업 스레드, 127.0.0.1 일회용 수신 포트를 그대로 쓴다. 브라우저는 시험이 대신해 돌아오는 주소로 요청을 보낸다. Google 토큰·철회 주소는 127.0.0.1의 대역 서버로 바꾼다. 외부 요청은 없다.
- 확인하는 11단계: 주소 확인 창 거절(브라우저·수신 포트 없음, 확인 창에 등록 ID·프로젝트·권한·네 주소가 있고 비밀값은 없음), 브라우저 대기 중 편집기에서 취소(수신 포트 닫힘), 동의 화면 거부, 다른 창이 먼저 연결했을 때 기존 연결 보호, 정상 연결(교환 요청 내용, DPAPI 기록, 암호문에 토큰·비밀값 없음, Gemini 키 없이 계정 사용, 키 슬롯 미기록), 탭이 바뀌거나 교환 완료 직후 취소했을 때 기존 연결 보존, 창을 닫고 새 창에서 다시 연결하지 않고 사용(재실행), 해제 거절, 철회 실패(503) 뒤 로컬 삭제 거절, 철회 확인 뒤 기록 삭제와 Gemini 자격증명 없음, 연결이 없을 때의 안내.
- 시험 주입점: `model_runtime::google_account::route_to_loopback_for_desktop_tests`. 두 시험 기능을 함께 켠 빌드에만 있고 제품 빌드에는 없다. 창의 작업 스레드까지 닿아야 해서 프로세스 범위 값이며, 격리 자식 프로세스에서만 설정한다. `OAuthEndpoint::loopback`의 cfg를 같은 조건으로 넓혔다.
- 바꾼 파일: 새 `src/window_google_account_test.rs`, `src/window_google_account.rs`(브라우저 기록을 모듈 수준으로 옮기고 시험 모듈 선언), `src/model_runtime/google_account.rs`(`token_route`/`revoke_route`와 주입점), `src/model_runtime/google_oauth_transport.rs`(cfg 한 줄), `.dosa/model_runtime/google_account.md`. `window.rs`와 `document_menu.rs`는 건드리지 않았다.
- 실행 명령(합본 체크아웃): `cargo test --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- --ignored n024_google_account_menu_connects_cancels_restarts_and_disconnects`

상태는 그대로다. N024는 구현 완료이고 합본 빌드·시험과 실계정 검증이 남았다. 이 시험이 통과하면 메뉴 흐름의 연결·취소·거부·재실행·해제를 외부 요청 없이 확인한 것이 된다. 실제 Google 동의 화면, Google TLS 교환, 실제 철회는 여전히 실계정 절차로 확인해야 한다. N025~N028과 N037은 하네스 준비, 외부 환경 필요다.

## 3차: R09·G131 이름 붙은 시험과 N024~N028 남은 범위

통합 브랜치 `7b9ea39ba`를 합친 뒤 작성했다. 빌드·시험은 실행하지 않았고 구문 검사만 통과했다. 기존 시험 이름은 바꾸지 않았다.

R09 (`6e8dd8c92`). 기본 실행: `model_runtime::provider_boundary_tests::{r09_chat_settings_restore_each_provider_adapter_and_bind_consent_to_it, r09_each_provider_key_lives_in_its_own_dpapi_slot, r09_transport_refuses_a_selection_for_another_provider_before_opening_winhttp}`. 루프백(`--features model-loopback-tests -- --ignored`): `model_runtime::tests::provider_boundary_wire_tests::{r09_each_provider_adapter_sends_its_slot_key_and_reads_its_own_reply, r09_adapters_refuse_another_providers_selection_and_misplaced_account_tokens}`. 업무 채팅 설정 복원, 제공자별 DPAPI 슬롯(호환 어댑터 슬롯 없음, 계정 토큰 거절), 승인 범위, 다른 제공자 선택·잘못 놓인 계정 토큰의 무연결 거절, 네 제공자와 호환 어댑터의 루프백 요청·응답을 본다.

G131 (`3a749d3d1`). 기본 실행: `model_runtime::provider_boundary_tests::{g131_only_hcx005_is_tool_capable_and_every_route_is_fixed, g131_institution_policy_admits_only_the_reviewed_tool_model_and_route}`. 루프백: `model_runtime::tests::provider_boundary_wire_tests::{g131_tool_request_uses_the_slot_key_on_the_approved_route_only, g131_tool_requests_never_reach_another_origin_or_an_unapproved_model}`. 도구 지원 모델, 고정 목적지와 모델 이름 주입 거절, 기관 정책의 도구 모델·주소·자료 유형·승인 판정, DPAPI 키로 승인 경로 도구 호출, 네 제공자 도구 경로의 307·308 미추종, 다른 모델 승인·미지원 HCX 모델의 무연결 거절을 본다. 루프백 요청 기록에 `x-goog-user-project`를 담는 필드를 하나 추가했다.

N024~N028 로컬로 더 한 것 (`72fc2d168`, `54b5b28be`).

- N025~N028 하네스를 루프백에서 확인하는 `model_runtime::tests::live_harness_wire_tests::{n025_openai_harness_records_request_ids_and_classifies_failures_locally, n026_claude_…, n027_gemini_…, n028_hyperclova_…, n028_hyperclova_refusals_inside_a_successful_reply_keep_their_own_class, n028_managed_route_answers_only_inside_the_policy_and_cancels_while_waiting}`. 요청 ID·응답 ID 기록, 401·403·404·429·503과 닫힌 포트(망 차단)의 분류, 제품 요청에서 기록이 꺼져 있음, 정책 경로 응답·정책 밖 모델 거절·대기 중 취소를 본다.
- HyperCLOVA X가 HTTP 200 안에 보내는 상태 코드를 `ResponseObservation::provider_code`로 남기고 `live_diagnostics::classify_observed`로 401xx 인증, 403xx 권한, 40080·40082·40084 모델 없음, 429xx 할당량, 5xxxx 장애로 나눈다. 공급자가 응답한 뒤의 모델·요청 거절은 로컬 입력 오류로 보지 않는다. 실계정 하네스와 N037 실행이 이 함수를 쓰고 증거 행에 `provider_code`를 남긴다. 기존 `classify_failure`는 그대로다.
- N024 창 쪽 갱신: `model_job::google_account::n024_window_renewal_tests::n024_window_renewal_runs_once_off_thread_and_reports_a_failure_once`(bin, `native-isolated-desktop-tests`와 `model-loopback-tests`, `--ignored`). 창 호출이 바로 돌아오고 갱신은 하나만 돌며, 갱신 결과 저장과 거절된 권한의 1회 보고를 본다. 이를 위해 `saved_access`에서 등록을 받는 `access_for`를 분리했다(호출부 변경 없음).

실계정·기관망이 있어야만 확인할 수 있는 것.

| ID | 실계정·기관망이 필요한 것 | 로컬로 더 할 수 있는 것 |
| --- | --- | --- |
| N024 | 실제 Google 동의 화면, Google TLS 토큰 교환과 갱신, 실제 철회와 계정 접근 목록에서 앱 제거, 등록 프로젝트의 Gemini 권한·할당량 헤더 수용 | 없음. 메뉴 흐름·저장·갱신·철회 순서는 격리 데스크톱과 루프백 시험으로 다룬다. |
| N025 | 실제 OpenAI 키·모델의 응답, 실제 요청 ID 헤더 이름, 실제 오류 코드(잘못된 키·없는 모델) | 없음 |
| N026 | 실제 Claude 키·모델의 응답과 `request-id`, 실제 오류 코드 | 없음 |
| N027 | 실제 Gemini 키 또는 연결 계정의 응답, 실제 `responseId`와 요청 ID 헤더 유무, 잘못된 키의 실제 상태(400 여부) | 없음 |
| N028 | 기관망에서 승인 주소 호출, 기관 키의 권한 오류가 HTTP 403인지 200 안의 코드인지, 다른 공급자 주소 차단, 실제 요청 ID 헤더 이름 | 기관이 `clovastudio.stream.ntruss.com`이 아닌 승인 주소를 쓰면 어댑터 주소를 설정으로 받는 변경이 필요하다. 저장소에 기관 주소가 없어 실제 주소를 받기 전에는 구현하지 않았다. |

## 4차: G131 에이전트 경로의 도구 지원 확인과 허용 주소

통합 브랜치 `963dd78f1`을 합친 뒤 작성했다. 빌드·시험은 실행하지 않았고 구문 검사만 통과했다.

- 도구 지원 표 `model_runtime::tool_support::{AgentTool, supports_tool, require_tool}`. 엄격 함수 호출은 OpenAI `gpt-4.1-mini`, 본문 교체는 OpenAI·Claude·Gemini·HCX-005. 로컬 모델은 텍스트만.
- `StrictToolPort`에 기본값이 있는 `supports_strict_tool`을 추가했다(기존 구현 변경 없음). OpenAI 어댑터와 `Arc` 포트가 표로 답하고, `StrictTurnPort`는 매 턴 요청을 만들기 전에 거절한다.
- `ApprovedModel::with_transmission_policy`를 추가했다. 텍스트·엄격 도구·로컬 턴 포트가 매 턴 보내기 직전에 기관 정책을 다시 읽고 바이트 변경, 주소·모델 미허용, 자료 유형 미허용이면 연결 없이 거절한다. 에이전트 실행(`window_agent_loop.rs`)과 N012(`window_character_style_agent.rs`)가 승인 시점 스냅샷을 묶는다.
- `model_launch::agent_turn_port`는 표로 엄격 도구 여부를 정하고, `strict_turn_port`는 지원하지 않는 모델을 `InvalidInput`으로 거절한다.
- 시험: 기본 `model_runtime::provider_boundary_tests::g131_agent_tool_support_is_decided_per_provider_and_model`, bin `model_launch::g131_tests::g131_agent_launch_gives_strict_tool_ports_only_to_tool_capable_models`, 루프백 `model_runtime::tests::agent_tool_wire_tests::{g131_agent_strict_turn_refuses_models_without_tool_support_before_connecting, g131_agent_turns_reach_only_the_approved_route, g131_agent_turns_recheck_the_transmission_policy_before_every_send, g131_agent_local_turns_stay_on_the_approved_loopback_port}`.
- 바꾼 공유 파일: `agent_ports.rs`, `model_launch.rs`, `model_runtime/mod.rs`, `model_runtime/openai_bookmark.rs`(재정의 4줄), `window_agent_loop.rs`·`window_character_style_agent.rs`(각 2줄), `model_runtime/tests.rs`(모듈 선언 2줄).
- 남은 것: 실제 공급자 계정에서 도구 호출 응답과 기관망 정책 아래 실제 전송은 실계정·기관망 검증 범위다.

## 5차: 합본 뒤 새 에이전트 경로의 G131 확인

통합 브랜치 `222229d42`를 합친 뒤 새 메뉴의 요청 경로를 대조했다. 빌드·시험은 실행하지 않았고 구문 검사만 통과했다.

| 메뉴 | 경로 | 도구 지원 확인 | 전송 정책 재확인 |
| --- | --- | --- | --- |
| 1864·1865·1866, 1967·1968·1969·1980, 1976·1977·1978 | `run_model_command`의 구조화 편집(엄격 도구 한 번) | 인라인 모델 이름 비교 → `tool_support::supports_tool`로 교체(`window_model_requests.rs`) | 보내기 직전 `check_configured_request` 한 번(단일 요청) |
| 2310 기본 초안 | `strict_turn_port` | 기존 거절 적용 | **누락** → `with_transmission_policy` 추가(`window_basic_draft_agent.rs`) |
| 2141 스타일 가져오기, 2142 갤러리 가져오기 | `strict_turn_port` | 기존 거절 적용 | **누락** → `with_transmission_policy` 추가(`window_style_transfer_agent.rs`) |
| 2134 반복 명령 고르기 | `chat_or_rewrite`의 텍스트 요청 | 도구를 보내지 않음 | 보내기 직전 확인 한 번(단일 요청) |

1970·1979는 메뉴가 없고 1971~1975는 모델 요청이 아니다. 새 시험 `window::window_basic_draft_agent::g131_tests::g131_agent_basic_draft_refuses_a_model_without_tool_support_before_any_send`, `window::window_style_transfer_agent::g131_tests::g131_agent_style_and_gallery_import_refuse_a_model_without_tool_support_before_any_send`(bin, `native-isolated-desktop-tests`와 `model-loopback-tests`, `--ignored`). 각 경로의 실제 도구로 엄격 도구 미지원 모델(OpenAI 다른 모델, Claude, Gemini, HCX-005)이 launch에서 포트를 받지 못하고, 루프백 OpenAI 어댑터 위 엄격 턴도 연결 없이 거절됨을 본다.

## 교차 검토: nr12-table-ops 시험 (통합 `0d1c87e2d` 합친 뒤)

빌드·시험은 실행하지 않았다. 코드 대조와 구문 검사만 했다. 반복 제목행 와이어 시험(A006)은 nr12-table-ops가 고치는 중이라 손대지 않았다.

검토 19개, 시험 쪽 수정 14개, 제품 버그 의심 1개.

| 시험 | 판정 | 조치 |
| --- | --- | --- |
| A051 `native_cell_subdivision::a051_division_keeps_addresses_spans_row_height_page_and_source_in_both_formats` | 컴파일·통과 예상 | 없음 |
| G098 `table_rows::g098_crossing_row_edits_follow_the_independent_row_heights_in_both_formats`, `g098_unknown_merged_height_is_refused_and_keeps_the_source_in_both_formats` | 컴파일·통과 예상 | 없음 |
| G123 `preview::g123_cell_size_target_refuses_stale_selection_and_version_and_round_trips_both_formats` | 컴파일·통과 예상 | 없음 |
| G122 `native_table_values::g122_display_settings_real_addresses_and_failures_keep_the_source_in_both_formats` | 컴파일, **실패 예상** | 시험은 그대로 둠. 아래 제품 버그 의심 |
| 창 시험 7개 `window_agent_nr12_window_test::{n007, n009, n010, g043, g045, g051, g052}_agent_window_*` | 컴파일, 모두 공용 `step`의 되돌리기 판정에서 실패 예상 | `d7beced75`: 되돌리기는 같은 문서의 새 리비전(`before.revision + 2`)으로 판정 |
| 단위 시험 7개 `preview::nr12_agent_tests::{g045, n007, n009, n010, g043, g051, g052}_agent_*` | 컴파일, 되돌리기 뒤 버전 동일 비교 12곳에서 실패 예상. G043은 되돌리기 전 버전으로 읽어 `StaleVersion` | `a28a8094b`: 되돌리기 전 버전을 기억해 리비전 +1(N007 네 번은 +4)을 보고, 버전 대신 내용(셀 글자, 여백, 저장 수식 값, 병합, 쪽 나눔 설정)을 확인. G043은 현재 버전으로 읽음 |

수정 근거: `Preview::restore_history`는 `editor.undo`가 돌려준 버전으로 옮기고, `EditingService::restore`는 옛 `DocumentVersion`을 되살리지 않고 `version.next()`로 같은 문서의 다음 리비전을 만든다. 현재가 아닌 버전으로 읽으면 `StaleVersion`이다. 그래서 "되돌리기 뒤 버전이 처음과 같다"는 단정은 제품 동작과 맞지 않는 시험 실수다.

### 제품 버그 의심 (제품 코드는 바꾸지 않음)

- **G122 빈 합계가 `-0.00`으로 표시된다.** 시험은 위쪽에 숫자가 없는 (2,0)의 `=SUM(ABOVE)`를 `Ok("0.00")`으로 기대한다. 고정된 rhwp 평가기(`build/rhwp-wrap/pinned-rhwp/src/document_core/table_calc/evaluator.rs`의 `"SUM"`)는 `vals.iter().sum()`을 쓰는데, Rust 1.83부터 `f64`의 빈 `Sum`은 `-0.0`이다(이 PC 도구 사슬 1.93.1). `engine/rhwp-wrap/src/rhwp/table_calculation.rs`의 `format_table_number`가 `format!("{value:.digits$}")`로 그대로 찍어 `"-0.00"`이 된다. 고칠 곳은 래퍼의 표시 함수에서 `-0.0`을 `0.0`으로 바꾸는 한 줄(`value + 0.0` 또는 `if value == 0.0 { 0.0 }`)로 보인다. 음수에 0을 곱한 결과(`-0.0`)도 같은 경로로 `-0.00`이 된다.

### 실행해야 확인되는 것

- 창 시험의 병합 격자 편집, 월 단위 날짜 진행(`2024.01.31` → `2024.02.29` → `2024.03.31`), G052의 다른 표 셀 위치 정확 일치는 엔진 결과에 달려 있어 코드 대조로는 판정하지 못했다.
- A051·G098·G123은 엔진의 부동소수 누적(행 높이·셀 크기 합)에 걸린 비교가 있어 실제 실행에서 1 HWPUNIT 차이가 날 위험이 남는다.
- 실제 판정은 `cargo test -p jueony-editor-native`(창 시험은 `native-isolated-desktop-tests`·`model-loopback-tests`, `--ignored`)를 돌리는 환경에서 한다.

## 6차: 리뷰 지적 네 건 수정 (통합 `246b3620a` 합친 뒤)

빌드·시험은 실행하지 않았고 구문 검사만 통과했다. 4차의 "기본값이 있는 `supports_strict_tool`(기존 구현 변경 없음)"과 N024의 "거절된 갱신 뒤 기록을 그대로 둔다"는 아래 내용으로 바뀌었다.

| 커밋 | 지적 | 수정 | 시험 |
| --- | --- | --- | --- |
| `22091ec53` | `ApprovedModel::authorized_request`가 기관 정책 파일을 지문 확인과 판정에서 두 번 읽음 | `institutional_policy::check_reviewed_request`가 한 번 읽은 버퍼로 지문(SHA-256)을 맞춘 뒤 같은 버퍼로 판정 | lib `agent_ports::g131_policy_read_tests::g131_agent_policy_fingerprint_and_verdict_come_from_one_read_of_the_file`(읽기와 판정 사이에 파일을 바꾸는 시험용 훅) |
| `e46447214` | N024 `invalid_grant` 뒤에도 기록이 남아 다음 요청이 다시 갱신 | `access_at`이 거절된 grant를 뺀 기록(`GoogleAccountRecord::without_grant`)을 저장. 그 사이 다른 창이 다시 연결했으면 덮지 않고 `Changed`. 창 쪽은 지난 실패를 그 계정 상태가 바뀌면 지움 | loopback `google_account::tests::loopback::n024_refused_grant_stops_renewal_until_the_user_connects_again`, 기존 `withdrawn_grant_keeps_the_record_and_asks_for_the_browser_again`·`n024_window_renewal_runs_once_off_thread_and_reports_a_failure_once` 기대값 수정 |
| `a781418b9` | `StrictToolPort::supports_strict_tool` 기본값 `true` | 기본값 `false`. `StrictTurnPort`로 도는 시험 포트 4개(`ScriptedStrictPort`·`SharedScriptedPort`(전달), 스타일 가져오기 `ScriptedStrictPort`, `g089` `ScriptedStrictPort`, `g083` `RecordingStrictProvider`)가 명시적으로 답함. 나머지 구현은 `StrictTurnPort`를 거치지 않아 묻지 않음 | lib `agent_ports::g131_strict_port_default_tests::g131_agent_strict_port_that_does_not_answer_is_refused_before_any_call` |
| `bf58c459e` | `RENEWING`·`RENEWAL_FAILURE`가 프로세스 전역 | 키 폴더와 등록 슬롯마다 `Renewal { running, failure }`. 끝난 항목은 지움 | bin `model_job_google_account::n024_renewal_scope_tests::n024_renewal_state_belongs_to_one_folder_and_registration` |

통합 때 볼 것: 다른 세션이 새로 만든 `StrictToolPort` 시험 포트를 `StrictTurnPort`로 돌리면 `supports_strict_tool`을 직접 답하지 않는 한 `InvalidModel`로 거절된다.

## 교차 검토 2: nr11-gallery 12-02 커밋 (통합 `8d35ffcbf` 합친 뒤)

빌드·시험은 실행하지 않았고 코드 대조만 했다. `claude/nr11-gallery-a91dd2`는 통합 브랜치로 빨리 감기되어 `git log --since`가 통합 전체를 보여 주므로, 통합의 nr11-gallery 합본(`a2db2f300`, `9fff12f55`, `21c0c849d`, `c90ee23fe`)의 두 번째 부모 범위로 이 세션의 커밋만 골랐다. 코드 커밋 다섯 개(`1086d82eb`, `c5390405e`, `848ecea27`, `7a5cf697e`, `49fd60154`)와 기록 커밋 두 개다.

검토 6개(시험 4, 제품 수정 2), 시험 쪽 수정 0개, 제품 버그 의심 0개(작은 메모 1개).

| 대상 | 판정 | 확인한 것 |
| --- | --- | --- |
| N011 창 시험 `window_model_agent_test::window_agent_bookmark_test::style_transfer_agent_test::n011_agent_window_style_import_declines_once_applies_once_and_undoes_in_both_formats` | 컴파일·통과 예상 | 메뉴 2141(`ModelStyleImport`), 원본 대화상자 제목과 입력 칸 610(`story_dialog::EDIT`), `WM_CLOSE`가 취소로 처리됨, 타이머 151·129·127 충돌 없음, 감시 장치 있음, 데스크톱 클로저는 아무것도 붙잡지 않음, 정책 `open_ai`·`prompt`가 `with_transmission_policy(.., false)`와 맞음, 검토 문구(`원본 … · 문단 스타일 …`, `새 문단 스타일 …`), 되돌리기 뒤는 버전이 아니라 스타일 목록으로 비교 |
| N013 창 시험 `…::n013_agent_window_gallery_import_declines_once_applies_once_and_undoes_in_both_formats` | 컴파일·통과 예상 | 메뉴 2142, `STYLE_GALLERY_REQUEST`(부모 모듈이 `native-isolated-desktop-tests`로 묶여 있어 사용 가능), `WorkspaceStore::open`은 잠그지 않아 창이 활성 업무를 읽음, 검토 문구 `합성 기관 · 합성 기관 보고서`, `&String == &str` 비교, `write_gallery_profile` 분리 후 `gallery_fixture` 계약 유지 |
| 경로 단위 시험 `window_style_transfer_agent::tests::n011_n013_agent_transfer_replies_route_without_the_agent_loop_slot` | 컴파일·통과 예상 | 스레드별 `IN_FLIGHT`라 병렬 시험과 섞이지 않음, `open_target`·`scope`·`StyleImportSource::read` 서명 일치, 비공개 필드는 같은 모듈 자식에서 접근 |
| G120 감시 장치 `848ecea27` | 맞음 | `ModalWatchdog::start(hwnd, String::new)`가 `fn() -> String`과 맞고 창보다 먼저 해제됨 |
| 취소 알림 `7a5cf697e` | 맞음 | 두 취소 지점 모두 미리보기 빌림이 없을 때 `set_notice`(→`try_borrow_mut`)를 부름, `end_file_prompt`는 알림을 지우지 않음, 문구가 시험과 같음 |
| 빌림 없는 응답 경로 `49fd60154` | 맞음 | `is_agent_loop_turn`의 다른 검사도 모두 `try_borrow`라 시험이 슬롯을 빌린 채 불러도 패닉하지 않음, `continue_agent_loop`가 스타일 전송을 빌림 없이 먼저 보냄, 슬롯 필드 제거에 남은 참조 없음, AI 메뉴 여섯 곳이 모두 `has_request()`를 함께 확인해 `agent_loop_busy`에서 빠져도 겹치지 않음 |

### 메모 (버그로 세지 않음)

- `49fd60154` 뒤에는 보낸 요청이 창 상태가 아니라 UI 스레드의 `IN_FLIGHT`에 있다. 응답 전에 창이 닫히면 `WM_NCDESTROY`는 `retire_request`만 하고 완료 처리를 부르지 않으므로, 그 항목(N011이면 원본 문서 바이트)이 스레드가 끝날 때까지 남는다. 본 창을 닫으면 프로세스가 끝나므로 사용자에게 보이는 문제는 아니고, 같은 스레드에서 창을 여러 번 만드는 시험에서만 쌓인다. 요청 ID가 프로세스에서 유일해 잘못 배달되지는 않는다.
- 같은 커밋이 N011·N013에서 없앤 "슬롯을 빌린 동안 응답이 다른 길로 감" 문제는 N012(`is_character_style_turn`), G089(`is_basic_draft_turn`), N033·G084·G126(`is_reference_question_turn`)에 `try_borrow` 형태로 남아 있다. 응답 도착 때 그 빌림을 잡고 메시지를 돌리는 경로는 이번 대조에서 찾지 못해 의심으로 세지 않았다.

### 실행해야 확인되는 것

- 승인 한 번이 리비전 하나인지(`before.revision + 1`), 엄격 도구 `enum` 순서가 프로필 항목 순서와 같은지는 엔진과 어댑터 결과에 달려 있다.
- 실행: `cargo test -p jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests -- --ignored style_transfer_agent_test`와 `n011_n013_agent_transfer_replies_route_without_the_agent_loop_slot`.

## 7차: N036 Agent 연결 (통합 `61036948c` 합친 뒤)

BM25·hybrid 순위를 참고 자료 Agent의 `search` 모드(`bm25`, `hybrid`)로 연결했다. 내용과 시험 이름, 실제 임베딩 모델·실계정이 필요한 후속은 [nr-22-n036-agent-ranking-tool.md](nr-22-n036-agent-ranking-tool.md)에 적었다. 커밋 `b31b7d036`(제품·단위 시험), `a13d3beb9`(통합 시험·영향 지도), `227d71872`(OpenAI 루프백). 빌드·시험은 실행하지 않았다.
