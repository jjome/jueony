# NR-21 작업 12 · R10/G083/G086 최신 실행 경계 감사

고정 제품 기준 `2df1ec6feaa0fb4f3459a846fab286d1130b9aac`. [원래 R10 계약](../../refactor-work-plan.csv)과 [4a9c0fdbc 감사](nr-21-r10-completion-audit-4a9c0fdbc.md)를 현재 제품 소스와 시험 단언에 대조했다. 아래 항목은 이 기준의 소스 대조 및 타입 검사 결과다. 이전 기준의 런타임 통과를 이 결과에 포함하지 않았다.

| 원래 조건 | 2df1ec6fe 제품 경계 | 재실행할 정확 이름 |
| --- | --- | --- |
| 단일 실행과 완료 소비 | `ModelSession::finish_current`가 일치하는 완료 작업을 소비한다. 정규 OpenAI 구조화 본문 재작성은 `spawn_window_model → spawn_tool_rewrite_with → generate_body_tools` 한 번을 사용한다. | `r10_context_permission_and_review_lifetime`, `native_openai_rewrite_wire_integration` |
| 제한 반복, 최종 한 번 적용 | 정규 G086은 최대 3회다. `collect_body_candidates`가 총 입력·시간, 후속 일회용 허가, 중단·수렴을 관리한다. 후보 생성과 별도 최종 편집 승인은 분리되고, 승인 ID는 적용 큐에서 소비한다. | `model_job::bounded_candidate_transport_keeps_order_and_stops_on_failure_or_convergence`, `native_agent_candidate_menu_bounded_calls`, `native_agent_receipt_history_and_save` |
| 취소·문서 교체·부분 실패 | 취소하거나 대상이 무효가 되면 후속 회차와 적용을 중단한다. 대상 리비전·선택·원본, 편집 승인과 정책을 재확인한다. 배치 실패 시 이미 시작한 편집을 복원하는 별도 표적이 있다. | `native_agent_candidate_menu_delayed_document_identity`, `agent_review::tests::batch_rolls_back_earlier_tool_when_a_protected_target_fails` |
| 새 문서 | A001은 구조화 초안 결과를 별도 검토한 후 유효한 업무에 새 탭만 여는 경로를 유지한다. | `a001_approved_body_draft_opens_only_a_new_tab_in_both_formats` |
| 영속 실행 기록 | `CandidateActivity`는 유효한 제한 반복 종료와 최종 적용 결과 뒤 별도 기록 동의를 구한다. 프로필·업무·채팅·개정·스냅샷 파일 ID와 해시를 확인한 뒤 승인 토큰을 한 번 소비한다. 취소·요청 실패의 메타데이터를 저장할 수 있고, 철회되거나 소유권이 바뀐 실행은 저장하지 않는다. | `g086_activity_restart_and_single_write`, `g086_activity_rejects_busy_replaced_and_stale_context`, `native_agent_candidate_activity_save_dialog` |

G086 저장은 제한 반복의 실행 요약과 확정된 편집 결과를 위한 스키마 2 경로다. 레코드는 불투명 실행 ID, 회차 한도, 호출별 사용량 상태, 종료 사유, 편집 결과만 받는다. 정규 단일 OpenAI 재작성에는 이 G086 실행 기록을 만들지 않는다. 일반 대화의 별도 저장과 성공한 편집의 Git 이력은 각각 다른 경로다. 따라서 공용 실행 기록 포트 전체의 완료는 현재 소스로 입증할 수 없다.

`WindowState::start_model_request`가 문서 선택, 업무와 승인 순서를 조립한다. `reference_approval`은 현재 업무·파일의 지문과 열린 문서 리비전을 검증한 뒤 승인한 데이터만 `ModelReferenceData`로 건넨다. 합성 `ProviderPort`는 일반 텍스트와 승인 참고 자료 및 N032 읽기 응답에서 기존 작업 경계를 구동한다. 정규 OpenAI 구조화 재작성은 타입이 다른 응답 콜백, G086은 사용량과 시간 한도를 넘기는 콜백을 사용한다. 다른 구조화 OpenAI 명령은 여전히 `spawn_openai_edit`의 구체 어댑터로 연결한다. 네이티브 작업에는 DOM 의존이 없지만 공급자 중립의 범용 실행 파사드·ContextBuilder로 완전히 분리했다는 근거는 없다.

```powershell
$common = @('--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--offline','--locked','-j','1')
cargo check @common --test native_r10_context_boundary --test native_g086_activity_store
cargo check @common --bin jueony-editor-native
```

기존 Windows GNU Rust 1.93.1, 전용 오프라인 캐시와 `ccf528d99a449241` 257패치 준비 엔진을 사용했다. 독립 표적 및 정규 앱 타입 검사 종료 코드 0. 정규 앱 로그 `build/nr17-restart-2e837f77/r10-g086-2df1ec6fe-release-route-check.log` SHA-256 `99ea458bf8aaebef0ab61b622d0ac22a5dda82dbf7baa39997c0c89e9defcad8`. 로그 `build/nr17-restart-2e837f77/r10-g086-2df1ec6fe-check.log` SHA-256 `ace8c7bda5b5f9a33e0f28dfdaea8ceeedac5fee847ea7043e33826304d37611`.

이 검수 경계에서 재현된 제품 결함은 없었다. 현재 기준의 런타임 시험, 실제 OpenAI 계정과 외부 전송, GUI 실행 및 링크는 실행하지 않았다. 작업 17의 31차 앱 및 후속 표적과 링크 경합을 피했다. 제품·공용 체크리스트는 수정하지 않았다.
