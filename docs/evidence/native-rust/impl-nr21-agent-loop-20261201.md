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

## 2차 (2026-12-01)

통합 담당 요청 순서(G083 → R10 → N031)대로 진행했다. 각 항목 전에 `claude/native-integration-20261201`을 먼저 병합했다. 이번에도 빌드·시험·GUI 실행은 하지 않았다.

커밋: `a3b36f811` 포트 라우터·엄격 도구 주입 기반 · `e989bcebc` A0xx 구조화 편집 메뉴 · `b9ede1df1` G086 후보 · `93da44c6c` N032 읽기 제안 · `d17b35a3a` Agent 반복 실행의 OpenAI 포트 · `e989de04b` R10 업무 저장 · `766793c66` N031 여러 문단 · `41705b58c` N031 적용 결과 영수증 · 이 절의 커밋.

### G083 · 기존 메뉴를 제공자 Port로 이관

- **포트 라우터.** 새 `src/model_port_router.rs`(`model_job::ports`)만 제공자 어댑터를 만든다. 격리 Win32 시험의 합성 루프백 선택도 여기 한 곳으로 모았다. 작업 코드는 시험과 배포에서 같다. 반환형은 `StrictPort`·`TextPort`·`UsagePort`(`Arc<dyn … + Send + Sync>`)다.
- **Port 트레이트.** `model_runtime`에 `UsageTextPort`(토큰 사용량을 함께 돌려주는 텍스트 요청)를 추가했다. `ProviderPort`·`StrictToolPort`·`UsageTextPort`에 `Arc<T>` 위임 구현을 넣어 공유 포트를 그대로 쓸 수 있게 했다.
- **A0xx 구조화 OpenAI 메뉴**(책갈피, 표 행·열, 셀 서식, 구역, 머리말·꼬리말, 스타일, 번호 등 `spawn_openai_edit`를 쓰는 모든 메뉴): `spawn_openai_edit`는 이제 `spawn_openai_edit_with(ports::openai_strict(..), ..)`를 호출한다. 각 명령의 도구 이름·스키마·고정 지시·인수 검사(도구 계약)는 그대로 두었다. 대신 `OpenAiResponses::over_strict_port(port)`로 실제 전송을 주입한 `StrictToolPort`에 맡긴다. 동의·공급자·모델(gpt-4.1-mini) 검사는 포트에 들어가기 전에 계속 실행된다. 메서드를 옮기지 않아 다른 세션의 메뉴 추가와 충돌하지 않는다.
- **G086 후보 비교**: `spawn_openai_body_candidates` → `spawn_body_candidates_over(ports::openai_usage(..))`. 회차·수렴·취소·사용량 기록 로직은 그대로다.
- **N032 읽기 제안**: `spawn_openai_read_suggestion`이 `ports::openai_text(..)`를 받는다.
- **N031 Agent 반복 실행**: OpenAI 엄격 도구·텍스트 포트를 라우터에서 받는다. 창 코드의 시험 전용 분기를 없앴다.
- **바꾼 파일**: `src/model_port_router.rs`(새), `src/model_job.rs`(모듈 등록과 세 spawn 함수 머리, 시험 2건), `src/model_runtime/mod.rs`, `src/model_runtime/openai.rs`(필드 `strict`, `over_strict_port`, `UsageTextPort` 구현), `src/model_runtime/openai_bookmark.rs`(`send_strict_tool`의 포트 위임 4줄), `src/window_agent_loop.rs`.
- **시험**
  - `--test native_g083_agent_ports`: `g083_structured_edit_contracts_run_over_an_injected_strict_tool_port`
  - 앱 단위: `model_job::tests::g083_body_candidates_run_over_an_injected_usage_port`, `model_job::tests::g083_read_suggestion_accepts_a_shared_router_port`
  - 회귀: 기존 A0xx·G086·N032 격리 Win32 루프백 시험 전체. 라우터가 같은 루프백 포트를 꺼내므로 전송 바이트는 같아야 한다.
- **남은 것**: G125 표 넘침 읽기(`generate_layout_observation`), A001 새 문서 초안(`generate_body_draft`), Ctrl+Shift+R 재작성(`generate_body_tools`)과 Claude·Gemini·HyperCLOVA 재작성은 아직 구체 어댑터의 전용 응답 해석을 쓴다. 요청 목록(A0xx·G086·N032)에 없었고, 응답 해석 계약을 포트로 나누는 별도 설계가 필요해 이번에는 옮기지 않았다.

### R10 · 실행 기록의 업무 저장

- **사용자 동작**: Agent 반복 실행이 끝나고(모델 요청이 한 번이라도 있었을 때) 실행을 시작한 업무 채팅이 있으면 별도 확인창 「AI 실행 기록 저장」(기본 아니오)이 횟수와 결과를 보여 준다. 예를 누를 때만 그 채팅에 기록한다. 실행 중 채팅·업무·리비전·스냅샷이 바뀌었으면 묻지 않거나 저장하지 않는다. 저장한 기록은 업무 채팅 보기의 「저장된 AI 단계 실행 기록」에 요약으로 보인다. 기록에는 문서 내용·지시·응답·경로·모델 이름이 없다.
- **형식**: `workspaces::AgentRunActivity { run: ActivityRunId, record: AgentRunRecord }`. `ChatThread.agent_runs`에 채팅당 최대 64건 보관한다. 같은 실행 ID는 한 번만 저장하고, 내용이 다르면 충돌로 거절한다. 이 기록이 있는 스냅샷은 **스키마 3**으로 쓴다. 스키마 1·2 파일에 기록이 있으면 손상으로 거절하므로, 이전 실행 파일이 새 기록을 잘못 읽지 않는다. 기록이 없으면 이전처럼 1·2로 쓴다.
- **바꾼 파일**: `src/workspaces/activity_record.rs`(새 레코드·검토·승인·추가 API, 파일 끝), `src/workspaces/model.rs`(필드·추가·검증), `src/workspaces/store.rs`(스키마 3), `src/workspaces/store_tests.rs`(미래 스키마 시험 값 3 → 4), `src/workspaces/mod.rs`, `src/agent_run_record.rs`·`src/agent_context.rs`(serde), `src/workspace_chat_view.rs`(표시), `src/window_agent_loop.rs`(저장 동의).
- **시험**
  - `--test native_r10_agent_context`: `r10_agent_run_records_persist_in_their_chat_only_after_approval`
  - `workspaces::store::tests`의 미래 스키마 시험(값 변경)
  - Win32 `n031_agent_loop_menu_reads_edits_once_and_verifies_in_both_formats`: 적용 사례의 저장 확인과 저장 내용 대조를 추가했다.

### N031 · 여러 문단, 영수증

