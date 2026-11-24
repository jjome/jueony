# NR-22 N033 — 판본과 구별 근거 재평가

기준은 `ec676e5e05ef6142ba509ea21029af1a4a8b1383`다. 편집기의 기존 **참고 자료와 AI 요청 → 질문 검색**을 사용한다. 연결 HWP/HWPX 및 임시 HWP/HWPX/TXT/MD가 대상이다.

문서 상단 본문에 표시된 발행·작성·개정·수정 날짜는 ISO 외에도 점·슬래시 구분과 한국어 연·월·일 표기를 읽는다. 유효한 달력 날짜만 사용한다. 날짜가 없거나 동률인 경우 숫자 개정 번호를 적용한다. 명시한 최신·이전 판본과 대체 상태를 기존 규칙대로 반영하고, 관련성 구간·날짜·개정 번호까지 같으면 실제 근거 점수로 정렬한다.

검색은 같은 문단이나 표 행에서 서로 다른 용어 두 개 이상이 함께 나오고, 그중 선택 자료에서 상대적으로 드문 용어가 있을 때 추가 점수를 준다. 한국어 날짜 명사의 “일” 표기를 정리해 행 이름과 질의의 표기 차이를 줄인다. 긴 질의에서 반환할 구절이 한 개뿐이고 질의 끝의 세부 용어가 선택 자료 전체에 없으면 결과를 비운다. 파일 경로·수정 시각·정답표는 판본 점수에 사용하지 않는다.

## Windows GNU 실행

| 지표 | 기준 | 후보 |
| --- | ---: | ---: |
| 정답 문서 Top 1 | 10/18 | 13/18 |
| 정답 문서 적중 | 15/18 | 16/18 |
| 기대 근거 모두 포함 | 11/18 | 13/18 |
| 최신 판본 Top 1 | 1/4 | 3/4 |
| 이전 판본 Top 1 | 3/3 | 3/3 |
| 무답 질문 오탐 | 1/4 | 0/4 |
| 정답 가능한 질문의 빈 결과 | 1/18 | 1/18 |
| 같은 자연어를 정확 문자열로 실행한 Top 1 | 0/18 | 0/18 |
| 정답 문자열의 정확 발췌 대조 | 18/18 | 18/18 |
| 별도 시설 문서 변형의 기대 결과 | 5/6 | 6/6 |
| 별도 변형의 무답 오탐 | 0/2 | 0/2 |

고정 코퍼스에서는 최신 예산·착수일·공통 승인 절차가 첫 결과로 올라갔다. 타 업무를 묻는 질의의 오탐 한 건이 사라졌다. 최신 완료일은 기대 문서가 목록에 있었지만 첫 결과에 오르지 못했다. 별도 시설 문서 4개와 질의 6개에서는 점·한국어 날짜 표기, 판본 순서, 셀과 별개인 일반 문단 근거, 질의 거절을 비교했다. 후보에서는 번호만 표시된 개정본의 정렬과 정확 문자열의 기존 입력 순서도 통과했다. 기준은 최신 냉각수 점검일에서 실패했다.

```powershell
cargo test --locked --offline --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --target-dir build/nr22-g085/target `
  --test native_rag_corpus -- --nocapture --test-threads=1

cargo test --locked --offline --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --target-dir build/nr22-g085/target `
  --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests `
  temporary_reference_test::native_question_reference_dispatch -- --include-ignored --test-threads=1
```

검증된 고정 엔진과 로컬 의존성 캐시로 코퍼스 및 판본 시험 4개와 격리 Win32 시험 2개를 실행했다. Win32 시험은 질문 검색과 정확 문자열 찾기에서 각각 11개 시나리오를 확인했다. 네 형식의 명시 승인 발췌가 로컬 루프백에 도달했고, 승인 취소·탭/업무/채팅 전환·원문 교체 후에는 전송 작업이 없었다. 기준과 후보의 정확 문자열 결과 JSON 22행은 동일했다. 연결 폴더의 사용자 조작, 외부 모델 및 실사용 자료는 실행하지 않았다.

| 로그 (`build/nr22-g085`) | SHA-256 |
| --- | --- |
| `quality-holdout-baseline.log` | `00976d04e670b994031798ffd7b51bb844fb124d238d4e2c23e9207aa9ee49c6` |
| `quality-final.log` | `5c66945b80c9fb10cbfa453e37a3ee6beab43833fd23b3741a60df9841bd673d` |
| `native_question_reference_dispatch.log` | `fd4432424bfcb9d6694592a635169b14bb010bc271fcc61683935d0bc91ceb5e` |
| `native_folderless_reference_dispatch.log` | `630d0876de374fde26eee2ce7e0ff376f46b6f1e7788d0ce20f3a5b3fc0e5625` |
