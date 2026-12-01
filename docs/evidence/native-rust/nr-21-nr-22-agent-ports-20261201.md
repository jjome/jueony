# N029·N033·G126·G084 — Agent 경로 연결

2026-12-01 · 통합 브랜치 `963dd78f1`을 먼저 합치고, 각 커밋 직전에 다시 합쳤다. 빌드·시험은 실행하지 않았다. 실제 모델 평가(N037)는 외부 실행 몫으로 남겼다.

| ID | 커밋 | 내용 |
| --- | --- | --- |
| N029 | `f4241d541` | 여러 범위를 한 번에 승인해 적용한 뒤, 모델이 받는 `applied` 관찰에 범위별 구조 결과 `structures`가 붙는다(`slot`·`paragraph`·`changed`·`verified`, 문구 없음). |
| G084 | `eb4b8a54c` | 새 lib 모듈 `reference_agent`: 모델이 이름을 밝힌 첨부 자료 한 개에서 문자열을 찾고, 승인된 근거만 인용해 답한다. |
| N033 | `3ebf9e3d9` | 첨부 자료의 순위 검색에 근거가 없으면 모델을 한 번도 부르지 않고 무답으로 끝낸다. 질문 검색은 현행판을 인용하고, 인용 없는 답은 거절한다(시험). |
| G126 | `c9b184bbe` | 같은 포트로 Word 문단, Excel 시트·셀, PDF 쪽 근거를 인용한다. 사용자가 거절한 발췌는 보내지 않고, 바뀐 원본은 거절한다(시험). |

## N029

- `TurnObservation::Applied`에 `structures: Vec<AppliedStructure>`를 추가했다. 여러 범위 커밋이 검증되면 `AgentLoop`가 범위마다 하나씩 채운다. 슬롯은 승인 범위 순서이고, 바뀌지 않은 범위는 `changed: false`다.
- 컨텍스트 빌더는 각 항목의 슬롯과 문단이 승인 scope와 맞는지, 슬롯이 겹치지 않고 오름차순인지 확인한다. 어긋나면 `OutsideScope`다. 단일 범위 실행의 관찰 형식은 그대로다.
- 프로토콜 문구에 `structures` 설명 한 문장을 더했다. 이 변형을 만드는 기존 호출부는 `tests/native_r10_agent_context.rs` 하나뿐이며 `structures: Vec::new()`로 맞췄다.
- 시험(실행 안 함):
  - `n029_agent_applied_structures_name_only_approved_slots_and_never_their_text` (`tests/native_r10_agent_context.rs`)
  - `n029_agent_batch_commit_reports_each_structure_and_keeps_one_undo_in_both_formats` (`tests/native_n031_agent_loop.rs`)
  - `n029_agent_declined_batch_reports_no_structures_and_changes_nothing_in_both_formats` (`tests/native_n031_agent_loop.rs`)

## 참고 자료 도구 포트(`src/reference_agent.rs`)

- 진입점은 `run_reference_question(port, model, question, limits, approve, cancellation, timeout)`이다. 모델은 기존 `AgentModelPort`로, 자료는 `ReferenceSearchPort`(`sources`·`find`·`ask`·`read`)로 주입한다. 실행에는 편집기·창·파일 경로·제공자가 없다.
- 모델 응답은 JSON 동작 한 개다.
  - `search` + `literal`: 이름을 밝힌 자료 한 개에서 문자열을 찾는다.
  - `search` + `question`: 순위 검색이다.
  - `answer` + `citations`: 근거 id를 인용해 답한다.
  - `no_answer`: 답할 근거가 없다고 알린다.
  - 다른 동작의 필드, 모르는 필드·모드, 16 KiB를 넘는 응답은 거절한다.
- 거절은 관찰로 돌려준다: `unknown_source`, `source_required`, `invalid_query`, `question_unsupported`. 찾은 근거는 원본에서 다시 읽고 한 번에 최대 5개만 사용자에게 보인다. 사용자가 승인한 발췌만 다음 턴에 번호를 붙여 보낸다.
- 답은 승인된 근거 id를 하나 이상 인용해야 한다. 끝내기 전에 인용한 발췌를 원본에서 다시 읽어 비교한다. 다르면 `SourceChanged`이고 답을 내지 않는다.
- `AttachedReferences`는 채팅의 `TemporaryReferences`(HWP·HWPX·TXT·MD·PDF), `WordReference`, `ExcelReference`를 이름으로 묶는 실제 어댑터다. 위치는 채팅 요청의 인용 자료와 같은 모양이다: `body`·`cell`·`pdf_page`·`word_paragraph`·`excel_cell`.
- 순위 근거를 원래 첨부로 되짚도록 `TemporaryReferenceId::reference()`를 추가했다(추가만 했고 기존 호출부는 바뀌지 않는다).
- 시험(`tests/native_reference_agent.rs`, 실행 안 함):
  - `g084_agent_literal_search_reads_only_the_named_attachment_and_cites_it`
  - `g084_agent_refuses_an_answer_whose_source_changed_after_the_search`
  - `g084_agent_wire_accepts_one_exact_action_and_refuses_everything_else`
  - `n033_agent_no_answer_is_decided_locally_before_any_model_turn`
  - `n033_agent_question_search_cites_the_current_edition_and_refuses_uncited_answers`
  - `g126_agent_word_and_excel_evidence_is_cited_by_paragraph_and_cell`
  - `g126_agent_pdf_page_evidence_is_cited_by_page_and_rechecked_through_an_injected_port`

## 남은 것

- 창·메뉴 진입점과 제공자별 strict tool 정의는 연결하지 않았다. 참고 자료 질문 실행은 아직 lib 경로이며, 창은 기존 수동 인용 선택을 쓴다. `window.rs`·메뉴 등록표 수정이 필요해 따로 맡는 것이 맞다.
- 실제 PDF 첨부는 Poppler가 필요하다. 그래서 PDF 근거는 주입한 포트로만 시험했다. 어댑터의 PDF 경로는 작성만 했다.
- 순위 검색은 HWP·HWPX·TXT·MD에만 있다. PDF·Word·Excel이 섞이면 질문 검색은 `question_unsupported`로 거절되고, 로컬 무답 판정은 모든 자료가 순위 검색 대상일 때만 한다.
- N029 `structures`는 여러 범위 실행에만 붙는다.