- **여러 문단(엔진·호스트 계층)**: `AgentLoop::with_ranges`로 서로 다른 문단의 승인 범위 최대 8개(합계 4,000자)를 한 실행에서 읽는다. 모델은 `{"action":"propose_edit","edits":[{"slot":…,"replacement":…}]}`로 읽은 범위들을 한 번에 제안한다.
  - `DocumentEditFacade::resolve_batch`가 범위마다 전후를 보여 주고, 하나라도 거절하면 전체를 거절한다.
  - 승인하면 `replace_text_batch`로 **한 번의 Undo**로 적용하고, 같은 문단 안의 위치 이동을 반영해 범위마다 다시 읽어 확인한다.
  - 읽지 않은 slot, 범위 밖 slot, 중복 slot, 여러 범위 실행에서 slot 없는 단일 제안은 거절한다.
  - 요청에는 각 범위의 주소만 `scopes`로 넣는다.
  - 엄격 도구 스키마에 `edits`를 추가했다. 단일 범위 실행의 요청 모양은 그대로다.
- **적용 결과 영수증(파일 없는 새 문서 포함)**: 실행이 커밋한 범위들의 위치·전후 글자 수·리비전을 창에 보관한다. 「최근 AI 실행 기록…」은 지금 문서에서 같은 리비전의 범위를 다시 읽어 결과를 보여 준다(그대로 확인됨 / 확인하지 못함 / 그 뒤 바뀜). 디스크 파일을 보지 않으므로 저장하지 않은 새 문서에서도 동작한다.
- **바꾼 파일**: `src/agent_context.rs`(여러 범위, `SlotEdit`, `ProposeEdits`, 스키마), `src/agent_loop.rs`(`with_ranges`, `ranges`, `committed_all`, `EditsProposed`), `src/agent_ports.rs`(`EditResolution::AppliedBatch`, `resolve_batch`), `src/window_agent_loop.rs`(영수증, 일괄 제안 거절 분기).
- **시험**
  - `--test native_n031_agent_loop`: `n031_agent_loop_edits_two_paragraphs_as_one_undo_in_both_formats`, `n031_agent_loop_refuses_unsafe_multi_range_proposals_in_both_formats`
  - Win32 시험에 적용·Undo 전후 영수증 단언을 추가했다.
- **못 끝낸 것과 이유**
  - **창에서 여러 문단 실행**: 편집기의 본문 선택이 한 문단 안으로 정의되어 있다(`Preview::selected_bytes`가 캐럿 문단만 반환). 여러 문단을 고르는 선택 모델과 일괄 승인 창이 없으므로, 창 메뉴는 단일 범위 실행만 시작한다. 일괄 제안이 오면 실행을 닫는다. 엔진·호스트 계층과 시험은 준비됐다.
  - **표 셀·머리말**: 읽기 문맥(`ApprovedDocumentContext`)과 편집 파사드가 본문 문단만 다룬다. 셀·이야기(머리말·꼬리말) 주소용 읽기 예산·편집 경계를 새로 설계해야 한다.
  - **서식이 섞인 범위**: 승인 경로(`AgentEditCapture`)와 엔진이 서로 다른 글자 모양을 가로지르는 교체를 보호 범위로 거절한다(A003·N030의 기존 결정). 서식 구간별 대응 규칙 없이 열면 서식이 바뀌므로 열지 않았다.
  - **외부 환경 필요**: 실계정 다단계 품질, 엄격 도구 스키마(`edits` 배열과 null 허용)를 운영 OpenAI가 받는지 확인.

### 2차 통합 때 겹칠 수 있는 공유 파일

`src/model_job.rs`(spawn 함수 머리 3곳, 모듈 1줄, 시험), `src/model_runtime/{mod.rs, openai.rs, openai_bookmark.rs}`, `src/workspaces/{activity_record.rs 끝, model.rs, store.rs, store_tests.rs 1줄, mod.rs 1줄}`, `src/workspace_chat_view.rs`(`recent_transcript`), `src/agent_*`·`src/window_agent_loop*.rs`(이 세션 전용).

## 3차 (2026-12-01)

통합 담당의 3차 지시: G083 남은 메뉴의 Port 이관과 N012 Agent 연결. 메뉴마다 통합 브랜치를 먼저 병합하고 커밋했다. 빌드·시험·GUI 실행은 하지 않았다.

커밋: `72be3878a` 포트 추가 · `429eec338` G125 · `d397bfd95` A001 · `b97e8beab` OpenAI 재작성 · `415ed2625` Claude 재작성 · `bab316b00` Gemini 재작성 · `4e37d83ed` HyperCLOVA 재작성 · `0099a980b` N012 연결 · 이 절의 커밋.

### G083 · 남은 메뉴의 제공자 Port 이관

- **새 Port**(`src/model_runtime/ports.rs`, `mod.rs`에서 재노출)
  - `ShapedTextPort` + `TextShape::{BodyDraft, LayoutObservation}`: 정해진 모양의 텍스트 응답 하나.
  - `BodyToolPort`: 본문 교체 도구 한 회차. 공급자 고유의 응답 바이트를 그대로 돌려주고, 해석은 기존 로컬 디코더가 한다.
  - 네 어댑터(OpenAI·Claude·Gemini·HyperCLOVA)가 기존 메서드로 이를 구현한다. `Arc` 위임 구현도 있다.
- **라우터**(`src/model_port_router.rs`): `openai_shaped(..)`와 `body_tools(provider)`를 추가했다.
- **G125 표 넘침 읽기**: `spawn_openai_layout_audit` → `spawn_layout_audit_over(ports::openai_shaped("G125"))`. 응답의 모델이 승인한 모델과 다르면 거절하는 검사(`complete_text`)를 함께 적용한다.
- **A001 새 문서 초안**: `window_model_requests.rs`의 시험 전용 분기를 없애고 `ports::openai_shaped("A001")`의 `TextShape::BodyDraft`로 요청한다.
- **Ctrl+Shift+R 재작성**: `spawn_body_tool_rewrite(port, ..)`를 새로 두었다. 기존 `spawn_{openai,anthropic,gemini,hyperclova}_rewrite`는 이 함수로 위임하는 얇은 함수가 됐다. `spawn_chat_or_rewrite`의 배포 경로 네 곳은 `ports::body_tools(ProviderId::…)`를 받는다. 격리 시험의 합성 전송 선택 분기는 그대로다.
- **남은 직접 생성**: `spawn_request`(일반 질문)는 여전히 네 어댑터를 직접 만들어 기존 `ProviderPort`로 넘긴다. 이미 Port 경계를 지나며 이번 목록에 없어서 두었다.
- **바꾼 파일**: `src/model_runtime/ports.rs`(새), `src/model_runtime/mod.rs`(2줄), `src/model_port_router.rs`, `src/model_job.rs`(G125·재작성 함수와 시험 1건), `src/window_model_requests.rs`(A001 분기).
- **시험**
  - 앱 단위: `model_job::tests::g083_rewrites_and_shaped_requests_run_over_injected_ports`
  - 회귀: 기존 G125·A001·OpenAI/Claude/Gemini/HyperCLOVA 재작성 격리 Win32 루프백 시험. 같은 어댑터가 Port 뒤에 있으므로 전송 바이트는 같아야 한다.

