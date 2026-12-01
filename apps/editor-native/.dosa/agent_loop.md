# Agent 관찰·도구 실행·결과 확인 반복

이 문서는 [Agent 반복 실행](../src/agent_loop.rs), [문서 읽기·편집 파사드와 제공자 포트](../src/agent_ports.rs), [요청 문맥 조립](../src/agent_context.rs), [실행 기록](../src/agent_run_record.rs), [창 연결](../src/window_agent_loop.rs)에 대응한다. 기존 [편집 승인 계약](agent_review.md)과 [모델 작업](model_job.md)을 그대로 사용한다.

## 자기 계약과 사용 계약

- 한 실행은 사용자가 고른 본문 한 문단 안의 범위 하나(최대 4,000 Unicode 스칼라)에만 묶인다. `AgentLoop`는 편집기, 제공자, 창, 시계를 소유하지 않는다. 호출자가 매 단계 읽기 파사드, 활성 탭, 경과 시간, 취소 여부를 넘긴다.
- 모델 요청 횟수, 문서 조회 횟수, 누적 전송 글자 수, 실행 시간은 `RunLimits`가 상한이다. 기본값은 6회·4회·24,000자·180초다. 한도에 닿으면 요청을 만들지 않고 실행을 닫는다.
- 모델은 `list`·`read`·`propose_edit`·`complete` 네 동작 중 하나를 JSON 객체 한 개로만 답한다. 알 수 없는 필드, 다른 도구 이름, 설명 글, 코드 블록 표시는 거절한다. 같은 조회 반복, 승인 범위 밖 주소, 읽지 않은 범위의 편집 제안은 실행을 닫는다.
- 편집 제안은 승인 범위 전체를 읽은 뒤 한 번만 할 수 있다. 실행은 제안을 호출자에게 넘기고, 호출자는 기존 승인 경로의 결과(`Declined`·`Rejected`·`Unchanged`·`Applied`)를 돌려준다. 적용된 편집은 같은 범위를 다시 읽어 승인한 문구와 길이·SHA-256이 같을 때만 확인된 것으로 본다.
- 확인된 편집 뒤 모델은 글자 수와 확인 결과만 관찰하고 `complete`만 답할 수 있다. 확인되지 않은 편집은 실행을 즉시 닫고 다시 요청하거나 다시 적용하지 않는다. 적용된 편집과 그 Undo 항목은 이후의 취소·실패·한도와 관계없이 남는다.
- 제공자의 일시 실패(HTTP 503)는 편집 전 한 번만, 사용자가 다시 승인할 때만 재계획한다. 편집 뒤의 실패는 재시도하지 않는다.
- 문맥 조립(`AgentContextBuilder`)은 사용자 지시, 승인 범위 주소, 남은 예산, 직전 관찰 하나만 요청에 넣는다. 같은 구역의 다른 문단 주소, 범위 밖 글자, 파일 경로, 업무 이름은 넣지 않는다.
- 제공자 포트(`AgentModelPort`)는 조립한 문자열만 받는다. `ApprovedModel`은 같은 모델의 전송 동의가 있을 때만 만들어진다. OpenAI gpt-4.1-mini는 `agent_step` 엄격 도구 호출로, 다른 OpenAI·Claude·Gemini·HyperCLOVA 모델은 일반 텍스트로, OpenAI 호환 로컬 모델은 127.0.0.1 연결로 한 턴을 수행한다.
- 실행 기록(`AgentRunRecord`)은 횟수와 결과만 담는다. 지시, 문서 내용, 모델 응답, 파일 경로, 모델 이름은 담지 않는다. 창은 최근 64건을 창이 열려 있는 동안만 보관한다.

## 로컬 IPR

1. 메뉴 「AI로 선택 범위 읽고 고치기(단계 실행)…」는 현재 선택을 캡처하고 「문서 읽기 승인」으로 정확한 선택 문구를 확인받는다.
2. 기존 전송 확인 창에 실행 한도와 전송 범위를 함께 표시해 한 번 동의받는다. 동의 뒤 탭·리비전·선택·업무·기관 정책을 다시 대조한다.
3. 매 턴 기존 `ModelSession` 작업 슬롯에서 실행한다. Ctrl+Shift+M 취소, 탭·선택·리비전 변경 무효화, 업무 전환 취소, 창 종료 처리는 기존 경로를 따른다. 매 턴 전에 기관 정책을 다시 검사한다.
4. 편집 제안은 `prepare_document_review` → 「AI 본문 변경 확인」 → `AGENT_APPLY_MESSAGE` → `apply_document_review`의 기존 경로로 적용한다. 파일 문서와 업무가 있으면 읽은 범위 보호를 묶어 「최근 승인 편집 결과…」와 「최근 승인한 본문 교체 되돌리기」가 같은 결과를 사용한다.
5. 실행이 끝나면 상태 줄에 요약을 표시하고, 모델의 마지막 설명이 있으면 응답 창으로 보여 준다. 「최근 AI 실행 기록…」은 마지막 실행의 횟수와 결과를 보여 준다.

