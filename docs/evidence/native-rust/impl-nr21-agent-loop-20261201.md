# NR-21 · N031·R10·G083 Agent 반복 실행 구현 노트 (2026-12-01)

기준 `e9481b385`(`codex/native-implementation-first`)에서 자른 브랜치 `claude/nr21-agent-loop-b8ebb2`. 구현 우선 단계라 이 세션에서는 `cargo` 빌드·체크·테스트, 래퍼 빌드, Windows GUI 시험을 실행하지 않았다. 아래 시험은 작성만 했고 통합 담당의 합본 빌드에서 처음 실행한다. 외부 계정·외부 전송은 사용하지 않았다.

커밋: `919c43369` G083 · `a02e5310a` R10 · `57d4cd777` N031 엔진 반복 · `fa9ec94d1` N031 창·메뉴 연결 · `b5ff93c2c` N031 Win32 시험 · `f7008f662` G083 재차용 수정 · 이 노트와 계약 문서 커밋.

## G083 · 읽기·편집 facade와 제공자 Port 분리

**사용자 동작.** 직접 바뀌는 화면은 없다. Agent 실행이 문서를 읽고 고치는 경로와 모델을 부르는 경로가 서로의 핸들 없이 세 경계만 거친다.

- `DocumentReadFacade` — 승인한 문서 리비전에서만 주소 목록, 예산이 있는 본문 읽기, 읽은 범위 확인을 제공한다. 다른 편집기·오래된 리비전이면 모든 호출이 실패한다. 구현: `ApprovedReadFacade`(기존 `ApprovedDocumentContext` 위).
- `DocumentEditFacade` — 제안 하나를 로컬 승인으로 보내 `Declined`·`Rejected`·`Unchanged`·`Applied`를 돌려준다. `Applied`에는 원래·적용 리비전, 범위, 전후 길이·SHA-256, 적용 후 다시 읽은 값이 들어 있다. 창 밖 호스트용 `ApprovedBodyEditFacade`와 두 파사드를 합친 `ApprovedDocumentSession`을 두었다. 창은 기존 승인 컨트롤러를 그대로 쓰고 같은 `EditResolution`을 보고한다.
- `AgentModelPort` — 조립한 문자열 하나를 보내고 응답 문자열을 받는다. `ApprovedModel`은 같은 모델의 `NetworkConsent`가 있을 때만 만들어진다. `TextTurnPort`(기존 `ProviderPort`), `StrictTurnPort`(새 `StrictToolPort`, OpenAI 엄격 도구 호출 하나), `LoopbackTurnPort`(OpenAI 호환 127.0.0.1)를 제공한다.
- 제공자 어댑터 변경은 Port 경계에 필요한 만큼만 했다. `model_runtime::StrictToolPort`·`StrictTool`을 추가하고 `OpenAiResponses`가 기존 `send_strict_tool`로 이를 구현한다. 다른 어댑터 내부는 바꾸지 않았다.

**바꾼 파일.** `apps/editor-native/src/agent_ports.rs`(새), `src/model_runtime/mod.rs`(트레이트 추가), `src/model_runtime/openai_bookmark.rs`(구현 9줄), `src/document_context.rs`(`version`·`characters_read` 접근자), `src/lib.rs`(모듈 등록).

**시험(합본 빌드 표적).** `--test native_g083_agent_ports`
- `g083_read_facade_serves_only_the_approved_revision_in_both_formats`
- `g083_edit_facade_requires_approval_and_commits_one_undo_unit_in_both_formats`
- `g083_model_ports_send_only_the_payload_under_the_approved_model`

**남은 것.** 기존 개별 메뉴(A0xx 구조화 OpenAI 명령, G086 후보, N032 읽기 제안)는 아직 `spawn_openai_edit`·전용 콜백으로 구체 어댑터를 고른다. 이번에는 새 반복 실행만 새 포트를 쓰게 했고, 기존 명령의 이관은 메뉴 수십 개와 `window.rs`를 크게 건드리므로 하지 않았다. 완료 기준("9개 모듈 공개 경계")을 새 경계로 다시 대조하는 일은 통합 검증 뒤에 판단해야 한다.

## R10 · Agent 실행과 context 조립 분리