### N012 · 글자 스타일 정의 변경 Agent 연결

nr11-style-defs가 남긴 공개 API(`agent_review::character_style_definition::{CharacterStyleDefinitionCall::parse, CharacterStyleDefinitionReview::{capture, check, approve, structure_units}, ApprovedCharacterStyleDefinition::apply}`)를 그대로 썼다. 그 파일은 고치지 않았다.

- **사용자 동작**: AI 메뉴 「OpenAI 글자 스타일 정의 변경 제안…」(ID 2133)
  1. 소유 레코드를 가진 글자 스타일 목록을 보여 주고, 사용자가 이름을 입력해 고른다. 대상은 모델이 아니라 사용자가 정한다.
  2. 기존 전송 확인 창에서 지시를 고치고 승인한다. 보내는 것은 스타일 이름과 요청 문구뿐이고, 본문과 파일 이름은 보내지 않는다. 승인 뒤 탭·리비전·기관 정책을 다시 확인한다.
  3. 포트 라우터의 OpenAI 엄격 도구 `set_character_style_definition`(모든 속성 필수, 바꾸지 않을 속성은 null)으로 한 번 요청한다. 기존 모델 작업 슬롯에서 실행되므로 Ctrl+Shift+M 취소와 창 종료 처리가 그대로 적용된다.
  4. 응답의 `style`이 고른 이름과 다르면 버린다. null을 빼고 nr11의 `CharacterStyleDefinitionCall::parse`로 검사한다.
  5. `prepare_character_style_definition`이 같은 형식 사본에서 사전 검증하고 표준 검토 대기열에 올린다. 승인 창은 기존 구조 목록 창을 쓰고 스타일 구조 단위를 보여 준다. 승인하면 `AGENT_APPLY_MESSAGE` → `apply_document_review` → `apply_character_style_definition`으로 한 번 적용하고 Undo 한 번으로 되돌린다.
- **바꾼 파일**
  - `src/window_character_style_agent.rs`(새, `window_agent_loop.rs`의 자식 모듈)
  - `src/preview/character_style_agent.rs`(새, `preview.rs` 모듈 선언 2줄)
  - `src/model_session.rs`(`PendingDocumentEdit::CharacterStyleDefinition`, 승인 분기)
  - `src/agent_edit_controller.rs`(준비 함수와 적용 분기)
  - `src/review_structure.rs`(구조 단위·종류 2곳)
  - `src/window_agent_loop.rs`(요청 슬롯과 완료 라우팅)
  - `src/document_menu.rs`(메뉴 1개), `src/window_menu_dispatch.rs`(1줄)
- **작업 종류**: 별도 `ModelOutput` 변형이나 `ModelCommand`를 만들지 않았다. 대신 1차의 `ModelOutput::AgentTurn`(`ModelJob::spawn_agent_turn`)을 엄격 도구 포트와 함께 썼다. 공유 파일 `window_model_requests.rs`·`window_model_completion.rs`의 큰 `match`를 건드리지 않기 위해서다.
- **시험**
  - 앱 단위: `window::window_agent_loop::character_style::tests::n012_strict_reply_is_bound_to_the_locally_chosen_style`
  - nr11 시험: `agent_review::character_style_definition::tests::*`(검토·사전 검증·단회 적용)
  - 회귀: `document_menu::tests::win32_menu_ids_match_only_genuine_menu_commands`
- **못 한 것**: 이 메뉴의 격리 Win32 루프백 시험은 작성하지 않았다. 정의 편집 공개 API와 검토는 nr11 시험이 양형식으로 다루고, 이 세션은 연결 코드와 응답 해석 시험만 썼다. 실계정 확인은 외부 환경이 필요하다.

### 3차 통합 때 겹칠 수 있는 공유 파일

`src/model_job.rs`(재작성·G125 함수, 시험), `src/window_model_requests.rs`(A001 분기), `src/model_session.rs`(`PendingDocumentEdit`에 변형 추가 — 다른 세션이 이 `enum`을 전부 나열하는 `match`를 새로 쓰면 이 변형을 넣어야 한다), `src/agent_edit_controller.rs`, `src/review_structure.rs`, `src/document_menu.rs`(ID 2133), `src/window_menu_dispatch.rs`, `src/preview.rs`(모듈 선언).

## 4차 (2026-12-01)

통합 담당의 4차 지시: N031에서 "편집기 설계 때문에 막혔다"고 남긴 부분 — 창의 여러 문단 실행, 서식이 섞인 범위, 가능하면 표 셀·머리말 범위. 시작 전과 항목마다 통합 브랜치를 병합했고(`6db17e4fb`, `ec1711012`, 셋째 항목 전에는 통합 브랜치가 그대로여서 병합할 것이 없었다), 항목마다 커밋했다. 빌드·시험·GUI 실행은 하지 않았다. 아래 시험은 모두 작성만 했고 돌리지 않았다.

커밋: `e823dd61e` 여러 문단 실행 · `095e81461` 서식이 섞인 범위 · `2c16c4501` 표 셀·글상자 초점 거절 · 이 절의 커밋.

### N031 · 창에서 여러 문단 Agent 실행

- **선택 모델**(`src/agent_scope.rs`, 라이브러리 새 모듈): `span_ranges(editor, version, start, end)`가 본문 span을 문단 경계에서 잘라 문단마다 범위 하나를 문서 순서로 돌려준다. 글자가 선택되지 않은 문단(빈 문단, 문단 끝에서 시작한 span)은 범위를 만들지 않는다. 한도는 실행이 스스로 거는 것과 같다(`AgentLoop::with_ranges`와 맞춤).
  - 범위 최대 `MAX_SCOPES`(8)개, 선택 글자 합계 최대 `MAX_READ_CHARACTERS`(4,000)자, span이 걸친 문단 최대 `MAX_PARAGRAPHS`(40)개.
  - 한 구역 안만. 다른 구역에 걸치면 `OtherSection`.
  - 범위마다 `is_editable_body_selection`을 확인한다. 표 기준 문단·보호 문단이 섞이면 `NotBody`.
  - `SpanError::describe()`가 상태 줄 문장을 준다.
- **Preview 쪽**(`src/preview/agent_multi_range.rs`, `preview.rs`는 모듈 선언 2줄과 아래 두 곳만 고침)
  - `agent_selection_ranges()`: `BodySelection::span`으로 현재 span을 범위 목록으로 바꾼다. `selected_bytes`(한 문단 안의 선택)는 다른 명령이 그대로 쓴다.
  - `capture_agent_scope_review()`: 실행이 묶이는 검토를 만든다.
  - `matches_agent_review_selection`: span 검토면 현재 span이 같은 범위들로 잘리는지 비교한다(`matches_agent_span`).
  - `apply_agent_tool_review_with`: span 검토면 현재 span이 같을 때만 검토의 첫 범위를 선택으로 넘긴다(`agent_review_apply_selection`). 그래서 기존 `WindowAgentReview::apply`의 범위 대조가 그대로 동작한다.
  - `describe_agent_scope()`: 읽기 승인 창에 범위마다 주소와 정확한 문구를 보여 준다.
