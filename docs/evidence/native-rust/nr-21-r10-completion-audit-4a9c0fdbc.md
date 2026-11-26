# NR-21 R10 네이티브 실행과 컨텍스트 분리 완료 조건 대조

고정 기준 `4a9c0fdbcff8ed39c5dc4e306d5d6b19405e0921`. [R10 원래 계약](../../refactor-work-plan.csv)의 구조 조건과 동작 조건을 별도로 대조했다. 원래 행의 DONE은 당시 DOM/TS 실행 경로의 상태다. 이 문서의 런타임 결과는 링크된 선행 근거의 소스 기준에 속한다.

## 네이티브 실행 동작

| 조건 | 제품 경계와 통과 근거 |
| --- | --- |
| 단일 작업 시작 및 완료 소비 | `ModelSession::finish_current`는 ID와 완료 상태가 일치할 때만 슬롯을 먼저 꺼낸다. `r10_context_permission_and_review_lifetime`은 시작·전송·해석 실패, 완료 및 승인 슬롯 소비를 검사한다. 정규 단일 요청은 `native_openai_rewrite_wire_integration`에서 확인했다. [R10](nr-21-r10-agent-context-boundary.md), [G081](nr-21-g081-request-lifecycle.md) |
| 제한 반복과 최종 한 번 적용 | `native_agent_candidate_menu_bounded_calls`는 승인한 최대 요청 수, 수렴, 지연·취소, 중복, 별도 최종 승인 및 한 번의 Undo를 검사한다. `native_agent_candidate_menu_delayed_document_identity`는 같은 범위를 재선택한 뒤의 문서 개정 변경과 같은 버전·선택의 다른 편집기를 거절한다. `native_agent_receipt_history_and_save`는 이미 소비한 승인 ID 재전송과 Undo/Redo를 검증한다. [G086 제품](nr-21-g086-product-acceptance.md), [G086 최종 상태](nr-21-g086-final-review-status.md), [G082](nr-21-g082-agent-receipt-history.md) |
| 취소·변경·부분 실패 | `native_agent_review_queue_integration`은 실제 승인 큐의 취소와 낡은 대상 거절을, `native_agent_receipt_history_and_save`는 두 번째 슬롯이 유효하지 않거나 적용 전 보호가 바뀐 실패에서 원문·Undo 보존을 검증한다. 엔진 배치의 실제 앞선 변경 원복은 별도 `batch_rolls_back_earlier_tool_when_a_protected_target_fails`가 검증한다. [G082](nr-21-g082-agent-receipt-history.md) |
| 새 문서 초안 | `a001_openai_menu_sends_only_approved_prompt_and_opens_an_approved_new_tab`과 `a001_approved_body_draft_opens_only_a_new_tab_in_both_formats`는 별도 편집 승인, 현재 업무 확인, 새 탭만 열기, HWP/HWPX 저장·재열기, 기존 탭과 파일 보존을 검사한다. [A001](nr-03-a001-openai-draft-menu.md) |
| 사용자에게 보이는 실행 결과와 기록 | `native_agent_candidate_menu_bounded_calls`는 현재 창의 시작 횟수, 확인된 토큰, 생성 종료 사유와 최종 편집 결정을 구별한다. `native_response_history_requires_separate_save_confirmation`, `same_approved_chat_receives_both_strings_and_stale_capture_cannot_write`는 별도 동의를 받은 일반 질문·응답 저장을 검사한다. `approved_excel_citation_edit_records_git_only_on_apply`는 성공한 편집의 Git 전후 바이트 및 별도 저장 사건, 실패 시 새 이력 없음, 한 Undo를 검증한다. [G086 요약](nr-21-g086-live-run-summary.md), [G081](nr-21-g081-request-lifecycle.md), [인용 편집](nr-21-nr-24-excel-citation-edit.md) |

**기록 조건의 한계.** G086의 요청별 메타데이터는 창 세션 내부에서 수집한다. 현재 코드에는 이 자료를 영속화하는 기록 동의나 재시작 뒤 취소·부분 실패를 조회하는 Run 저장 경로가 없다. 일반 대화 저장, 성공한 편집의 Git 전후 기록 및 Undo는 각각 별도 동작이다. R10 네이티브 완료 조건이 영속 실행 기록까지 요구한다면 그 부분은 미충족이다. [기록 동의 적합성](nr-21-g086-explicit-record-fit.md)

## 컨텍스트 조립과 소유 분리

`WindowState::start_model_request`가 로컬 선택과 검토 준비를 소유한다. `reference_approval`이 전송 승인과 원본 재검증을 거쳐 고른 자료를 `ModelReferenceData`로 변환한다. 테스트에서 `ProviderPort`를 바꿀 수 있는 워커 경계가 있고, 편집 승인·기록 상태는 별도로 `ModelSession`에서 유지된다. `r10_context_permission_and_review_lifetime`, `generation_runs_off_the_window_thread_with_only_the_approved_prompt`, `n030_initial_request_and_followup_respect_the_approved_span`, `native_openai_dirty_snapshot_context`는 승인 없는 포트 호출 0회, 승인한 발췌·현재 선택만 조립, 취소·업무/문서 변경 시 폐기를 확인한다. 이 계층은 DOM에 의존하지 않는다. `ModelJob`에는 구조화 OpenAI 및 제한 반복의 구체 어댑터를 선택하는 경로가 있고, UI에는 업무·자료 검토 순서가 남아 있다. 원래 계약을 범용 ContextBuilder와 provider에서 독립된 전체 실행 파사드까지 요구하는 것으로 해석하면 그 구조 완료는 입증되지 않았다. [R10](nr-21-r10-agent-context-boundary.md), [G080](nr-21-g080-dirty-snapshot.md)

## 이번 확인과 재현

현재 기준에서는 Git 소스·테스트 단언·기존 결과의 대조를 수행했다. `035377f54`에서 이 기준까지 `apps/editor-native`와 `engine`의 변경은 `view_preferences.rs`, `window_chat_pane.rs`이며, 직전 고정 근거의 R10 타입 검사는 통과했지만 런타임은 미실행이었다. [035377f54 타입 검수](nr-26-035377f54-windows-integration.md)와 [fa2c1dda8의 R10 71건](nr-26-fa2c1dda8-windows-integration.md), [b9bb83ed7의 G086 HWND 런타임](nr-26-b9bb83ed7-windows-integration.md)을 별개로 유지한다. G086 근거 이후 `model_job.rs` 변경은 표 행 도구 변형의 선언·프롬프트·디스패치 추가이며 반복 후보 실행 함수는 그대로다. 현재 기준의 새 바이너리 실행으로 합산하지 않았다.

```powershell
git diff --name-only 035377f54 4a9c0fdbc -- apps/editor-native engine
git diff b9bb83ed7 4a9c0fdbc -- apps/editor-native/src/model_job.rs
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_r10_context_boundary -- --exact r10_context_permission_and_review_lifetime --nocapture --test-threads=1
```

마지막 명령은 기존 준비 엔진·오프라인 캐시·폐기 프로필에서 재실행할 때의 예다. Win32 표적은 각 근거에 지정한 격리 기능과 개별 프로세스를 사용한다. 이 대조에서는 재현된 단일 제품 결함이 없었으며 소스 변경, 외부 요청, 저장 계정 조회 또는 새 링크를 수행하지 않았다.
