# NR-22 N033 — 명시 날짜 질의의 근거 우선순위

기준 `f7568482`에서 고정 합성 코퍼스의 기존 질문 22개를 다시 실행했다. 별도 합성 자료는 전시관 환기 공사의 최신본과 대체된 이전 판본, 아직 날짜를 공지하지 않은 문서, 날짜가 있는 다른 공사 문서로 구성했다. 날짜 없는 문서에는 문의 접수일을 다른 문단에 넣었다. 질문마다 허용한 파일 집합을 지정해 최신·구본·다른 공사 및 날짜 근거 부재를 분리했다.

명시적인 완료일·착수일·예정일 같은 날짜 질의에서는 기존 근거 점수를 통과한 문단 또는 셀에 달력 날짜나 요일이 있어야 해당 문서가 순위에 들어간다. 날짜 발췌를 같은 문서의 지원 발췌보다 먼저 표시한다. 발행·개정 헤더는 기존처럼 판본 판별에 사용하고 본문 근거에서는 제외한다. 정확 문자열 찾기와 선택 범위, 원본 SHA, 별도 승인 계약은 그대로다.

| Windows 합성 평가 | 기준 | 후보 |
| --- | ---: | ---: |
| 고정 코퍼스 Top 1 | 13/18 | 14/18 |
| 고정 코퍼스 최신본 Top 1 | 3/4 | 4/4 |
| 고정 코퍼스 구본 Top 1 | 3/3 | 3/3 |
| 고정 코퍼스 정답 문서 적중 | 16/18 | 16/18 |
| 고정 코퍼스 기대 근거 모두 포함 | 13/18 | 13/18 |
| 고정 코퍼스 무답 오탐 | 0/4 | 0/4 |
| 별도 공사 자료 Top 1 및 날짜 근거 적중 | 3/3 | 3/3 |
| 별도 공사 자료의 무답 오탐 | 2/2 | 0/2 |

기존 최신 완료일 질문에서는 사업 계획이 첫 결과였으나 후보에서는 최신 일정이 첫 결과였다. 남은 Top 1 실패 4건 중 역할과 임시 회의 확인은 기대 문서가 순위 목록에 있었고, 교육비 상한과 별도 업무 예산은 기대 문서를 회수하지 못했다. 교육비 상한은 빈 결과였다. 정확 문자열 결과 22행은 기준과 동일했다.

상대 날짜나 띄어 쓴 모든 날짜 표현, 한 문단에서 여러 사건에 서로 다른 날짜가 나오는 경우의 연결 정확도는 이 시험에서 검증하지 않았다. 최종 답변 생성, 실제 사용자 자료, 외부 모델은 사용하지 않았다.

## 재현

```powershell
cargo test --locked --offline --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --test native_rag_corpus `
  -- --nocapture --test-threads=1
```

Windows GNU Rust 1.93.1에서 코퍼스·판본 표적 6개와 Win32 앱 바이너리의 표적 4개가 통과했다. 선택 파일 범위와 변경 SHA, N037·N045의 합성 승인 2건 및 차단 8건, 임시 질문 검색, 연결 원본 교체 거절을 확인했다.

| 로그 (`build/nr22-g085`) | SHA-256 |
| --- | --- |
| `n033-completion-baseline.log` | `c162db9fe603bcf75085d1e5ec8a7ab32fdb49e5e3ebab316cd367935c402212` |
| `comparison.log` | `4d6d83302cac5893d662f4030489a5e557b7eeb0594a059a6ac0add2cb21e9a8` |
| `native_reference_content_remains_data_under_institution_policy.log` | `db7c42b33befc1b6cd14ed3e6dea90aaf2335221d17bd601aa3341ea95226db1` |
| `linked_native_refresh_withdraws_and_restores_in_selection_order.log` | `ebe6925227d8a1eca17dcf62df777cb1fb04fb20222c8c2ff500d5a086cd6e63` |
| `native_question_reference_dispatch.log` | `cedcf4f52ddb0cc5918c11774d952e856ce23fb47919a3ce581e33b58add6f0e` |
| `approved_workspace_source_is_rechecked_for_external_changes.log` | `1d76133041b27d10663d29442e033e449e0a66810070e85c5bd0428117da9986` |
