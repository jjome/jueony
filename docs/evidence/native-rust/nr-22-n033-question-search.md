# NR-22 N033 — 선택 자료 질문 검색

기준은 `780f029d8cea3a0f189ccf80a31fb9a2ede19f64`다. 편집기 **참고 자료와 AI 요청**에서 연결 폴더의 HWP/HWPX 또는 임시 HWP/HWPX/TXT/MD를 선택한 뒤 **질문 검색**을 누른다. **문자열 찾기**는 기존의 대소문자 구분과 정확한 일치 범위를 유지한다. PDF/DOCX/XLSX 인용 화면에서는 문자열 찾기를 사용한다.

질문 검색은 최대 32개의 서로 다른 용어를 사용한다. 한글 조사와 일부 어미를 정리하고 합성어의 시작이나 끝을 비교한다. 하나의 원문 단어는 정확 일치 또는 가장 긴 일치 용어 한 개로 센다. 선택 문서 안에서 자주 나오는 용어는 낮은 가중치를 받는다. 문서가 용어 두 개 이상과 질문 용어의 75% 이상을 포함해야 하며, 반환 발췌는 가중 근거 점수 64 이상이어야 한다. 표 금액처럼 별도 셀에 저장된 값에는 같은 행의 근거를 함께 반영한다. 원문 문단 또는 셀에서 UTF-8 범위가 정확한 발췌만 반환한다.

상단 본문의 표시된 작성일·발행일·개정일과 상태 필드를 읽는다. 문서가 근거 문턱을 넘은 뒤 명시적인 최신 질문에서는 대체된 판본을 뒤로 보내고, 구본 질문에서는 대체된 판본을 앞에 둔다. 같은 관련도 구간에서는 판본 상태와 ISO 날짜로 정렬한다. 검색 결과에는 원문 위치가 남으며 실제 전송은 사용자가 인용을 선택하고 별도 승인한 뒤 기존 업무·채팅·원문 SHA 검사까지 통과해야 한다.

## 재현

```powershell
cargo test --locked --offline -j 1 --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --target-dir build/nr22-g085/target `
  --test native_rag_corpus -- --nocapture --test-threads=1

cargo test --locked --offline -j 1 --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --target-dir build/nr22-g085/target `
  --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests `
  native_question_reference_dispatch -- --include-ignored --nocapture --test-threads=1
```

## 실행 결과

검증된 고정 엔진과 캐시 의존성으로 Windows GNU Rust 1.93.1에서 현재 코드의 코퍼스 시험과 Win32 앱 시험을 빌드했다. G085의 동일한 21개 자료 파일을 SHA-256으로 대조하고, 질문과 정답 22개는 시험에서만 읽었다. 문턱을 조정할 때 같은 합성 자료를 사용했다.

| 지표 | 기존 정확 문자열 | 질문 검색 |
| --- | ---: | ---: |
| 정답 문서 Top 1 | 0/18 | 10/18 |
| 정답 문서 적중 | 0/18 | 15/18 |
| 기대 근거를 모두 포함 | 0/18 | 11/18 |
| 정답 가능 질문에 빈 검색 | 18/18 | 1/18 |
| 최신 판본 질문의 정답 Top 1 | 0/4 | 1/4 |
| 이전 판본 질문의 정답 Top 1 | 0/3 | 3/3 |
| 무답 질문에 인용 반환 | 0/4 | 1/4 |

최신 질문 4개에서 기대 문서는 모두 목록에 있었지만 기록 보관 규정만 첫 결과였다. 다른 업무를 묻는 무답 질문 한 건에서 현재 업무의 자료가 오탐으로 나왔다. 다른 업무 문서 자체는 조회 결과에 포함되지 않았다. 시험은 서로 다른 업무·채팅에서 세션을 재사용할 수 없는지, 별도의 날짜 대조에서 구본과 최신본 정렬이 바뀌는지, 승인 뒤 원문이 변경되면 전송 자료가 거절되는지도 확인했다.

코퍼스 및 판본 회귀 3개가 통과했다. 격리된 Win32에서 질문 버튼과 기존 문자열 버튼을 각각 실행했다. 각 경로에서 HWP·HWPX·TXT·MD의 승인된 발췌와 MD의 선택 취소·검색 닫기·승인 취소·파일 교체·채팅 전환·업무 전환을 확인했다. 수신처는 로컬 합성 루프백이었다. 연결 폴더 HWP/HWPX의 질문 버튼은 빌드에 포함됐고 이 실행에서는 임시 첨부 경로로 앱 승인을 검증했다. 외부 모델이나 독립 코퍼스는 사용하지 않았다.

| 로그 (`build/nr22-g085`) | SHA-256 |
| --- | --- |
| `comparison.log` | `3d0f6cfebe4b77808c8ec190afcd8f4bcba2cfe7ff8b25238c0c7b960611046c` |
| `native_question_reference_dispatch.log` | `325725f209786535b17fefd924222e698c55289f43038499a798ef90780232b8` |
| `native_folderless_reference_dispatch.log` | `34f4d4b9be80c4b72e49519d42cd912fcc91fc869090dd8dc558c52f78d480ca` |