- **일괄 승인 창**(`src/agent_review/multi_range.rs`, `agent_review.rs`의 자식 모듈): 새 검토 타입을 만들지 않고 기존 `WindowAgentReview`를 span으로 넓혔다.
  - `capture_scope(editor, version, ranges)`: 범위 1~8개, 한 구역에서 문단 순서대로 문단마다 하나, 표 기준 문단은 거절한다.
  - 슬롯은 범위마다 하나다. 그래서 기존 `structure_units`가 범위마다 「본문 문단」 구조 단위 하나를 만들고, 「AI 본문 변경 확인」 구조 목록 창에 모든 범위가 한 번에 나온다(변경 비교 세션의 `review_structure` 단위 재사용).
  - 적용은 기존 경로 그대로다. 같은 형식 사본 저장·재열기 검증(`preflight_copy`) 뒤 `replace_text_batch_for_preview`로 한 번 커밋하므로 Undo 한 번에 모든 범위가 돌아온다. 캐럿은 마지막 문단의 편집 끝으로 간다.
  - `WindowAgentReview`에는 `span` 표시와 문단까지 담는 `caret`만 더했다.
- **창 실행**(`src/window_agent_loop.rs`)
  1. `capture_agent_scope_review()`로 범위들을 잡는다.
  2. span이면 「문서 읽기 승인」 창에 범위마다 「구역·문단·글자 수 + 문구」를 보여 준다. 승인 뒤에도 같은 span·같은 문구인지 다시 확인한다.
  3. 전송 확인 창에 「문단 a–b 중 n개 범위 · m자」를 표시한다.
  4. 범위가 여럿이면 `AgentLoop::with_ranges`, 하나면 기존 `AgentLoop::new`로 시작한다. 승인 context에는 모든 범위를 넣는다.
  5. 턴 가드도 `capture_scope`로 같은 범위에 묶인다.
  6. `LoopStep::EditsProposed`는 이제 실행을 닫지 않는다. `review_agent_loop_edits`가 제안마다 범위의 slot을 찾아 한 검토(도구 호출 여러 개)로 기존 승인 경로에 올린다.
  7. 적용 결과는 범위마다 `AppliedEdit`로 되읽어 `AppliedBatch`로 실행에 돌려준다. 같은 문단 안의 앞선 편집에 따른 이동도 계산한다.
  8. 영수증(「최근 AI 실행 기록…」)은 2차의 여러 범위 표시를 그대로 쓴다.
- **시험**
  - 라이브러리: `native_n031_agent_loop::n031_window_span_cuts_into_the_ranges_a_run_can_start_with` — 빈 문단 건너뛰기, 문단 끝 시작, 한 문단 span, 역순·문자 경계·다른 구역·40문단·9범위·4,001자 거절, 결과 범위로 `with_ranges` 시작.
  - Win32 루프백(무시 표시, 격리 데스크톱): `n031_agent_loop_menu_edits_a_selection_across_paragraphs_once_in_both_formats`
    - 두 문단 span, 읽기 승인 1회·변경 확인 창 1회·적용 예약 1회를 확인한다.
    - 전송 내용에 선택 밖 글자가 없는지 확인한다.
    - 기록 `[Read, Read, ProposeEdit]`와 영수증 두 줄 확인을 본다.
    - 같은 형식 저장 → 재열기 → 두 문단 모두 편집 상태인지 본다.
    - Undo 한 번에 두 문단이 원문으로 돌아오는지, 원본 파일이 그대로인지 본다.
    - 9개 문단 span은 대화상자·요청 없이 상태 줄 거절로 끝나는지 본다.

### N031 · 서식이 섞인 범위

엔진 코드를 읽어 확인한 동작: 교체는 삭제 뒤 같은 자리에 삽입한다. 삽입한 글자는 앞 글자의 서식을 따른다(`rhwp` `Paragraph::insert_text_at_caret`가 삽입 위치와 같은 서식 경계를 뒤로 민다). 문단 처음(0)만은 경계를 밀지 않아, 삭제 뒤 0에 남은 서식을 따른다. 그래서 구간이 시작하는 자리에 새 글자를 쓰면 앞 구간 서식이 된다.

- **대응 규칙**(`src/agent_scope.rs`의 `ShapeRuns`)
  - 저장 글자 모양 경계를 `body_range_has_single_character_shape`로 글자 쌍마다 읽는다(`ShapeRuns::capture`).
  - `split(before, after)`가 승인된 교체 하나를 엔진 교체 여러 개로 나눈다. 새 글자는 모두 자기가 대신하는 구간 **안**에 들어간다.
    1. 공통 앞·뒤 글자는 건드리지 않는다. 바뀐 가운데만 교체한다.
    2. 순수 삭제는 항상 허용한다. 남는 글자는 제 서식을 지킨다.
    3. 한 구간 안의 변경은 교체 하나다. 그 구간의 시작(범위 시작이 다른 서식 뒤이거나 문단 처음인 경우 포함)에서 시작하면 구간의 첫 옛 글자를 따로 지우고, 새 글자는 그 뒤, 즉 구간 안에 넣는다. 그래서 길이가 달라도 된다.
    4. 여러 구간에 걸친 변경은 새 가운데 글자 수가 옛 글자 수와 같을 때만 허용한다. n번째 새 글자가 n번째 옛 글자의 구간을 받고, 구간마다 규칙 3을 따른다. 한 글자짜리 구간 뒤의 삽입은 다음 구간 첫 글자 삭제와 한 교체로 합친다(엔진 일괄 교체는 시작 위치가 겹치면 안 된다).
  - 조각은 기존 일괄 교체(오른쪽부터 적용)와 같은 형식 사본 검증을 그대로 지나며, Undo는 한 번이다.
- **거절 조건**: 아무것도 적용하지 않고 「AI 본문 변경 확인」 창도 열지 않는다. 오류는 `AgentEditError::MixedShape`.
  - 범위 안 구간 시작 자리에 끼워 넣기만 하는 삽입.
  - 범위 시작이 다른 서식 뒤일 때 그 자리 삽입.
  - 여러 구간에 걸쳤는데 새 가운데 글자 수가 다른 변경.
  - 한 범위의 구간이 `MAX_SHAPE_RUNS`(16)개 초과.
- **적용 범위**: Agent 실행의 범위만 이 규칙을 쓴다.
  - `AgentEditCapture::capture_shaped` → `AgentToolPort::begin_shaped` → `WindowAgentReview::capture_scope`. 한 범위 실행도 이제 서식이 섞여도 시작한다.
  - 다른 메뉴(Ctrl+Shift+R 등)의 `AgentEditCapture::capture`는 바꾸지 않았다. 지금처럼 서식이 하나인 범위만 받는다.
