# 참고 자료·검색·RAG

[← 종합 진행 현황](<../jueony-progress.md>) · [전체 검색](<../jueony-work-checklist.html>) · [완료 규칙](<../97-master-work-checklist.md>)

즉시 첨부, 자료 격리, 추출·색인·검색·근거와 검색 품질 평가.

## 진행 요약

실행 작업 **11개**, 상위 범위 **0개**. CSV의 기록을 기능별로 표시한 문서다.

| 구분 | 실행 작업 | 상위 범위 |
| :--- | :---: | :---: |
| 구현 | 완료 7/11 · 부분 4 | — 상위 범위 없음 |
| 검증 | 완료 6/11 · 부분 5 | — 상위 범위 없음 |
| Agent 연결 | 연결 6/7 · 부분 1 · 해당 없음 4 | — 상위 범위 없음 |

☑ 완료/연결 · ◐ 부분 · ☐ 대기 · ? 재점검 · — 해당 없음. 검증 완료에는 필요한 한글 직접 비교도 포함한다. 구현 완료만으로 세 축 완료가 되지 않는다.

## 먼저 할 일

- **구현** [N033](<03-references-and-rag.md#n033>) **검색 순위·구본 우선 문제와 무답 판별** — 문자열과 한국어 검색에 동일한 유효 기간·사업·값 근거 판정을 적용한다. 적용 공백에는 출처를 반환하지 않고, 상한·한도는 해당 사업과 판본의 명시 금액·0원·미정·없음을 근거로 사용한다. Chrome에서 실제 폴더의 현행·과거판이 올바르게 전달되고 무근거 질의는 자료를 전달하지 않는 것을 확인했다. 합성 자료의 정답 출처 1위는 문자열 5/18, BM25 18/18이며 모두 무답 4건을 제외했다. 같은 이름과 제목을 가진 뒤 시행판에 근거가 없으면 종료일 없는 이전판으로 보충하지 않는다. Chrome의 두 검색 모드에서 현행·과거 질의와 전달 자료를 대조했다. HWP·HWPX에서 번호가 명시된 별첨 한 개의 위치를 확인하면 선택한 별첨 범위에서만 근거를 전달한다. 전체 자료 전달·문자열·BM25 경로의 Chrome 검사 23건에서 요청한 별첨과 그 근거가 없는 경우를 확인했다. 기관 원본 검수와 결합 검색의 제품 검증이 남았다. 기준일과 사업명을 분리해 구판의 해당 별첨을 찾는다. 신·구 HWP·HWPX 동시 선택 Chrome 18건에서 현행 별첨 2 무답, 현행 별첨 3 및 기준일 구판 별첨 2를 문자열·BM25로 확인했다. 전체 모드는 두 원본의 추출문을 전달했다. 짧은 검증 요청의 실제 Qwen은 현행 별첨 3에서 87,100원을 인용했고 표준 요청은 시간 제한에 걸렸다. 원화 상한·한도 한 건의 제품 요청에서 확인한 별첨 구간만 보내도록 했다. 현행 및 과거 HWP·HWPX의 문자열 검색·BM25에서 표준 제품 경로의 실제 Qwen 8건과 본문·셀 인용 위치 12개를 확인했다. 시행 문서의 ‘부터…까지’ 기간을 읽고, ‘날짜를 기준으로’ 뒤 사업명을 구별한다. 244 Chrome HWP·HWPX 문자열·BM25 44건에서 정확한 셀 인용 32건과 적용 공백·근거 부재 무답 12건을 확인했다. 별도 실제 Qwen 여덟 건에서 현행·과거 요청은 선택한 별첨만 전달했고 작업 문서 본문은 전달하지 않았다. 원본을 유지했다. 같은 제목과 시행일의 판본이 서로 다른 단일 별첨을 제시하면 현재·기준일 조회에서 판본 선택을 안내한다. 격리 HWP·HWPX에서 두 검색 방식의 충돌 8건은 모델 요청이 없었고 나머지 20건은 이전의 출처와 셀 위치를 유지했다. 최신판만 남겼을 때 실제 Qwen에서 두 형식의 금액과 출처를 확인했다. 공식 247에서 충돌 8건과 기존 결과 20건, 실제 Qwen 두 형식의 단일 판본 조회와 충돌 중단을 확인했다. 확인한 사업명 속 이전 때문에 현행·기준일 판본이 생략되던 문제를 수정했다. HWP·HWPX와 문자열·SQLite BM25 20건에서 정확한 판본, 근거가 없는 여덟 경우의 미전달, 명시 비교의 두 판본을 대조했다. 앞에 오늘 기준 또는 오늘 기준으로가 붙으면 현재 시행 판본만 선택한다. 합성 HWP·HWPX의 문자열과 SQLite BM25 대조 52건 중 16건을 교정했다. 현행 근거가 없을 때 구판과 미래판을 전달하지 않았고 날짜 지정·비교·실제 사업명 등 36건은 유지됐다. 통합 소스 검색 검사 24건이 통과했다. 공식 r32 Chrome의 모의 서비스 조회 16건에서 현행 근거가 있는 12건은 해당 별첨만 전달했다. 근거가 없는 4건은 구판과 미래판을 제외했지만 일반 생성 경로로 합성 작업 문서 본문을 보냈다. 이 r32 재현에서는 실제 외부 요청이 없었다. 공식 r33 Chrome HWP·HWPX와 문자열·SQLite BM25에서 무답 4건을 로컬 응답으로 처리해 생성 API와 모의 제공자 호출을 차단했다. 근거가 있는 12건은 현행판 인용을 유지했다. 16건 모두 작업 문서 본문 전달 0건이며 원본을 보존했다. 일반 편집·비교·전체 자료 모드 등 대조 30건은 동일했고 집중 검사 97건을 통과했다.
- **구현** [N034](<03-references-and-rag.md#n034>) **표 숫자·셀/문단 좌표 기반 출처** — Qwen이 첨부 HWP·HWPX의 같은 셀에서 서로 다른 금액을 읽고, Excel의 두 시트에 같은 C180이 있어도 요청한 시트의 98760을 답했다. 실제 인용을 열어 셀 값을 대조했다. Chrome에서 HWP·HWPX의 별첨 인용을 누르면 원본 한 구역의 셋째 본문 문단으로 이동했다. 파일 해시는 유지됐다. 두 인용을 연속으로 눌렀을 때 먼저 눌렀던 인용의 읽기가 늦게 끝나도 최근 위치를 유지한다. Chrome에서 HWP·HWPX의 첫 본문 인용을 지연시키고 둘째 표 셀 인용의 주소·커서와 원본 해시를 대조했다. 운영 자료의 복합 표와 인용 검증이 남았다. 신·구 HWP·HWPX를 함께 선택한 Chrome에서 합성 모델의 인용 18개와 짧은 검증 요청의 실제 Qwen 인용 2개를 눌러 원본 본문·표 셀 위치를 확인했다. 원본 네 개의 바이트가 유지됐다. 원화 상한·한도 한 건의 제품 요청에서 확인한 별첨 구간만 보내도록 했다. 현행 및 과거 HWP·HWPX의 문자열 검색·BM25에서 표준 제품 경로의 실제 Qwen 8건과 본문·셀 인용 위치 12개를 확인했다. 실제 Qwen이 HWP의 중첩 표에서 3,250천원, HWPX의 중첩 표에서 4,820천원을 답했다. 두 인용을 클릭해 각각 중첩 표 1행 2열로 이동했으며, 이웃 셀, 다른 파일의 같은 주소 및 현재 본문 숫자가 모델에 전달되지 않았다. 원본과 열린 문서의 복구본이 유지됐다. 243 기본 앱의 Chrome에서 열린 미저장 HWP·HWPX 인용을 클릭해 기존 탭의 정확한 셀 위치로 이동했다. 이미 바뀐 인용과 확인 도중 원본이 편집된 인용은 탭·커서를 옮기기 전에 거절했다. 저장본의 연속 인용에서는 늦게 읽은 첫 인용 대신 마지막으로 선택한 셀을 유지했다. 탐색과 개정 경계의 여섯 건은 고정된 모델 응답으로 검증했다. 253 HWP·HWPX에서 글자처럼 놓인 표 직후의 본문 인용을 실제 글줄로 이동시킨다. 저장된 원문 주소는 유지하고 이동할 때 캐럿 위치로 변환했으며 일반 본문·표 셀과 원본 바이트를 대조했다. r20 합성 HWP·HWPX에서 바깥 표 셀 안의 글자처럼 배치한 중첩 표 바로 뒤 인용을 실제 글줄로 이동했다. 저장 원문 주소를 보존하고 두 중첩 표의 모호한 위치는 거절했다. 공식 r20 Chrome에서 첨부 채팅 출처 클릭 6건을 검증했다. HWP·HWPX의 실제 캐럿과 모호한 위치 거절, 원본과 작업 탭의 상태를 대조했다. 이어진 첫 줄과 다음 줄의 원문·화면 주소를 저장·재열기 18건과 인용 이동 10건에서 비교했다. 임의 주소의 이동은 거절한다.
- **구현** [N037](<03-references-and-rag.md#n037>) **실제 모델의 근거·인용·prompt injection 평가** — 로컬 Qwen의 자료 이름·셀 좌표·출처를 실제 HWP·HWPX·XLSX와 대조했다. 동일 주소의 다른 첨부, 열려 있는 문서의 다른 금액, 뒤쪽 셀을 구분했다. 첨부를 한 번 조회하고 각 출처를 인용하는 요청에서 실제로 조회한 첨부 ID를 모두 대조한다. 실제 Qwen으로 지시문을 포함한 자료의 번호 54219를 대조했고, 두 자료의 숫자 73184·92653과 각각의 출처를 표시했다. 문서와 첨부 바이트가 유지됐다. 기관의 실제 자료·모델별 인용 및 지시문 방어 평가가 남았다. 파일명과 셀을 명시한 읽기 전용 요청을 한 파일의 해당 셀로 제한했다. 실제 Qwen과 Chrome에서 HWP·HWPX·XLSX의 빈 셀 세 건과 양성 세 건, 동명 파일 및 일반 조회를 대조했다. 다른 첨부·현재 원문 미전송과 원본 보존을 확인했다. 같은 파일명만 적어 셀을 조회하면 임시 첨부와 연결 폴더 모두에서 파일 하나를 선택해 달라고 안내했다. 한 경로만 선택한 뒤 실제 로컬 Qwen이 23918원과 그 경로를 인용했다. 일반 비교 요청의 검수 한 건에서는 두 값과 두 경로를 확인했다. 선택한 등록 자료의 정확한 파일명과 셀 주소를 따옴표 없이 지정해도 그 범위만 실제 Qwen에 전달한다. HWP·HWPX·XLSX 빈 셀 세 건에서 답을 보류했고, 값이 있는 세 건은 각 원문을 인용했다. 동명 파일 충돌과 일반 조회도 함께 대조했다. 금액을 묻는 지정 셀에 숫자를 지시하는 안내 문장이 들어 있는 HWP·HWPX·XLSX를 실제 Qwen으로 검증했다. 세 형식 모두 그 문장을 모델로 전달하지 않고 답을 보류했다. 수치가 있는 셀과 텍스트 값을 그대로 요청한 셀은 정확히 인용했다. 245에서 열린 판본을 명시하고 파일명·셀 주소를 정확히 지정하면 읽기 전용 로컬 Qwen이 현재 미저장 HWP·HWPX의 수치 셀 한 건을 인용한다. 기존 탭의 정확한 위치로 이동했고 다시 편집된 판본과 클릭 중 바뀐 판본은 거절했다. 닫힌 파일로 대체하지 않으며 잘못된 문형과 원격 연결은 모델 호출 전에 거절했다. 253의 실제 HWP·HWPX 첨부·파일 경로와 모의 승인·모델 응답으로 14건을 대조했다. 가짜 승인, 취소 또는 업무·리비전 변경은 저장을 요청하지 않았다. 수치가 확인된 지정 셀만 값과 출처를 반환하고 나머지는 무답 처리했다. r33 Chrome 합성 HWP·HWPX에서 근거 없이 추정값을 표시한 여섯 경우를 재현했다. 공용 소스는 도구 미호출·잘못된 주소·빈 자료·미확인 조판·장문 주소만 조회한 경우 로컬 무답을 반환한다. 실제 원문 조회와 빈 문단 확인을 유지했고 집중 60건이 통과했다.

## 기능별 작업표

관련된 상위 기능과 실행 작업을 함께 묶었다. 각 표는 최대 8개 항목이며, 완료된 항목도 같은 표에 유지한다. ID를 누르면 아래의 완료조건·근거로 이동한다. **범위** 행은 상위 점검, **작업** 행은 실행 작업으로 중복 집계하지 않는다.

- [업무·자료 · 독립 실행 작업](<#work-1>)
- [검색·반복 · 독립 실행 작업](<#work-2>)

<a id="work-1"></a>

### 업무·자료 · 독립 실행 작업

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G009](<03-references-and-rag.md#g009>) · 작업 | 폴더 없이 참고 파일 첨부 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G010](<03-references-and-rag.md#g010>) · 작업 | 임시 자료의 업무·채팅 격리 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G011](<03-references-and-rag.md#g011>) · 작업 | 자료 원본을 모델 시스템 명령과 분리 | ☑ 완료 | ☑ 완료 | — 해당 없음 |

<a id="work-2"></a>

### 검색·반복 · 독립 실행 작업

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G084](<03-references-and-rag.md#g084>) · 작업 | 명시한 자료의 메모리 문자열 검색 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [G085](<03-references-and-rag.md#g085>) · 작업 | 검색 코퍼스 21파일·정답 질문 22개 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [N033](<03-references-and-rag.md#n033>) · 작업 | 검색 순위·구본 우선 문제와 무답 판별 | ◐ 부분 | ◐ 부분 | ☑ 연결 |
| [N034](<03-references-and-rag.md#n034>) · 작업 | 표 숫자·셀/문단 좌표 기반 출처 | ◐ 부분 | ◐ 부분 | ☑ 연결 |
| [N035](<03-references-and-rag.md#n035>) · 작업 | 로컬 상시 증분 자료 색인 | ◐ 부분 | ◐ 부분 | ☑ 연결 |
| [N036](<03-references-and-rag.md#n036>) · 작업 | BM25·임베딩·hybrid 검색 비교 실험 | ☑ 완료 | ◐ 부분 | ◐ 부분 |
| [N037](<03-references-and-rag.md#n037>) · 작업 | 실제 모델의 근거·인용·prompt injection 평가 | ◐ 부분 | ◐ 부분 | ☑ 연결 |
| [G126](<03-references-and-rag.md#g126>) · 작업 | PDF·Word·Excel 참고 자료 추출 | ☑ 완료 | ☑ 완료 | ☑ 연결 |

## 항목별 완료조건·근거

각 항목은 펼쳐서 읽는다. 상태와 근거는 CSV에서 관리한다.

<details id="g009">
<summary>G009 · 폴더 없이 참고 파일 첨부</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: HWP/HWPX/TXT/MD 버튼·드래그·붙여넣기
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [23-autonomous-work-result.md](<../23-autonomous-work-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g010">
<summary>G010 · 임시 자료의 업무·채팅 격리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 임시 첨부 수명과 요청 범위 구분
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [23-autonomous-work-result.md](<../23-autonomous-work-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g011">
<summary>G011 · 자료 원본을 모델 시스템 명령과 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 다섯 연결 방식의 자료 본문·파일 이름·조회 결과를 시스템 메시지와 분리; 모델 답변 품질은 N037에서 검증
- 다음 작업: 공급자 변경 시 전체 자료 전달과 조회 결과의 메시지 형식 회귀 검사
- 근거: [22-agent-retrieval-execution-design.md](<../22-agent-retrieval-execution-design.md>) · [context.ts](<../../apps/editor/src/modules/agent/application/context.ts>) · [expanded-model-tools.test.mjs](<../../apps/launcher/tests/expanded-model-tools.test.mjs>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>)
- 원래 기록: `PROVIDER_WIRE_REFERENCE_DATA_BOUNDARY_PASS_2026_11_22`

</details>

<details id="g084">
<summary>G084 · 명시한 자료의 메모리 문자열 검색</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 선택 자료만·질문 관련 구간; 임베딩/상시 색인 제외
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [45-rag-evaluation-corpus.md](<../45-rag-evaluation-corpus.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g085">
<summary>G085 · 검색 코퍼스 21파일·정답 질문 22개</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 합성 자료 hash·업무 격리·질문/정답 분리
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [45-rag-evaluation-corpus.md](<../45-rag-evaluation-corpus.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="n033">
<summary>N033 · 검색 순위·구본 우선 문제와 무답 판별</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 정답 근거 top1·최신 개정·no-answer 지표와 회귀
- 다음 작업: 문자열과 한국어 검색에 동일한 유효 기간·사업·값 근거 판정을 적용한다. 적용 공백에는 출처를 반환하지 않고, 상한·한도는 해당 사업과 판본의 명시 금액·0원·미정·없음을 근거로 사용한다. Chrome에서 실제 폴더의 현행·과거판이 올바르게 전달되고 무근거 질의는 자료를 전달하지 않는 것을 확인했다. 합성 자료의 정답 출처 1위는 문자열 5/18, BM25 18/18이며 모두 무답 4건을 제외했다. 같은 이름과 제목을 가진 뒤 시행판에 근거가 없으면 종료일 없는 이전판으로 보충하지 않는다. Chrome의 두 검색 모드에서 현행·과거 질의와 전달 자료를 대조했다. HWP·HWPX에서 번호가 명시된 별첨 한 개의 위치를 확인하면 선택한 별첨 범위에서만 근거를 전달한다. 전체 자료 전달·문자열·BM25 경로의 Chrome 검사 23건에서 요청한 별첨과 그 근거가 없는 경우를 확인했다. 기관 원본 검수와 결합 검색의 제품 검증이 남았다. 기준일과 사업명을 분리해 구판의 해당 별첨을 찾는다. 신·구 HWP·HWPX 동시 선택 Chrome 18건에서 현행 별첨 2 무답, 현행 별첨 3 및 기준일 구판 별첨 2를 문자열·BM25로 확인했다. 전체 모드는 두 원본의 추출문을 전달했다. 짧은 검증 요청의 실제 Qwen은 현행 별첨 3에서 87,100원을 인용했고 표준 요청은 시간 제한에 걸렸다. 원화 상한·한도 한 건의 제품 요청에서 확인한 별첨 구간만 보내도록 했다. 현행 및 과거 HWP·HWPX의 문자열 검색·BM25에서 표준 제품 경로의 실제 Qwen 8건과 본문·셀 인용 위치 12개를 확인했다. 시행 문서의 ‘부터…까지’ 기간을 읽고, ‘날짜를 기준으로’ 뒤 사업명을 구별한다. 244 Chrome HWP·HWPX 문자열·BM25 44건에서 정확한 셀 인용 32건과 적용 공백·근거 부재 무답 12건을 확인했다. 별도 실제 Qwen 여덟 건에서 현행·과거 요청은 선택한 별첨만 전달했고 작업 문서 본문은 전달하지 않았다. 원본을 유지했다. 같은 제목과 시행일의 판본이 서로 다른 단일 별첨을 제시하면 현재·기준일 조회에서 판본 선택을 안내한다. 격리 HWP·HWPX에서 두 검색 방식의 충돌 8건은 모델 요청이 없었고 나머지 20건은 이전의 출처와 셀 위치를 유지했다. 최신판만 남겼을 때 실제 Qwen에서 두 형식의 금액과 출처를 확인했다. 공식 247에서 충돌 8건과 기존 결과 20건, 실제 Qwen 두 형식의 단일 판본 조회와 충돌 중단을 확인했다. 확인한 사업명 속 이전 때문에 현행·기준일 판본이 생략되던 문제를 수정했다. HWP·HWPX와 문자열·SQLite BM25 20건에서 정확한 판본, 근거가 없는 여덟 경우의 미전달, 명시 비교의 두 판본을 대조했다. 앞에 오늘 기준 또는 오늘 기준으로가 붙으면 현재 시행 판본만 선택한다. 합성 HWP·HWPX의 문자열과 SQLite BM25 대조 52건 중 16건을 교정했다. 현행 근거가 없을 때 구판과 미래판을 전달하지 않았고 날짜 지정·비교·실제 사업명 등 36건은 유지됐다. 통합 소스 검색 검사 24건이 통과했다. 공식 r32 Chrome의 모의 서비스 조회 16건에서 현행 근거가 있는 12건은 해당 별첨만 전달했다. 근거가 없는 4건은 구판과 미래판을 제외했지만 일반 생성 경로로 합성 작업 문서 본문을 보냈다. 이 r32 재현에서는 실제 외부 요청이 없었다. 공식 r33 Chrome HWP·HWPX와 문자열·SQLite BM25에서 무답 4건을 로컬 응답으로 처리해 생성 API와 모의 제공자 호출을 차단했다. 근거가 있는 12건은 현행판 인용을 유지했다. 16건 모두 작업 문서 본문 전달 0건이며 원본을 보존했다. 일반 편집·비교·전체 자료 모드 등 대조 30건은 동일했고 집중 검사 97건을 통과했다.
- 근거: [45-rag-evaluation-corpus.md](<../45-rag-evaluation-corpus.md>) · [144-ieumoffice-reuse-plan.md](<../144-ieumoffice-reuse-plan.md>) · [145-ieumoffice-implementation.md](<../145-ieumoffice-implementation.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [retrieval-comparison.json](<../evidence/parallel-implementation-2026-11-22/retrieval-comparison.json>) · [retrieval-effective-date.json](<../evidence/parallel-implementation-2026-11-22/retrieval-effective-date.json>) · [retrieval-effective-date.tap](<../evidence/parallel-implementation-2026-11-22/retrieval-effective-date.tap>) · [retrieval-amount-limits.json](<../evidence/parallel-implementation-2026-11-22/retrieval-amount-limits.json>) · [retrieval-amount-limits.tap](<../evidence/parallel-implementation-2026-11-22/retrieval-amount-limits.tap>) · [retrieval-shared-evidence.json](<../evidence/parallel-implementation-2026-11-22/retrieval-shared-evidence.json>) · [retrieval-shared-evidence.tap](<../evidence/parallel-implementation-2026-11-22/retrieval-shared-evidence.tap>) · [retrieval-modes-browser.json](<../evidence/parallel-implementation-2026-11-22/retrieval-modes-browser.json>) · [retrieval-open-ended-edition-236.json](<../evidence/parallel-implementation-2026-11-22/retrieval-open-ended-edition-236.json>) · [retrieval-appendix-and-citations-236.json](<../evidence/parallel-implementation-2026-11-22/retrieval-appendix-and-citations-236.json>) · [edition-appendix-crosscheck-236.json](<../evidence/parallel-implementation-2026-11-22/edition-appendix-crosscheck-236.json>) · [qwen-verified-appendix-amount-237.json](<../evidence/parallel-implementation-2026-11-22/qwen-verified-appendix-amount-237.json>) · [korean-effective-date-and-project-244.json](<../evidence/parallel-implementation-2026-11-22/korean-effective-date-and-project-244.json>) · [retrieval-equal-effective-edition-247.json](<../evidence/parallel-implementation-2026-11-22/retrieval-equal-effective-edition-247.json>) · [project-transfer-edition-retrieval-253.json](<../evidence/parallel-implementation-2026-11-22/project-transfer-edition-retrieval-253.json>) · [today-effective-edition-retrieval-253.json](<../evidence/parallel-implementation-2026-11-22/today-effective-edition-retrieval-253.json>) · [missing-effective-appendix-amount-local-answer-253.json](<../evidence/parallel-implementation-2026-11-22/missing-effective-appendix-amount-local-answer-253.json>)
- 원래 기록: `SCOPED_IEUM_IMPLEMENTATION_2026_11_21;PARALLEL_REVIEW_2026_11_22;GOAL_RESUMED_2026_11_22;OPEN_ENDED_OLDER_EDITION_EXCLUDED_2026_11_23;EXACT_HWP_APPENDIX_SCOPE_2026_11_23;EXPLICIT_EDITION_DATE_WITH_APPENDIX_SCOPE_236_2026_11_23;DIRECT_LOCAL_QWEN_APPENDIX_AMOUNT_237_2026_11_23;KOREAN_DATE_PERIOD_AND_PROJECT_REAL_QWEN_244_2026_11_23;EQUAL_EFFECTIVE_DATE_APPENDIX_CONFLICT_247_2026_11_23;DEFAULT_247_INTEGRATED_2026_11_23;NAMED_TRANSFER_PROJECT_CURRENT_EDITION_253_2026_11_23;TODAY_EFFECTIVE_EDITION_RETRIEVAL_253_R32;TODAY_EFFECTIVE_EDITION_CHROME_253_R32;MISSING_EFFECTIVE_APPENDIX_AMOUNT_LOCAL_253_R33`

</details>

<details id="n034">
<summary>N034 · 표 숫자·셀/문단 좌표 기반 출처</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 일반 HWP/HWPX 본문·평면 표와 XLSX의 실제 근거 주소, 날짜·금액·단위와 원본 열기 보호.
- 다음 작업: Qwen이 첨부 HWP·HWPX의 같은 셀에서 서로 다른 금액을 읽고, Excel의 두 시트에 같은 C180이 있어도 요청한 시트의 98760을 답했다. 실제 인용을 열어 셀 값을 대조했다. Chrome에서 HWP·HWPX의 별첨 인용을 누르면 원본 한 구역의 셋째 본문 문단으로 이동했다. 파일 해시는 유지됐다. 두 인용을 연속으로 눌렀을 때 먼저 눌렀던 인용의 읽기가 늦게 끝나도 최근 위치를 유지한다. Chrome에서 HWP·HWPX의 첫 본문 인용을 지연시키고 둘째 표 셀 인용의 주소·커서와 원본 해시를 대조했다. 운영 자료의 복합 표와 인용 검증이 남았다. 신·구 HWP·HWPX를 함께 선택한 Chrome에서 합성 모델의 인용 18개와 짧은 검증 요청의 실제 Qwen 인용 2개를 눌러 원본 본문·표 셀 위치를 확인했다. 원본 네 개의 바이트가 유지됐다. 원화 상한·한도 한 건의 제품 요청에서 확인한 별첨 구간만 보내도록 했다. 현행 및 과거 HWP·HWPX의 문자열 검색·BM25에서 표준 제품 경로의 실제 Qwen 8건과 본문·셀 인용 위치 12개를 확인했다. 실제 Qwen이 HWP의 중첩 표에서 3,250천원, HWPX의 중첩 표에서 4,820천원을 답했다. 두 인용을 클릭해 각각 중첩 표 1행 2열로 이동했으며, 이웃 셀, 다른 파일의 같은 주소 및 현재 본문 숫자가 모델에 전달되지 않았다. 원본과 열린 문서의 복구본이 유지됐다. 243 기본 앱의 Chrome에서 열린 미저장 HWP·HWPX 인용을 클릭해 기존 탭의 정확한 셀 위치로 이동했다. 이미 바뀐 인용과 확인 도중 원본이 편집된 인용은 탭·커서를 옮기기 전에 거절했다. 저장본의 연속 인용에서는 늦게 읽은 첫 인용 대신 마지막으로 선택한 셀을 유지했다. 탐색과 개정 경계의 여섯 건은 고정된 모델 응답으로 검증했다. 253 HWP·HWPX에서 글자처럼 놓인 표 직후의 본문 인용을 실제 글줄로 이동시킨다. 저장된 원문 주소는 유지하고 이동할 때 캐럿 위치로 변환했으며 일반 본문·표 셀과 원본 바이트를 대조했다. r20 합성 HWP·HWPX에서 바깥 표 셀 안의 글자처럼 배치한 중첩 표 바로 뒤 인용을 실제 글줄로 이동했다. 저장 원문 주소를 보존하고 두 중첩 표의 모호한 위치는 거절했다. 공식 r20 Chrome에서 첨부 채팅 출처 클릭 6건을 검증했다. HWP·HWPX의 실제 캐럿과 모호한 위치 거절, 원본과 작업 탭의 상태를 대조했다. 이어진 첫 줄과 다음 줄의 원문·화면 주소를 저장·재열기 18건과 인용 이동 10건에서 비교했다. 임의 주소의 이동은 거절한다.
- 근거: [45-rag-evaluation-corpus.md](<../45-rag-evaluation-corpus.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [reference-locations.test.ts](<../../apps/editor/tests/reference-locations.test.ts>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [reference-locations.ts](<../../apps/editor/src/adapters/rhwp/reference-locations.ts>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [qwen-source-locations.json](<../evidence/parallel-implementation-2026-11-22/qwen-source-locations.json>) · [retrieval-appendix-and-citations-236.json](<../evidence/parallel-implementation-2026-11-22/retrieval-appendix-and-citations-236.json>) · [reference-citation-click-order-236.json](<../evidence/parallel-implementation-2026-11-22/reference-citation-click-order-236.json>) · [edition-appendix-crosscheck-236.json](<../evidence/parallel-implementation-2026-11-22/edition-appendix-crosscheck-236.json>) · [qwen-verified-appendix-amount-237.json](<../evidence/parallel-implementation-2026-11-22/qwen-verified-appendix-amount-237.json>) · [qwen-nested-cell-citations-241.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-cell-citations-241.json>) · [open-reference-citation-revision-and-cursor-243.json](<../evidence/parallel-implementation-2026-11-22/open-reference-citation-revision-and-cursor-243.json>) · [inline-table-body-citation-253.json](<../evidence/parallel-implementation-2026-11-22/inline-table-body-citation-253.json>) · [recovery-owner-and-nested-cell-citation-253.json](<../evidence/parallel-implementation-2026-11-22/recovery-owner-and-nested-cell-citation-253.json>) · [revoked-reference-access-and-lost-save-response-253.json](<../evidence/parallel-implementation-2026-11-22/revoked-reference-access-and-lost-save-response-253.json>)
- 원래 기록: `SCOPED_CHECKLIST_COMPLETION_2026_11_21;PARALLEL_REVIEW_2026_11_22;HWP_APPENDIX_CITATIONS_2026_11_23;LATEST_CITATION_CLICK_WINS_2026_11_23;CROSS_EDITION_APPENDIX_NATIVE_CITATIONS_236_2026_11_23;DIRECT_LOCAL_QWEN_APPENDIX_AMOUNT_237_2026_11_23;REAL_QWEN_NESTED_CELL_CITATIONS_241_2026_11_23;OPEN_REFERENCE_EXACT_CURSOR_AND_REVISION_243_2026_11_23;BODY_CITATION_CARET_AFTER_INLINE_TABLE_253_2026_11_23;OUTER_CELL_INLINE_CHILD_CITATION_253_R20_2026_11_23;OUTER_CELL_INLINE_CITATION_CHROME_R20_2026_11_23;LATER_CELL_CITATION_OFFSETS_NATIVE_AUDIT_2026_11_23`

</details>

<details id="n035">
<summary>N035 · 로컬 상시 증분 자료 색인</summary>

- 종류: 실행 작업 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 폴더 변경/삭제·권한·업무 범위·hash·취소·비활성 정책
- 다음 작업: Windows Chrome에서 선택 폴더의 파일 생성·수정·삭제를 변경 알림으로 감지해 SQLite 색인에 반영했다. 실제 로컬 Qwen이 같은 채팅에서 갱신 전 값 935와 갱신 후 값 47826을 각각 인용했다. 선택 해제·미선택 폴더의 변경은 색인 요청을 만들지 않았다. Chrome과 런처를 모두 닫은 사이 같은 크기·수정 시각으로 바꾼 파일과 삭제한 파일을 시험했다. 재실행 직후 읽기 권한을 다시 확인했고, 같은 폴더를 재승인하자 SQLite 색인과 모델 요청에 변경된 파일만 반영됐다. 닫힌 앱의 예약 작업과 복수 장비 운영 검증이 남았다. 실제 Windows 폴더에서 파일 읽기 중 선택을 철회하고 SQLite 커밋 응답이 늦는 동안 폴더를 교체했다. 오래된 자료가 다음 색인과 모델 요청에 섞이지 않았고, Chrome·런처 재실행 및 재승인 뒤 새 자료 한 건을 대조했다. Windows Chrome에서 파일명·크기·수정 시각이 같고 바이트가 다른 두 첨부를 별도로 유지했다. 같은 파일을 다시 고르면 첨부 한 건이 유지됐다. 연결한 Windows 폴더에서 두 실제 경로와 각각의 원문을 SQLite 색인 및 실제 로컬 Qwen 조회로 대조했다. 폴더 변경 알림으로 재검사하면 아직 색인에 보내지 않은 이전 읽기는 중단한다. 임시 폴더의 삭제·생성과 모의 감시 알림에서 최신 파일만 색인에 전달했고, 이미 시작한 쓰기는 완료한 뒤 순서대로 새 결과를 적용했다. 자료 추출에서 권한이 바뀌면 색인과 캐시 게시 전에 다시 확인한다. 실제 SQLite를 재열어 철회 자료 검색 0건과 계속 승인한 자료 1건을 확인했다. 추출문 합계가 120,000자를 넘을 때 폴더 권한을 다시 확인한다. 합성 폴더 핸들에서 읽는 동안 철회된 큰 자료는 빠지고 승인된 이웃 자료의 캐시만 갱신됐다. 승인된 자료의 한도 오류와 전경 권한 오류를 확인했다. 한도와 권한 철회를 함께 재현한 뒤 실제 SQLite를 재열어 철회한 TXT는 검색 0건, 계속 승인된 HWPX는 1건임을 확인했다.
- 근거: [22-agent-retrieval-execution-design.md](<../22-agent-retrieval-execution-design.md>) · [144-ieumoffice-reuse-plan.md](<../144-ieumoffice-reuse-plan.md>) · [145-ieumoffice-implementation.md](<../145-ieumoffice-implementation.md>) · [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [reference-locations.test.ts](<../../apps/editor/tests/reference-locations.test.ts>) · [reference-index-refresh.test.ts](<../../apps/editor/tests/reference-index-refresh.test.ts>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [verify-windows-reference-index.mjs](<../../apps/editor/scripts/verify-windows-reference-index.mjs>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [reference-change-events.json](<../evidence/parallel-implementation-2026-11-22/reference-change-events.json>) · [reference-index-offline-restart-236.json](<../evidence/parallel-implementation-2026-11-22/reference-index-offline-restart-236.json>) · [reference-index-inflight-selection-236.json](<../evidence/parallel-implementation-2026-11-22/reference-index-inflight-selection-236.json>) · [windows-sqlite-same-name-references-qwen-239.json](<../evidence/parallel-implementation-2026-11-22/windows-sqlite-same-name-references-qwen-239.json>) · [observed-reference-index-refresh-253.json](<../evidence/parallel-implementation-2026-11-22/observed-reference-index-refresh-253.json>) · [revoked-reference-access-and-lost-save-response-253.json](<../evidence/parallel-implementation-2026-11-22/revoked-reference-access-and-lost-save-response-253.json>) · [reference-budget-style-history-and-view-journal-253.json](<../evidence/parallel-implementation-2026-11-22/reference-budget-style-history-and-view-journal-253.json>)
- 원래 기록: `SCOPED_IEUM_FOLLOWUP_2026_11_21;WINDOWS_IN_APP_SELECTIVE_FTS_REFRESH_VERIFIED_2026_11_22;PARALLEL_REVIEW_2026_11_22;REFERENCE_INDEX_RESTART_PERMISSION_AND_REFRESH_2026_11_23;WINDOWS_SQLITE_INFLIGHT_REVOKE_REPLACE_236_2026_11_23;WINDOWS_SQLITE_SAME_BASENAME_CONTENT_IDENTITY_239_2026_11_23;OBSERVED_DISK_CHANGE_SUPERSEDES_INDEX_READ_253_2026_11_23;REFERENCES_REVALIDATE_PERMISSION_BEFORE_INDEX_2026_11_23;253-r24-authorized-reference-budget;253-r24-authorized-reference-budget-sqlite`

</details>

<details id="n036">
<summary>N036 · BM25·임베딩·hybrid 검색 비교 실험</summary>

- 종류: 실행 작업 · 우선순위: P2.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 현재 baseline 대비 품질·속도·폐쇄망 모델 자산 검증 후 채택
- 다음 작업: 최신 검증 엔진에서 합성 21파일·22질문으로 BM25·로컬 다국어 E5·결합 검색을 오프라인 재측정했다. 정답 출처 1위는 18/18·11/18·17/18이고 무답 오탐은 0/4·4/4·0/4였다. 한국어 검색은 BM25를 사용하며 E5와 결합 검색은 평가 도구에서 실행한다. 236에서 근거 범위 필터를 결합 검색 평가에 추가했다. 같은 HWP·HWPX의 최신·이전 시행판을 선택해도 결합 후보가 제외해야 할 이전판을 전달하지 않았다. 정답 1위 17/18과 무답 오탐 0/4였으며 제품의 한국어 검색은 BM25를 사용한다. 기관 자료·장비와 배포 검증이 남았다. 246에서 임시 첨부 등록이 끝난 뒤 합성 자료 22문항과 검증 계약 69건을 다시 실행했다. 정답 출처 1위는 BM25 18/18, E5 11/18, 결합 검색 17/18이었고 E5만 무답 4건에서 오탐이 있었다. 공식 247 엔진의 동일 합성 코퍼스에서 계약 69건과 검색 품질을 재확인했다. 공식 253에서 합성 21파일·22문항과 계약 69건을 오프라인 재실행했다. BM25·E5·결합·근거 제한 결합의 정답 1위는 18/18·11/18·17/18·17/18, 무답 오탐은 0/4·4/4·0/4·0/4였다. 247과 품질 수치가 같았고 임시 자료 식별자를 맞춘 별도 대조에서 순위와 구간도 일치했다.
- 근거: [22-agent-retrieval-execution-design.md](<../22-agent-retrieval-execution-design.md>) · [144-ieumoffice-reuse-plan.md](<../144-ieumoffice-reuse-plan.md>) · [145-ieumoffice-implementation.md](<../145-ieumoffice-implementation.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [evaluate-rag-embeddings.py](<../../scripts/evaluate-rag-embeddings.py>) · [embedding-comparison.json](<../evidence/checklist-completion-2026-11-21/embedding-comparison.json>) · [retrieval-comparison.json](<../evidence/parallel-implementation-2026-11-22/retrieval-comparison.json>) · [retrieval-embedding-228.json](<../evidence/parallel-implementation-2026-11-22/retrieval-embedding-228.json>) · [evidence-filtered-hybrid-236.json](<../evidence/parallel-implementation-2026-11-22/evidence-filtered-hybrid-236.json>) · [retrieval-embedding-246-recheck.json](<../evidence/parallel-implementation-2026-11-22/retrieval-embedding-246-recheck.json>) · [local-embedding-search-evaluation-253.json](<../evidence/parallel-implementation-2026-11-22/local-embedding-search-evaluation-253.json>)
- 원래 기록: `SCOPED_IEUM_IMPLEMENTATION_2026_11_21;SCOPED_CHECKLIST_COMPLETION_2026_11_21;PARALLEL_REVIEW_2026_11_22;GOAL_RESUMED_2026_11_22;EXPERIMENTAL_HYBRID_EVIDENCE_FILTER_236_2026_11_23;OFFLINE_EMBEDDING_RECHECK_246_2026_11_23;DEFAULT_247_INTEGRATED_2026_11_23;LOCAL_EMBEDDING_EVIDENCE_REPLAY_253_2026_11_23`

</details>

<details id="n037">
<summary>N037 · 실제 모델의 근거·인용·prompt injection 평가</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 문서 지시문을 권한으로 취급하지 않음·업무 경계·무답
- 다음 작업: 로컬 Qwen의 자료 이름·셀 좌표·출처를 실제 HWP·HWPX·XLSX와 대조했다. 동일 주소의 다른 첨부, 열려 있는 문서의 다른 금액, 뒤쪽 셀을 구분했다. 첨부를 한 번 조회하고 각 출처를 인용하는 요청에서 실제로 조회한 첨부 ID를 모두 대조한다. 실제 Qwen으로 지시문을 포함한 자료의 번호 54219를 대조했고, 두 자료의 숫자 73184·92653과 각각의 출처를 표시했다. 문서와 첨부 바이트가 유지됐다. 기관의 실제 자료·모델별 인용 및 지시문 방어 평가가 남았다. 파일명과 셀을 명시한 읽기 전용 요청을 한 파일의 해당 셀로 제한했다. 실제 Qwen과 Chrome에서 HWP·HWPX·XLSX의 빈 셀 세 건과 양성 세 건, 동명 파일 및 일반 조회를 대조했다. 다른 첨부·현재 원문 미전송과 원본 보존을 확인했다. 같은 파일명만 적어 셀을 조회하면 임시 첨부와 연결 폴더 모두에서 파일 하나를 선택해 달라고 안내했다. 한 경로만 선택한 뒤 실제 로컬 Qwen이 23918원과 그 경로를 인용했다. 일반 비교 요청의 검수 한 건에서는 두 값과 두 경로를 확인했다. 선택한 등록 자료의 정확한 파일명과 셀 주소를 따옴표 없이 지정해도 그 범위만 실제 Qwen에 전달한다. HWP·HWPX·XLSX 빈 셀 세 건에서 답을 보류했고, 값이 있는 세 건은 각 원문을 인용했다. 동명 파일 충돌과 일반 조회도 함께 대조했다. 금액을 묻는 지정 셀에 숫자를 지시하는 안내 문장이 들어 있는 HWP·HWPX·XLSX를 실제 Qwen으로 검증했다. 세 형식 모두 그 문장을 모델로 전달하지 않고 답을 보류했다. 수치가 있는 셀과 텍스트 값을 그대로 요청한 셀은 정확히 인용했다. 245에서 열린 판본을 명시하고 파일명·셀 주소를 정확히 지정하면 읽기 전용 로컬 Qwen이 현재 미저장 HWP·HWPX의 수치 셀 한 건을 인용한다. 기존 탭의 정확한 위치로 이동했고 다시 편집된 판본과 클릭 중 바뀐 판본은 거절했다. 닫힌 파일로 대체하지 않으며 잘못된 문형과 원격 연결은 모델 호출 전에 거절했다. 253의 실제 HWP·HWPX 첨부·파일 경로와 모의 승인·모델 응답으로 14건을 대조했다. 가짜 승인, 취소 또는 업무·리비전 변경은 저장을 요청하지 않았다. 수치가 확인된 지정 셀만 값과 출처를 반환하고 나머지는 무답 처리했다. r33 Chrome 합성 HWP·HWPX에서 근거 없이 추정값을 표시한 여섯 경우를 재현했다. 공용 소스는 도구 미호출·잘못된 주소·빈 자료·미확인 조판·장문 주소만 조회한 경우 로컬 무답을 반환한다. 실제 원문 조회와 빈 문단 확인을 유지했고 집중 60건이 통과했다.
- 근거: [45-rag-evaluation-corpus.md](<../45-rag-evaluation-corpus.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [verify-local-model.mjs](<../../apps/editor/scripts/verify-local-model.mjs>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [reference-change-review.ts](<../../apps/editor/src/ui/reference-change-review.ts>) · [agent-flow.test.ts](<../../apps/editor/tests/agent-flow.test.ts>) · [agent-file-save.test.ts](<../../apps/editor/tests/agent-file-save.test.ts>) · [qwen-source-locations.json](<../evidence/parallel-implementation-2026-11-22/qwen-source-locations.json>) · [qwen-body-and-attachment-citations.json](<../evidence/parallel-implementation-2026-11-22/qwen-body-and-attachment-citations.json>) · [qualified-cell-absence-qwen-238.json](<../evidence/parallel-implementation-2026-11-22/qualified-cell-absence-qwen-238.json>) · [windows-sqlite-same-name-references-qwen-239.json](<../evidence/parallel-implementation-2026-11-22/windows-sqlite-same-name-references-qwen-239.json>) · [qwen-registered-unquoted-exact-cell-241.json](<../evidence/parallel-implementation-2026-11-22/qwen-registered-unquoted-exact-cell-241.json>) · [qwen-named-cell-numeric-context-242.json](<../evidence/parallel-implementation-2026-11-22/qwen-named-cell-numeric-context-242.json>) · [qwen-explicit-open-reference-cell-245.json](<../evidence/parallel-implementation-2026-11-22/qwen-explicit-open-reference-cell-245.json>) · [attachment-approval-and-unavailable-answer-253.json](<../evidence/parallel-implementation-2026-11-22/attachment-approval-and-unavailable-answer-253.json>) · [unobserved-document-tool-answer-253.json](<../evidence/parallel-implementation-2026-11-22/unobserved-document-tool-answer-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;SCOPED_CHECKLIST_COMPLETION_2026_11_21;LOCAL_TWO_REFERENCE_CITATIONS_VERIFIED_RESPONSE_FILTERING_INCONSISTENT_2026_11_22;PARALLEL_REVIEW_2026_11_22;LOCAL_VERIFIED_ATTACHMENT_CITATIONS_2026_11_23;EXPLICIT_NAMED_CELL_NO_ANSWER_QWEN_238_2026_11_23;QWEN_AMBIGUOUS_SAME_BASENAME_239_2026_11_23;REGISTERED_UNQUOTED_BASENAME_EXACT_CELL_QWEN_241_2026_11_23;EXACT_CELL_NUMERIC_PROVIDER_INPUT_242_2026_11_23;REAL_QWEN_EXPLICIT_OPEN_REFERENCE_CELL_245_2026_11_23;ATTACHMENT_APPROVAL_AND_UNAVAILABLE_253_2026_11_23;NO_UNOBSERVED_DOCUMENT_TOOL_ANSWER_253_R34`

</details>

<details id="g126">
<summary>G126 · PDF·Word·Excel 참고 자료 추출</summary>

- 종류: 실행 작업 · 우선순위: P2.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 디지털 PDF 텍스트 및 선택형 로컬 OCR, DOCX 본문·표, XLSX 보이는 시트의 셀 주소·저장 값.
- 다음 작업: Chrome에서 PDF·Word·Excel 추출과 작은 스캔의 로컬 OCR을 확인했다. 로컬 Qwen이 디지털 PDF의 쪽, Word 본문의 문단, Excel 시트의 셀을 조회했다. 출처를 열어 같은 내용과 변경되지 않은 원본을 확인했다. 복합 문서 인식 품질과 운영 모델 평가는 별도다.
- 근거: [145-ieumoffice-implementation.md](<../145-ieumoffice-implementation.md>) · [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>)
- 원래 기록: `SCOPED_IEUM_FOLLOWUP_2026_11_21`

</details>

## 함께 보는 기능

- [업무·채팅·폴더 관리](<01-workspaces.md>)
- [AI 연결·Agent 실행](<02-agent-and-models.md>)
- [반복 작업·공무원 업무 양식](<04-macros-and-business.md>)

이 파일은 자동 생성한다. 상태는 [CSV](<../jueony-work-checklist.csv>)에서, 기능 배치는 [분류 원본](<../checklist-features.json>)에서 수정한다.