**사용자 동작.** Agent 실행이 보내는 내용이 한 곳(`AgentContextBuilder`)에서만 만들어진다. 요청에는 사용자 지시, 승인 범위 주소, 남은 예산, 직전 관찰 하나만 들어간다. 같은 구역의 다른 문단 주소는 목록에서 걸러지고, 범위 밖 글자나 길이가 맞지 않는 읽기 결과는 조립을 거절한다. 실행이 끝나면 상태 줄에 요약이 나오고, 새 메뉴 「최근 AI 실행 기록…」이 마지막 실행의 모델 요청·문서 조회 횟수, 읽은·전송한 글자 수, 재계획, 편집 결과를 보여 준다. 기록에는 문서 내용, 지시, 모델 응답, 경로, 모델 이름이 없다.

- `agent_context.rs` — `AgentInstruction`(2,000자, 제어 문자 거절), `EditScope`, `RunLimits`(기본 6턴·4조회·24,000자·180초, 지원 범위 검사), `TurnObservation`, 응답 해석 `decode_action`(네 동작, 알 수 없는 필드·다른 도구·설명 글·코드 블록·초과 크기·제어 문자 거절), 엄격 도구 스키마 `step_tool_parameters`.
- `agent_run_record.rs` — `AgentRunRecord`, `RunEnd`(19가지 종료 사유와 한국어 설명), `RunEdit`, 일관성 검사, `RunRecordPort`와 창 세션 보관 `SessionRunRecords`(64건).
- 실행 자체(`agent_loop.rs`)는 조립기와 해석기만 호출하고 편집기·제공자·창을 직접 갖지 않는다.

**바꾼 파일.** `src/agent_context.rs`(새), `src/agent_run_record.rs`(새), `src/lib.rs`.

**시험.** `--test native_r10_agent_context`
- `r10_context_builder_sends_only_approved_inputs`
- `r10_wire_accepts_one_exact_action_and_refuses_everything_else`
- `r10_run_records_hold_counts_only_and_refuse_inconsistent_runs`

**남은 것.** 실행 기록은 창이 열려 있는 동안만 남는다. 업무 저장소에 남기려면 G086용 스키마 2 `ActivityRecord`(한도 2~3회 고정)를 넓히거나 새 레코드 형식과 별도 저장 동의가 필요하다. 저장소 형식 변경은 다른 세션의 업무 저장 영역과 겹칠 수 있어 하지 않았다. 따라서 R10 완료 범위의 "실행 기록 검증"을 재시작 후 조회까지로 해석하면 여전히 부분이다. 기존 단일·제한 반복 메뉴(OpenAI 재작성, G086)의 문맥 조립은 각 메뉴 코드에 남아 있다.

## N031 · 관찰→도구 실행→결과 확인 Agent loop

**사용자 동작.** AI 메뉴에 「AI로 선택 범위 읽고 고치기(단계 실행)…」(ID 2131)를 추가했다.

1. 본문 한 문단 안에서 서식이 같은 범위를 선택하고 메뉴를 고르면 「문서 읽기 승인」으로 정확한 선택 문구를 확인한다.
2. 기존 전송 확인 창에서 지시를 고치고, 전송 범위와 실행 한도(모델 요청 6회, 문서 조회 4회, 전송 24,000자, 180초)를 보고 한 번 승인한다. 승인 뒤 탭·리비전·선택·업무·기관 정책을 다시 대조한다.
3. 모델은 매 턴 승인 범위 안에서 주소 확인(`list`)이나 읽기(`read`)를 요청하고, 결과를 다시 관찰한다. 매 턴 전에 기관 정책을 다시 검사하고, 상태 줄에 진행 횟수를 표시한다. Ctrl+Shift+M으로 취소할 수 있다.
4. 범위 전체를 읽은 뒤 교체 제안(`propose_edit`)을 하면 기존 「AI 본문 변경 확인」 창이 열린다. 통합 브랜치 병합 뒤에는 일반 Agent 편집과 같은 구조 목록 승인 창(`confirm_structured_agent_edit`, N029)을 쓴다. 승인하면 기존 `AGENT_APPLY_MESSAGE`·`apply_document_review` 경로(사본 저장·재열기 검사, 업무 이력, 읽은 범위 영수증, 한 번 Undo)로 적용한다.
5. 적용 뒤 같은 범위를 다시 읽어 승인한 문구와 같은지 확인하고, 그 결과(글자 수와 확인 여부만)를 모델에 한 번 알려 마무리 설명(`complete`)을 받는다. 설명은 응답 창으로 보여 준다. 확인되지 않으면 실행을 즉시 닫고 재시도하지 않는다.