- **시험**
  - 라이브러리 순수: `n031_mixed_shape_split_inserts_every_new_character_inside_its_run` — 10가지 교체·거절, 한 글자 구간 합치기, 범위 시작 규칙, 조각을 오른쪽부터 적용한 결과가 승인 문구와 같은지, 시작 위치가 겹치지 않는지.
  - 라이브러리 엔진: `n031_mixed_shape_runs_are_read_from_stored_shapes_in_both_formats` — 굵게 구간을 저장·재열기한 뒤 경계와 시작 조건을 읽는지.
  - R10 경계(검토·사본 검증·적용 실경로): `native_r10_context_boundary::n031_span_review_writes_a_mixed_format_range_run_by_run_with_one_undo`
    - 거절 두 경우는 검토 전에 `MixedShape`로 끝나는지 본다.
    - 구간을 넘는 같은 글자 수 교체를 승인하면 글자마다 굵기가 원래 구간 그대로인지 본다.
    - 구조 단위 2개, 다른 이름 저장 → 재열기 후 굵기, Undo 한 번 뒤 원문 바이트 일치를 본다.

### 표 셀·머리말 범위 실행

이번 회차에는 구현하지 않았다. 막힌 곳은 실행의 주소 체계다. 실행의 wire 계약(`agent_step`의 `read`·`list`, scope 주소), `ApprovedDocumentContext` 읽기 facade, `EditScope`가 모두 본문 문단 주소(`Paragraph`)만 다룬다.

필요한 일:

1. 셀(`CellParagraph`)과 머리말·꼬리말 이야기 주소를 담는 scope 종류를 wire에 추가한다(엄격 도구 스키마와 `decode_action` 변경).
2. 그 이야기만 읽는 facade를 만든다.
3. 편집을 기존 단일 셀 검토(`prepare_simple_cell_text` → `PendingDocumentEdit::SimpleCellText`)와 머리말 검토(`prepare_header_footer_text`)로 보낸다.

이 두 검토는 다른 ID의 영역이라 이 세션은 건드리지 않았다. 대신 표 셀·글상자·병합 셀이 편집 초점을 가진 동안에는 그 뒤의 본문 선택으로 실행되지 않게 `SpanError::OtherStory`로 거절하게 했다(`2c16c4501`). 머리말·꼬리말 글은 대화상자로 편집하므로 본문 선택과 섞이지 않는다.

### 확인이 필요한 기존 동작 (고치지 않음)

엔진 코드를 읽어 본 바로는 A003의 기존 단일 서식 경로(`AgentEditCapture::capture`)에 두 가지 의심이 있다. 이 세션의 ID가 아니어서 고치지 않았다. `ShapeRuns::split`의 규칙 3을 그 경로에 쓰면 둘 다 피할 수 있다. 실행 시험으로 확인이 필요하다.

- 선택 시작이 서식 경계일 때 같은 길이 교체를 허용하는데, 새 글자가 앞 구간 서식을 물려받을 수 있다.
- 문단 처음에서 다음 구간 직전까지의 구간 전체를 고르면 새 글자가 다음 구간 서식을 받을 수 있다.

### 4차 통합 때 겹칠 수 있는 공유 파일

- `src/agent_review.rs`
  - `AgentEditError::MixedShape` 변형 추가. 이 `enum`을 전부 나열하는 `match`가 새로 생기면 넣어야 한다.
  - `AgentEditCapture`·`AgentEditProposal` 필드.
  - `AgentToolScope::capture_with`, `AgentToolPort::begin_shaped`, `WindowAgentReview`의 `caret`·`span` 필드와 `preview_text`·`apply`의 캐럿 줄.
- `src/preview.rs`: 모듈 선언, `matches_agent_review_selection`, `apply_agent_tool_review_with`의 각 1~3줄.
- `src/lib.rs`: 모듈 선언 2줄.
- `src/window_agent_loop.rs`
- `tests/native_r10_context_boundary.rs`: 끝에 시험 1건 추가.

## 5차 (2026-12-01)

통합 담당의 5차 지시: 4차에 남긴 표 셀 범위 실행과 머리말·꼬리말 범위 실행. 시작 전(`92963ad0e`, 빨리 감기)과 창 연결 커밋 전(`b3370fc93`)에 통합 브랜치를 병합했다. 빌드·시험·GUI 실행은 하지 않았다. 아래 시험은 작성만 했다.

커밋: `2b7eae71d` 실행 계약(라이브러리) · `d40fdb16b` 창의 표 셀·머리말 실행 · 이 절의 커밋. 표 셀과 머리말·꼬리말은 한 포착·전달 모듈(`window_story_agent.rs`)을 같이 써서 창 쪽은 커밋 하나로 묶었다.

### 이야기(story) 실행 계약 (라이브러리)

실행 엔진(`AgentLoop`)은 문서를 `DocumentReadFacade`로만 보고 주소를 `Paragraph`·`TextRange`로 다룬다. 엔진은 고치지 않고, 이야기 실행은 같은 타입을 **이야기 좌표**로 쓴다. `Paragraph { section: 0, index: i }`는 그 표 셀·머리말 안의 i번째 문단이다.

- `agent_context::{StoryKind, StoryLabel}`: 이야기 종류(표 셀·머리말·꼬리말)와 문서 글이 없는 위치 이름. 위치 이름은 120자 이하이고 제어 문자는 넣을 수 없다.
- `AgentContextBuilder::set_story`: 매 턴 내용에 `"story": {kind, location, addresses}`를 넣는다. 주소가 본문 문단이 아니라 이야기 안 문단 번호라는 설명을 함께 보낸다. 본문 실행의 내용은 바뀌지 않는다.
- `AgentLoop::with_story(instruction, story, targets, limits, tab)`: 범위 하나짜리 이야기 실행.
- `agent_story::{ApprovedStoryContext, StoryReadFacade}`(새 모듈)
  - 승인한 리비전의 이야기 글을 받아 읽는다. 조회할 때마다 같은 편집기·같은 리비전인지 먼저 확인하므로, 읽는 글은 늘 실제 글과 같다.
  - 읽기 예산·겹침 계산·"읽은 뒤에만 편집"·편집 범위 규칙은 본문(`ApprovedDocumentContext`)과 같다.
  - 목록은 이야기 안 문단 주소만 준다. 엔진이 읽기를 승인 범위 안으로 묶으므로 승인 범위 밖 글은 읽을 수 없다.
- `document_context.rs`: `length`·`merge_window`를 `pub(crate)`로만 바꿨다.
- 시험: `native_n031_agent_loop::n031_story_run_names_its_story_and_reads_only_the_approved_cell_text` — 내용에 story 표시, 읽기 전 글 없음, 범위 밖 문단·본문 구역 읽기와 읽기 전 제안 거절, 리비전 변경 시 Stale, 적용 관찰.

