# NR-22 N036 — 참고 자료 Agent 도구의 BM25·hybrid 순위 연결

통합 브랜치 `61036948c`를 합친 뒤 작성했다. 빌드·시험은 실행하지 않았고 구문 검사만 통과했다. 실제 계정, 실제 임베딩 모델, 외부 서비스는 쓰지 않았다.

## 연결한 것

[어휘 비교](nr-22-n036-lexical-comparison.md)와 [임베딩 실측](nr-22-n036-embedding-runtime.md)은 BM25를 시험 코드(`tests/support/rag_bm25.rs`)에만 두었고 결과가 앱 인용이나 송신에 이어지지 않았다. 이번에 그 순위를 N033·G084·G126 참고 자료 Agent(`reference_agent`)의 검색 도구로 연결했다.

- `reference_ranking`(새 라이브러리 모듈): 비교와 같은 BM25(k1 1.2, b 0.75, 조사 분리, 두 글자 이상, 최대 64건)와 reciprocal rank fusion(k 60, 두 순위에 모두 나온 구절만). 임베딩 모델은 `PassageEmbedder` 포트로 두었고 앱에는 구현이 없다.
- `ReferenceIndex::find_ranked`(`reference_ranked.rs`)와 `TemporaryReferences::find_ranked`: 선택한 HWP·HWPX·TXT·MD 첨부의 문단·줄·표 셀을 구절로 순위를 매기고, 질문 검색과 같은 `Citation`(구절 전체, 600바이트를 넘으면 첫 질의 낱말 근처 창)으로 돌려준다. 원본 재확인·만료 검사는 기존 경로 그대로다.
- 구본: 질문 순위와 같은 규칙을 `reference_question.rs`의 `rankable_blocks`로 나눠 썼다. 앞쪽의 판본 표시 줄은 구절이 아니고, `상태: 구본` 같은 대체 판본은 질의가 이전 판을 묻지 않으면 순위에 넣지 않는다.
- Agent: `search`의 `mode`에 `bm25`, `hybrid`를 더했다(`ReferenceAction::Ranked`). 포트가 내놓는 순위만 프로토콜에 한 줄씩 덧붙이므로, 순위를 내놓지 않는 포트(PDF·Word·Excel만 첨부한 경우)의 요청 문구는 그대로다. 내놓지 않은 순위를 요청하면 관찰에 `ranking_unsupported`로 거절된다. 찾은 구절은 기존처럼 사용자 승인 뒤에만 모델에 가고, 답의 인용은 다시 원본에서 읽어 확인한다.
- `AttachedReferences::with_embedder`가 있을 때만 hybrid를 내놓는다. 창의 참고 자료 질문 메뉴는 임베딩 모델을 주지 않으므로 BM25만 추가로 보인다.

## 시험(n036_)

| 대상 | 시험 | 실행 |
| --- | --- | --- |
| lib 단위 `reference_ranking::tests` | `n036_words_drop_particles_short_words_and_case_and_keep_offsets`, `n036_bm25_ranks_more_and_repeated_query_words_first_and_drops_unrelated_passages`, `n036_hybrid_fuses_only_passages_both_rankings_returned`, `n036_hybrid_without_a_working_model_ranks_nothing_and_bm25_keeps_its_limit` | 기본 `--lib` |
| 통합 `tests/n036_reference_agent_ranking.rs` (대본 모델) | `n036_agent_bm25_search_cites_the_current_edition_and_is_offered_without_hybrid`(정답), `n036_agent_bm25_search_without_a_shared_word_finds_nothing_and_ends_without_an_answer`(무답), `n036_agent_bm25_offers_the_superseded_edition_only_when_the_query_asks_for_an_earlier_one`(구본), `n036_agent_bm25_cites_a_table_cell_by_its_row_and_column`(표 좌표), `n036_agent_hybrid_ranking_is_offered_only_with_an_embedding_model`(결정적 대역 임베딩), `n036_agent_wire_decodes_bm25_and_hybrid_searches_and_refuses_other_modes` | 기본 `--test n036_reference_agent_ranking` |
| lib 루프백 `model_runtime::tests::n036_reference_ranking_wire_tests` | `n036_agent_bm25_reference_steps_cross_the_openai_loopback_and_cite_the_approved_passage`: OpenAI Responses 어댑터의 엄격 `reference_step` 두 턴(검색 `bm25` → 답), 첫 요청에 발췌 없음, 둘째 요청에만 승인한 현행 판 발췌, 구본 날짜·임시 폴더 이름 없음 | `--lib --features model-loopback-tests -- --ignored n036_agent_bm25_reference_steps` |

새 통합 시험 대상은 `scripts/native-verification/change-impact-map.json`의 `app-it-agent-context` 묶음에 넣었다(R15 검사). 새 코드는 라이브러리에만 있어 `native_r10_context_boundary`가 포함하는 bin 모듈은 바뀌지 않았다.

## 후속(이번 범위 밖)

- 실제 임베딩 모델: `PassageEmbedder` 구현(E5 ONNX 등)과 그 배포·로딩, 코사인 하한(실측 0.80)은 실제 모델 비교 뒤 정한다. 지금 hybrid 시험의 대역 임베딩은 품질을 말하지 않는다.
- 구절 벡터 캐시: 지금 포트는 검색마다 질의와 모든 구절을 한 번에 넘긴다. 실측의 색인 시간(140구절 1.8초)을 보면 실제 모델에는 첨부 시점 캐시가 필요하다.
- 무답 오탐: 비교에서 BM25·hybrid는 무답 질문 4개 중 3개에 구절을 냈다. Agent에서는 시작 전 질문 순위의 무답 판단(N033)이 먼저 돌고, BM25 결과는 사용자 승인과 인용 재확인을 거치지만, BM25 자체의 기권 규칙은 없다.
- 최신 판본: 대체 판본 제외 외의 판본 가산점(날짜·버전)은 BM25에 넣지 않았다.
- 실제 OpenAI 계정에서 `reference_step` 응답과 창의 참고 자료 질문 메뉴로 BM25를 고르는 흐름은 실계정 검증 범위다.