닫는 경우: 취소, 탭·선택·리비전·업무·정책 변경, 턴·조회·전송·시간 한도, 같은 조회 반복, 범위 밖 주소, 읽지 않은 범위의 제안, 두 번째 제안, 해석 불가·거절·요청 실패, 두 번째 503, 편집 거절·적용 불가·미확인. 편집 전 503은 사용자가 「본문 읽기 제안 재계획」을 승인할 때 한 번만 다시 요청한다. 편집 뒤 실패·취소·한도에서도 적용된 편집과 Undo 항목은 유지된다. 공급자는 OpenAI gpt-4.1-mini(엄격 도구 `agent_step`), 다른 OpenAI·Claude·Gemini·HyperCLOVA 모델(일반 텍스트 JSON), OpenAI 호환 로컬 모델을 지원한다.

**바꾼 파일.** `src/agent_loop.rs`(새, 상태 기계와 동기 실행 `drive`), `src/window_agent_loop.rs`(새, 창 호스트), `src/model_job.rs`(`ModelOutput::AgentTurn`, `spawn_agent_turn`과 시험 1건), `src/window.rs`(모듈 등록 2줄, 필드·초기화 2줄, 메뉴 분기 2줄, 완료 처리 분기 4줄), `src/window_agent_review.rs`(적용 직후 반복 실행 재개 4줄), `src/agent_review.rs`(`WindowAgentReview::selection` 접근자), `src/document_menu.rs`(메뉴 2개: 2131, 2132), `src/window_model_agent_test.rs`(시험 모듈 등록 3줄), `src/window_agent_loop_test.rs`(새), `apps/editor-native/.dosa/agent_loop.md`(새 계약).

**시험.**
- `--test native_n031_agent_loop`
  - `n031_agent_loop_observes_acts_once_and_verifies_in_both_formats`
  - `n031_agent_loop_closes_without_change_on_refusals_and_limits_in_both_formats`
  - `n031_agent_loop_keeps_one_commit_when_the_run_stops_after_it_in_both_formats`
  - `n031_agent_loop_steps_reject_stale_documents_replays_and_unverified_commits`
- 앱 단위: `model_job::tests::n031_agent_turn_runs_the_port_off_thread_and_keeps_failures_and_the_tab_guard`
- 격리 Win32(기능 `native-isolated-desktop-tests`, `model-loopback-tests`, `--include-ignored`): `window::window_model_agent_test::n031_agent_loop_test::n031_agent_loop_menu_reads_edits_once_and_verifies_in_both_formats` — HWP·HWPX 각각 적용·503 재계획·편집 거절·턴 중 취소·선택 변경 5가지를 합성 OpenAI 루프백으로 확인한다.
- 회귀 확인 권장: `document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands`, `native_r10_context_boundary`(앱 모듈 `model_job.rs`·`agent_review.rs`를 경로로 포함), 기존 N032 `n032_regular_menu_reads_and_replans_without_document_edits`.

**외부 환경 필요.** 실제 OpenAI·Claude·Gemini·HyperCLOVA 계정, 기관망 HyperCLOVA, 실제 로컬 Qwen으로 다단계 실행 품질을 확인하는 일은 하지 않았다. 엄격 도구 스키마(`["integer","null"]` 형식)를 운영 OpenAI가 받는지도 실계정 확인이 필요하다.

**못 끝낸 것.**
- 한 실행은 선택한 한 문단 범위 하나만 읽고 고친다. 여러 문단·표·머리말에 걸친 다중 도구 실행은 범위 밖이다.
- 표 셀, 서식이 섞인 범위, 파일 없는 새 문서의 읽은 범위 영수증은 지원하지 않는다(새 문서는 적용과 Undo는 되지만 「최근 승인 편집 결과」에는 나오지 않는다).
- 실행 기록의 업무 저장은 R10 항목과 같은 이유로 남았다.
- 이 세션에서 컴파일하지 않았으므로 합본 빌드에서 타입 오류가 나올 수 있다. 오류를 받으면 바로 고친다.

## 통합 때 겹칠 수 있는 공유 파일

`src/window.rs`(필드·초기화·메뉴 분기·`finish_model_if_ready` 첫 분기), `src/window_agent_review.rs`(`apply_queued_agent_review` 끝), `src/document_menu.rs`(열거형·AI 메뉴 목록·ID 시험 목록, 새 ID 2131·2132), `src/model_job.rs`(`ModelOutput` 변형, 새 함수, 시험), `src/model_runtime/mod.rs`, `src/model_runtime/openai_bookmark.rs` 끝, `src/agent_review.rs` 접근자, `src/lib.rs` 모듈 목록, `src/window_model_agent_test.rs` 모듈 목록. 다른 세션이 `ModelOutput`에 변형을 더하면 `window.rs`의 완료 처리 `match`는 첫 분기만 추가했으므로 그대로 합칠 수 있다.