### 표 셀 범위 실행

- **시작 조건**: 일반 표 셀(직접 표, 병합되지 않음)의 한 문단 안에서 글자를 선택한 상태(셀 초점)에서 「AI로 선택 범위 읽고 고치기(단계 실행)…」를 실행한다.
- **포착**: 기존 셀 편집 승인 경로의 `SimpleCellTextTarget`을 `capture_simple_cell_text`로 잡는다. 거절 조건은 그 경로 그대로다.
  - 중첩 표, 병합 셀, 개체가 든 문단, 4,000자 초과, 표시 쪽과 다른 쪽, 읽기 전용 원본, 셀 편집이 보호된 탭.
- **승인 두 번**
  - 「문서 읽기 승인」에 위치(쪽·구역·문단의 표·행·열·셀 문단)와 선택 글을 보여 준다.
  - 전송 확인에는 「선택한 표 셀(…)」로 범위를 밝힌다. 승인 뒤 `check_simple_cell_text`로 같은 선택인지 다시 확인한다.
- **이야기**: 셀 문단 하나이고, 실행 범위는 선택 부분이다. 모델은 선택 밖 글을 읽을 수 없다.
- **제안 → 승인 → 적용**
  1. 기존 셀 명령처럼 업무 보호(`month_fill_workspace`)를 묶는다.
  2. `prepare_simple_cell_text` → `PendingDocumentEdit::SimpleCellText`로 올린다.
  3. 같은 「AI 본문 변경 확인」 구조 목록 창(구조 단위 「표 셀」)에서 승인받는다.
  4. `AGENT_APPLY_MESSAGE` → `apply_simple_cell_text`로 적용한다. 같은 형식 사본 저장·재열기 검증을 거치고 Undo는 한 번이다.
  5. 적용 뒤 실제 셀 문단에서 승인 문구를 다시 읽어 실행에 돌려준다.

### 머리말·꼬리말 범위 실행

- **시작 조건**: 본문에 선택 없이 캐럿만 있고 셀 초점이 없을 때, 표시 쪽에 구역이 직접 선언한 전체 쪽 머리말·꼬리말이 있으면 이야기 실행이 된다.
  - 기존 이야기 편집 승인 경로(`capture_header_footer_text_target`)가 받는 것: 한 줄, 평이한 한 문단, 서식 구간 하나.
  - 둘 다 있으면 기존 선택 창(예=머리말, 아니요=꼬리말)이 「AI 실행 대상」 제목으로 묻는다.
  - 받을 수 있는 머리말·꼬리말이 없으면 지금처럼 본문 선택을 요구한다.
- **범위**: 기존 검토가 한 줄 이야기 전체를 바꾸므로 실행 범위도 그 줄 전체다.
- **제안 → 승인 → 적용**
  1. `prepare_header_footer_text_review` → `prepare_header_footer_text`로 `PendingDocumentEdit::HeaderFooterText`에 올린다.
  2. 같은 승인 창(구조 단위 「머리말·꼬리말」)에서 승인받는다.
  3. `apply_header_footer_text_review`로 적용한다. 엔진의 원자적 한 줄 교체가 자기 검사를 하고, Undo는 한 번이다. 이 경로에는 원래 같은 형식 사본 사전 검증이 없다. 두 줄로 넘치면 적용 단계에서 실패한다(기존 동작).
  4. 적용 뒤 실제 머리말·꼬리말을 다시 읽는다.
- **바뀐 동작**: 기존 머리말 메뉴는 모델에 글을 보내지 않았다. 이 실행은 「문서 읽기 승인」과 전송 확인을 따로 받은 뒤에만 머리말·꼬리말 글을 보낸다.

### 창 쪽 구조

- `window_agent_loop.rs`
  - `RunContext::{Body, Story}`와 `RunScope::{Body, Story}`로 본문·이야기 실행의 공통 단계(업무·기관 정책·전송 확인·모델·턴·기록)를 나눠 쓴다.
  - 승인 창 단계는 `confirm_agent_loop_review`로 모았다.
  - 이야기 실행은 본문 선택 가드를 묶지 않는다. 대신 이야기 facade의 리비전 확인과 탭 확인이 턴을 막는다.
  - 「최근 AI 실행 기록」의 본문 영수증은 본문 실행만 남긴다.
- `window_story_agent.rs`(새): 포착·읽기 승인·현재성 확인·제안 전달·되읽기.
- `preview/agent_multi_range.rs`: 셀·머리말 포착과 실제 글 되읽기. `preview.rs`는 고치지 않았다.
- 시험(Win32 루프백, 격리 데스크톱): `n031_agent_loop_menu_edits_a_table_cell_and_a_header_through_their_reviews_in_both_formats`
  - 표 셀·머리말 각각을 HWP·HWPX 두 형식으로 실행한다.
  - 내용에 story 표시가 있고, 선택 밖 글(이웃 셀·셀 나머지)·파일 이름을 보내지 않는지 본다.
  - 읽기 승인·변경 확인·응답·기록 창이 각 한 번인지, 기록 `[Read, ProposeEdit]`·검증 성공인지 본다.
  - 같은 형식 재열기 결과와 Undo 한 번 뒤 원문 복귀, 원본 파일 불변을 본다.

### 하지 않은 것

- **중첩 표 셀**(`NestedCellAddress`·`CellTablePath` 셀 경로)
  - 중첩 셀 글에는 Agent 승인 경로(`PendingDocumentEdit`)가 없다.
  - 있는 것은 모델 없는 지역 낱말 교체(영문·숫자 낱말, 64자 이하, 메시지 상자 승인)뿐이다.
  - 재사용하려면 중첩 표 영역(다른 ID)에 새 검토 종류가 필요해서 만들지 않았다. 셀 보기 초점에서는 실행이 지금처럼 `OtherStory`로 거절된다.
- **본문·표 셀·머리말을 한 일괄 승인에 섞기**
  - 두 기존 검토는 대상 하나만 갖는다.
  - 셀 검토는 실제 셀 선택을, 머리말 검토는 접힌 본문 캐럿을 요구해서 동시에 성립할 수 없다.
  - 서로 다른 이야기를 Undo 한 번으로 묶으려면 엔진의 이야기 간 일괄 편집이 필요하다.
  - 그래서 이야기 실행은 한 번에 이야기 하나·범위 하나이고, 승인 창은 같은 구조 목록 창을 쓴다.
- 병합 셀, 홀수·짝수 쪽 머리말, 여러 문단 머리말은 기존 검토가 거절하는 그대로 두었다.

### 5차 통합 때 겹칠 수 있는 공유 파일

- `src/agent_context.rs`: `StoryKind`·`StoryLabel`, 빌더의 `story` 필드와 `build`의 story 추가.
- `src/agent_loop.rs`: `with_story`·`story`.
- `src/document_context.rs`: 함수 2개 공개 범위.
- `src/lib.rs`: `agent_story` 모듈 선언.
- `src/preview/agent_multi_range.rs`
- `src/window_agent_loop.rs`: `start_agent_loop` 재구성, `RunContext`·`RunScope`, `confirm_agent_loop_review`.
- `src/window_story_agent.rs`(새)

