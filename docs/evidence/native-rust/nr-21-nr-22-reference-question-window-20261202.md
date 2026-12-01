# N029·N033·G084·G126 — 참고 자료 질문 메뉴와 창 시험

2026-12-02 · 통합 브랜치 `222229d42`를 먼저 합쳤고, 커밋할 때마다 다시 합쳤다(마지막 `39c5e4d19`). 빌드·시험은 실행하지 않았다.

| 항목 | 커밋 | 내용 |
| --- | --- | --- |
| 병합 후 재확인 | `37c72792a` | `tests/native_n031_agent_loop.rs`의 내 `n029_agent_*` 시험이 nr21-agent-loop의 `turn_data` 도우미를 쓰도록 바꾸고 `observation()` 도우미를 지웠다. 나머지 N029 변경(`agent_context`·`agent_loop`·r10 시험)은 병합 뒤에도 그대로 맞는다. |
| 메뉴와 strict tool | `6b3e5b124` | 새 AI 메뉴 **OpenAI 첨부 참고 파일로 질문하기…**(ID `2311`, `document_menu.rs`에 중복 없음)와 `reference_step` strict tool을 추가했다. |
| 창 시험 | `8eda70b7b`, `b72a7208b` | 격리 데스크톱 loopback 시험 세 개를 추가했다. 아래 "창 시험" 절에 정리했다. |

## 메뉴 동작

1. 참고 파일 한 개(HWP·HWPX·TXT·MD·DOCX·XLSX)를 고른다. `reference_source::ReferenceQuestionSource`가 업무 프로필의 활성 채팅에 이 파일을 첨부한다. R12 규칙에 따라 store를 여는 일은 창 파일이 아니라 이 세션 모듈이 한다.
2. 전송 동의 창에서 질문을 입력한다. 보내는 것은 질문, 파일 이름, 따로 승인한 발췌뿐이라고 고지한다.
3. 파일에 질문의 순위 근거가 없으면 요청 없이 끝낸다(N033). 이때 알림은 "AI에 요청을 보내지 않았습니다."이다.
4. 각 턴은 `model_launch::strict_turn_port`(포트 라우터의 `openai_strict`)를 통해 strict `reference_step` 호출 한 번으로 기존 모델 작업 슬롯에서 실행된다. 완료는 `continue_agent_loop`에서 `continue_reference_question`으로 넘어간다.
5. 검색 결과는 원본에서 다시 읽은 뒤 「AI 참고 자료 발췌 전송」 예/아니요 창으로 보인다. 기본 단추는 아니요이다. 거절하면 실행이 끝나고, 승인한 발췌만 다음 턴에 실린다. 발췌를 실은 턴은 기관 정책에서 `reference_excerpt` 전송으로 검사한다.
6. 답은 승인한 발췌를 인용해야 한다. 인용한 발췌를 원본에서 다시 읽어 확인한 뒤 「OpenAI 응답」 창에 답과 근거(파일·위치·발췌)를 보인다.

## 라이브러리 변경

- `reference_agent::ReferenceRun`: 창이 턴을 따로 실행할 수 있는 단계형 실행이다. 메서드는 `start`·`next_turn`·`receive`·`reviewed`·`cancel`·`stop`이다. `run_reference_question`은 이것 위에서 이전과 같은 동작을 한다.
- `REFERENCE_STEP_TOOL`·`reference_tool_parameters()`: 모든 필드가 필수이고, 쓰지 않는 필드는 null인 strict 형식이다.

## 시험(실행 안 함)

- lib(`tests/native_reference_agent.rs`):
  - `g084_agent_strict_tool_replies_decode_with_every_field_present`
  - `n033_agent_step_run_holds_the_next_turn_until_the_review_is_decided`
- 창: `--features native-isolated-desktop-tests,model-loopback-tests -- --ignored`, 모듈 `window_model_agent_test::reference_question_test`.
  - 세 시험 모두 메뉴를 실행하고, 파일 선택기 훅과 동의 창 driver를 거쳐 loopback으로 턴에 답한다.
  - 발췌 승인을 한 번 거절하고 한 번 승인한 뒤 알림·전송 payload·창 문구를 확인한다.
  - 각 시험은 기본 함수 closure(`fn(usize)`)로 실행하고, `ModalWatchdog`과 `fail_on_modal_hook_failure`를 쓴다.
  - `g084_agent_window_reference_question_cites_an_approved_excerpt_of_the_named_file`
  - `n033_agent_window_reference_question_ends_locally_without_evidence_and_cites_a_ranked_passage`: 근거가 없는 파일은 요청 0회로 끝난다.
  - `g126_agent_window_reference_question_cites_word_paragraphs_and_excel_cells`: Word 거절·승인과 Excel 승인을 확인한다.

## 남은 것

- 한 번에 파일 한 개만 첨부한다. PDF는 Poppler 설정이 필요해 이 메뉴에서 받지 않는다.
- strict tool이 필요하므로 이 메뉴는 OpenAI gpt-4.1-mini에서만 실행된다. 다른 공급자용 텍스트 턴 포트는 연결하지 않았다.
- 실행 기록(R10 업무 기록)은 남기지 않는다.