시험: `native_n031_agent_loop`(양형식 엔진 반복·거절·한도·편집 뒤 중단), `native_g083_agent_ports`(파사드·포트), `native_r10_agent_context`(조립·응답 해석·기록), `model_job::tests::n031_agent_turn_runs_the_port_off_thread_and_keeps_failures_and_the_tab_guard`, `window::window_model_agent_test::n031_agent_loop_test::n031_agent_loop_menu_reads_edits_once_and_verifies_in_both_formats`(Win32 합성 OpenAI 루프백).

### 2차 계약 보강

- 제공자 선택은 [포트 라우터](../src/model_port_router.rs)만 한다. 구조화 OpenAI 메뉴·G086 후보·N032 읽기 제안·Agent 반복 실행은 `StrictToolPort`·`UsageTextPort`·`ProviderPort`로 전송한다. 구조화 명령의 도구 계약(스키마·고정 지시·인수 검사)은 `OpenAiResponses::over_strict_port`로 주입한 포트 위에서 그대로 실행한다.
- 한 실행은 서로 다른 문단의 승인 범위 최대 8개(합계 4,000자)를 다룰 수 있다(`AgentLoop::with_ranges`). 여러 범위 제안은 slot마다 읽은 뒤에만 받고, `resolve_batch`로 한꺼번에 승인·적용해 Undo 한 번으로 되돌린다. 4차부터 창 메뉴도 한 구역의 여러 문단 선택을 문단마다 범위 하나로 잘라(`agent_scope::span_ranges`) 시작하고, 모든 범위를 한 「AI 본문 변경 확인」 창에서 승인해 한 번에 적용·되돌린다.
- 4차: 실행 범위는 저장 글자 모양이 섞여도 된다. 승인한 교체는 `agent_scope::ShapeRuns::split`이 구간마다 나눠 새 글자가 자기 구간 안에 들어가게 쓰고, 그럴 수 없는 제안(구간 시작에 끼워 넣기, 구간을 넘는 길이 변경)은 적용 전에 거절한다. 표 셀·글상자·병합 셀 초점에서는 실행하지 않는다. [여러 문단 검토](../src/agent_review/multi_range.rs)
- 실행 기록은 별도 「AI 실행 기록 저장」 확인 뒤에만, 실행을 시작한 업무 채팅의 같은 리비전·스냅샷일 때 `ChatThread.agent_runs`(스냅샷 스키마 3)에 남는다.
- 창은 마지막 실행이 커밋한 범위의 영수증을 파일과 무관하게 보관하고, 「최근 AI 실행 기록…」에서 현재 리비전을 다시 읽어 확인 결과를 보여 준다.
- 5차: 일반 표 셀의 선택이나, 본문 캐럿만 있을 때 표시 쪽의 직접 선언 한 줄 머리말·꼬리말은 이야기 실행이 된다(`AgentLoop::with_story`). 주소는 이야기 안 문단 번호이며 매 턴 내용이 이를 밝힌다. 읽기는 `agent_story::StoryReadFacade`가 승인 범위 안에서만 허용하고, 제안은 그 이야기의 기존 검토(`SimpleCellText`·`HeaderFooterText`)로 같은 승인 창에 올라 한 번 적용·되돌린다. 한 실행은 이야기 하나·범위 하나이며 중첩 표 셀은 지원하지 않는다. [이야기 실행](../src/window_story_agent.rs)
- 3차: G125·A001은 `ShapedTextPort`, 모든 공급자의 Ctrl+Shift+R 재작성은 `BodyToolPort`로 전송한다. N012 글자 스타일 정의 변경은 사용자가 고른 스타일 하나에 대해 엄격 도구 한 번을 요청하고, 표준 검토(`PendingDocumentEdit::CharacterStyleDefinition`)와 단회 적용을 지난다. [N012 메뉴](../src/window_character_style_agent.rs)