## 6차 (2026-12-01) · G083 마무리

통합 브랜치 `3594763d3`를 병합한 뒤 작업했다. 빌드·시험은 하지 않았다.

- 일반 질문 `ModelJob::spawn_request`(참고 자료 유무 모두)는 이제 포트 라우터의 `ports::provider_text(provider)`가 고른 공식 텍스트 포트로 보낸다. 창·작업 코드가 공급자 어댑터를 직접 만드는 곳은 이것으로 남지 않는다(`model_job.rs`·창 파일 검색 기준).
- 보내는 바이트는 같다. 같은 공식 어댑터(`OpenAiResponses::new()` 등)를 `Arc` 포트로 감쌌을 뿐이고, `Arc` 위임 구현이 `generate`와 `generate_with_references`를 그대로 넘긴다. 격리 시험의 OpenAI 루프백 교체(`openai_text`)는 여기에 쓰지 않아 기존 시험 동작도 같다. 로컬 모델은 지금처럼 `InvalidModel`로 거절하고 자기 경로를 쓴다.
- 시험(작성만): `model_job::tests::g083_general_questions_run_over_an_injected_text_port` — 네 공급자 라우팅, 주입 포트로 답변, 다른 모델 동의는 포트에 닿지 않음, 다른 모델 이름의 답변 거절, 로컬 모델은 라우터 밖.
- 겹칠 수 있는 파일: `src/model_port_router.rs`(함수 1개), `src/model_job.rs`(`spawn_request`, 시험 1건).

## 7차 (2026-12-01) · G080·N032·G129 검증 시험

통합 브랜치 `7b9ea39ba`를 병합한 뒤 작업했다. 빌드·시험은 하지 않았다(작성만). 모델은 모두 스크립트 포트(`ScriptedModel`)나 단계별 호출로 주입하고 실계정은 쓰지 않는다.

- **G080** (`tests/native_n031_agent_loop.rs`, 커밋 `536c79998`)
  - `g080_agent_run_reads_and_edits_the_unsaved_snapshot_while_the_disk_stays_untouched`: 저장하지 않은 편집 위에서 실행. 저장본 승인은 StaleVersion. 원본 파일을 잠근 채 읽기·제안·승인·적용이 끝나고, 전송에는 미저장 글만 간다. Undo 두 번이 Agent 편집과 사용자 편집을 차례로 되돌린다. 디스크 바이트는 그대로다.
  - `g080_revision_race_after_the_proposal_rejects_the_edit_and_keeps_the_users_change`: 제안 뒤 사용자가 다른 문단을 고치면 검토자에게 묻지 않고 Rejected → EditRejected, 기록 일치. Undo는 사용자 편집만 되돌린다.
- **N032** (같은 파일, 커밋 `d932537b1`)
  - `n032_replan_once_then_a_failure_after_the_commit_is_never_retried_and_the_partial_state_is_kept`: 변경 전 503은 승인된 재계획 한 번, 커밋 뒤 503은 RequestFailed로 끝나고 다시 시작·응답·해결을 받지 않는다. 부분 상태(검증된 커밋 1건, 재계획, 4턴)가 일관된 기록·요약·세션 기록으로 남고 Undo는 한 번이다.
  - `n032_tool_failures_and_revision_races_stop_the_run_without_retry_or_change`: 범위 밖 도구 호출은 OutsideScope, 응답 대기 중 사용자 편집은 Stale. 둘 다 글을 읽지 않고, 재시도하지 않고, 문서에 Agent 변경이 없다.
- **G129** (커밋 `0da32730e`, `ed8662648`)
  - 구현: DOCX 본문 마지막 구역의 `w:pgSz` 용지 크기와 방향을 HWPX 사본에 옮긴다. 엔진이 받는 크기만 쓰고, 여백은 기본값이다(DOCX와 HWP의 머리말 여백 기준이 달라서 옮기지 않는다). 검토에 "Section paper size and orientation are retained; …" 안내와 보고서 `preserved_paper`를 더했다. 기존 손실 문구는 그대로다.
  - `tests/g129_word_pdf_hwpx_copy.rs`(영향 지도에 등록):
    - `g129_docx_copy_keeps_source_paper_orientation_and_reading_order`: Letter·A4 가로·용지 없음·너무 작은 용지. 구역 하나, 모든 쪽 크기, 문단 순서, 낡은 승인 거절, 기존 대상 거절, 원본 바이트 보존.
    - `g129_docx_table_copy_keeps_paragraph_table_paragraph_order_on_landscape_letter`: 앞 문단–표(행 순서 셀)–뒤 문단 순서와 가로 Letter.
  - `src/pdf_copy.rs`: `g129_pdf_copy_keeps_page_order_on_disclosed_default_paper` — 쪽 순서와 줄 순서, 쪽마다 새 쪽, 모든 쪽이 기본 용지.
  - 남은 것: PDF 원본의 쪽 크기(MediaBox)는 옮기지 않는다. 텍스트 추출기(pdftotext)가 쪽 크기를 주지 않아서, 별도 기하 원본과 크기별 구역 나눔·계획 해시 변경이 필요하다. 지금은 손실 안내("Original geometry … are omitted")로 밝힌다.

## 8차 (2026-12-01) · G083·N031 Agent 쪽 마무리

통합 브랜치 `963dd78f1`를 병합한 뒤 작업했다. 빌드·시험은 하지 않았다(작성만). 모델은 스크립트 포트와 단계별 호출로 주입한다.

- **G083** (커밋 `405a81355`)
  - 구현: 라이브러리 편집 facade(`ApprovedBodyEditFacade`)가 창의 검토와 같은 규칙(`agent_scope::ShapeRuns::split`)으로 제안을 서식 구간마다 나눠 쓴다. 전에는 서식이 섞인 범위를 거절했고, 구간 시작 뒤 길이가 바뀌는 교체에서 새 글자가 앞 구간 서식을 받을 수 있었다. 나눌 수 없는 제안은 검토자에게 묻기 전에 Rejected다. 조각은 한 번의 일괄 교체라 Undo는 한 번이다.
  - 시험: `native_g083_agent_ports::g083_agent_edit_facade_writes_mixed_format_ranges_run_by_run_in_both_formats` — 구간을 넘는 같은 글자 수 교체, 굵은 구간만의 더 긴 교체, 경계 끼워 넣기·다른 길이 거절, 글자마다 굵기·저장 재열기·Undo 한 번.
- **N031** (커밋 `80c392263`)
  - 구현: 표 셀·머리말 실행도 「최근 AI 실행 기록…」에 영수증을 남긴다. 표시할 때 실제 셀·머리말을 다시 읽어 승인 문구를 확인한다(`window_story_agent::StoryReceipt`).
  - 시험:
    - `native_n031_agent_loop::n031_agent_lists_reads_edits_and_verifies_with_only_approved_addresses_in_both_formats`: 관찰(목록은 승인 문단 주소만) → 도구(읽기 글·위치) → 편집 → 확인(`applied`·`verified`, 글 없음), 남은 예산, 진행 표시, 기록, Undo.
    - `native_n031_agent_loop::n031_agent_story_run_lists_only_its_approved_story_paragraph`: 이야기 실행의 목록은 승인한 이야기 문단만, 본문 구역 목록은 OutsideScope.
    - 기존 Win32 `n031_agent_loop_menu_edits_a_table_cell_and_a_header_through_their_reviews_in_both_formats`에 영수증 확인과 Undo 뒤 "확인하지 않음" 단언을 더했다.
- 남은 것: 라이브러리 facade와 `drive`는 아직 제품 바이너리에서 쓰지 않는다. 창은 같은 읽기 facade와 자기 검토 경로를 쓴다. 중첩 표 셀과 본문·셀·머리말 섞은 일괄 실행은 5차에 적은 이유로 남아 있다.

## 9차 (2026-12-02) · 통합 뒤 정합과 Win32 창 시험

통합 브랜치 `222229d42`를 병합했다. 빌드·시험은 하지 않았다(작성만).

- **통합 뒤 정합** (커밋 `4a41dd191`): 다른 세션이 넣은 `unsupported` 단계(G018)와 일괄 커밋의 `structures`(N029)를 이 세션의 이야기 실행·여러 문단 실행과 맞춰 읽었다. 이야기 실행은 범위가 하나라 `structures`가 붙지 않고, 창은 `presented_answer`를 쓴다. 한 곳만 고쳤다: `unsupported` 설명이 표를 예로 들어 표 셀 실행이 거절로 답할 수 있어서, 이야기 실행 내용에 "표 셀·머리말의 scope 문구를 바꾸는 일은 지원하는 편집, 표 구조·서식만 unsupported"라고 밝혔다.
- **Win32 창 시험** (커밋 위, `src/window_agent_loop_test.rs`, 격리 데스크톱·루프백 기능, 무시 표시)
  - 공통 진행 `decline_once_then_apply_once`: 메뉴 → 읽기 승인 → 전송 확인 → 루프백 답 → 검토 거절 한 번(적용 예약·리비전 없음) → 같은 제안 승인 한 번(적용·영수증) → Undo 한 번(원문, 더 되돌릴 것 없음, 원본 파일 그대로). 데스크톱 클로저는 일반 함수이고 `ModalWatchdog`를 쓴다.
  - `g083_agent_window_text_port_run_declines_once_then_applies_once_and_undoes_in_both_formats`: 엄격 도구가 없는 모델이 포트 라우터의 OpenAI 텍스트 포트로 턴을 보내는지(요청에 `tool_choice` 없음).
  - `n031_agent_window_span_run_declines_once_then_applies_once_and_undoes_in_both_formats`: 두 문단 선택의 엄격 도구 실행, 일괄 제안 거절 한 번·승인 한 번, Undo 한 번에 두 문단 복원.

## 교차 검토 (2026-12-02) · nr21-diff-view 시험

통합 `0d1c87e2d` 기준으로 nr21-diff-view 세션이 12-01 저녁 이후 추가한 시험 36개를 제품 코드·고정 자료와 대조해 읽었다. 빌드·실행은 하지 않았다.

- 대상
  - R07·G009·G084 14개: `reference_native_selection.rs`, `reference_selection_dialog.rs`, `temporary_references_tests.rs`.
  - N034·G126 7개: `model_runtime/*_reference_data_tests.rs`, `pdf_reference_tests.rs`.
  - Agent 시험 15개: `tests/native_reference_agent.rs` 9개, 메뉴 2311 `window_reference_question_test.rs` 3개, N029 3개.
- 결과: 고칠 시험 0개, 의심되는 제품 결함 0개.
  - 없는 메서드·서명, 오류 변형, 병합된 `agent_context.rs` 프로토콜 문구, 편집기 간 `DocumentVersion` 비교, 변수를 잡는 Win32 클로저, 감시기, 기능 게이트를 모두 확인했다.
- 실행 때 볼 것(결함 아님)
  - `excel_fixture`·`word_fixture`의 쓰지 않는 함수로 `dead_code` 경고가 난다.
  - `pdf_reference_tests.rs:56` 주석은 손으로 만든 쪽 글이다(pdftotext 출력과 줄 끝이 다르다).
  - `g084_selected_search_cites_only_the_chosen_source_and_reports_no_answer`의 마지막 `reads` 단언은 실패할 수 없다. 실제 보호는 읽기 클로저의 panic이다.
  - Win32 세 시험은 메시지 상자 글 컨트롤 ID 0xFFFF, 임시 폴더의 셸 파일 대화상자, WinHTTP 루프백 시간 같은 실행 조건에 기댄다.

## 교차 검토 2 (2026-12-02) · nr23-recipes 자정 이후

통합 `8d35ffcbf` 기준으로 nr23-recipes가 12-02 0시 이후 올린 커밋(`54bb303d6`, `9faee0ab7`)을 제품 코드와 대조해 읽었다. 빌드·실행은 하지 않았다.

- 대상(시험 3개·제품 수정 1건)
  - `g087_agent_window_menu_reruns_a_saved_recipe_through_its_review_and_undo_in_both_formats`
  - `g018_agent_window_refusals_show_no_success_and_change_nothing`(`src/window_agent_recipe_test.rs`)
  - `agent_recipe::decode_recipe_reply`의 JSON 객체 검사와 `tests/native_g087_agent_recipe.rs`의 `g087_agent_wire_refuses_every_reply_that_is_not_one_json_object`
- 결과: 고칠 시험 0개, 의심되는 제품 결함 0개.
  - 확인한 항목:
    - 메뉴 2134·`ModelAgentRecipe`, 대화상자 제목 3개와 `story_dialog::EDIT`
    - 반복 명령 검토 승인이 완료 처리 안에서 동기로 적용되는 점(`apply_reviewed_macro`)
    - 거절 때 남는 알림(`NOT_RUN`), `RecipeAgentEnd::describe` 문구, 실행 기록 요약의 첫머리(`RunEnd::describe`)
    - 테스트 전용 루프백 포트(`take_openai_loopback_port`), 데스크톱 클로저가 아무것도 잡지 않는 점, 공유 감시기
    - 승인한 수정은 리비전 비교 없이 본문으로 확인한다.
  - `RecipeRunProposal`은 `Debug`를 손으로 구현해서 `unwrap_err`가 컴파일된다.
  - 객체 검사는 이 세션의 `decode_action` 수정(`d8dcac810`)과 같은 방식이다. 모양을 먼저 보고, 필드는 원문에서 읽어 중복 키도 거절한다.
