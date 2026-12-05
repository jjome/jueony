# AI 연결·Agent 실행

[← 종합 진행 현황](<../jueony-progress.md>) · [전체 검색](<../jueony-work-checklist.html>) · [완료 규칙](<../97-master-work-checklist.md>)

제공자·모델·인증, 현재 문서 문맥, 진행·취소, 변경 확인과 Agent loop.

## 진행 요약

실행 작업 **21개**, 상위 범위 **0개**. CSV의 기록을 기능별로 표시한 문서다.

| 구분 | 실행 작업 | 상위 범위 |
| :--- | :---: | :---: |
| 구현 | 완료 15/21 · 부분 6 | — 상위 범위 없음 |
| 검증 | 완료 9/21 · 부분 10 · 미검증 2 | — 상위 범위 없음 |
| Agent 연결 | 연결 16/20 · 부분 4 · 해당 없음 1 | — 상위 범위 없음 |

☑ 완료/연결 · ◐ 부분 · ☐ 대기 · ? 재점검 · — 해당 없음. 검증 완료에는 필요한 한글 직접 비교도 포함한다. 구현 완료만으로 세 축 완료가 되지 않는다.

## 먼저 할 일

- **구현** [N024](<02-agent-and-models.md#n024>) **브라우저 인증 링크 기반 계정 연결** — 승인된 Google 데스크톱 앱 설정에서 Gemini 브라우저 인증을 제공한다. 모의 OAuth의 취소·만료·갱신·철회와 조회 도구 연결을 확인했다. ChatGPT 계정은 OpenAI의 Sign in with ChatGPT(개인 로컬 경로)로 연결해 OpenAI 키가 없을 때 일반 텍스트 요청을 요금제로 스트리밍한다. 도구·구조화 요청은 계정 토큰을 연결 전에 거절하고 API 키를 요구한다. Claude는 약관상 제3자 앱 로그인을 제공하지 않는다. 실제 등록 프로젝트의 Gemini 인증·호출과 실제 ChatGPT 계정의 로그인·요금제 응답 확인이 남았다. 모의 OAuth 연결 결과 확인 중 양식을 잠그고 실제 저장 성공·실패를 표시한다. 실패 시 기존 연결을 유지했고 취소·만료·재인증 후 도착한 이전 인증 결과는 저장하지 않았다. 다른 창이 같은 Gemini 연결을 저장하거나 삭제하면 대기 중인 Google 인증 결과를 무효화한다. 토큰 대기와 확인 대기 상태 모두에서 최신 변경을 유지했다. 다른 연결의 변경, 저장 실패와 먼저 시작한 인증 저장의 순서를 대조했다. 합성 시나리오 11건과 집중 검사 15건이 통과했다.
- **구현** [N028](<02-agent-and-models.md#n028>) **기관 HyperCLOVA endpoint·권한·망 검증** — 허용 모델 주소와 경로를 실행기에서 검사한다. 합성 서비스 앱에서 HCX-005·HCX-007의 문단 조회를 검증했다. 실제 기관망의 승인된 서비스 주소와 접근 권한이 필요하다. 모델 ID가 붙은 실제 호출 경로로 기관 승인 여부를 판단한다. HCX-007 한 모델만 허용한 설정에서 연결 저장·복원과 합성 연결·조회 도구·생성 요청을 확인했다. 기관판의 주소와 모델은 빈칸에서 시작하며 모델 변경 시 새 키를 요구한다. 실제 기관망·서비스 앱 승인·운영 모델 검증은 남았다. 기관판 Chrome에서 승인된 HCX-007 연결 저장·조회 도구 검사와 HCX-005로 바꿀 때 키 재입력·허용 경로 오류를 확인했다. 외부 요청 없이 합성 응답으로 실행했다.
- **구현** [N029](<02-agent-and-models.md#n029>) **변경 비교 화면을 문서 구조 중심으로 개선** — 승인 화면이 본문·표 셀·바탕쪽의 실제 전후 값과 셀 계산식·그림 위치·크기를 표시한다. HWP·HWPX 중첩 캡션의 경로와 문구·줄 수, 도형 채우기, 머리말의 구역·쪽 범위와 전후 문구도 표시한다. Chrome 8건에서 취소 시 원본 보존과 승인 후 저장·재열기를 확인했다. 표의 위치와 쪽 나눔 방식, 제목 행 수, 쪽마다 제목 반복 여부의 전후 값도 표시한다. 모의 모델과 Chrome으로 HWP·HWPX 네 건의 취소·승인·저장·재열기를 검증했다. 로컬 Qwen으로 HWP·HWPX의 첫째 표를 행 단위로 나누는 요청을 승인하고 저장·재열기 결과와 이웃 표·본문 보존을 대조했다. 실제 로컬 Qwen으로 HWP·HWPX의 제목 1행, 제목 반복 켜기, 행 단위 쪽 나눔을 함께 변경했다. 재열기 후 두 쪽에 제목이 한 번씩 표시됐고 둘째 표와 본문이 유지됐다. 다른 복합 개체와 독립 한글 비교가 남았다. 누름틀 사이 문구의 변경 위치·글자 수·두 경계와 교체 문구를 승인 화면에 표시한다. 셀 주소와 변경 개수는 구조 요약에 남기고 보호된 값·이웃 문단 중복을 제거했다. 실제 Qwen 및 Chrome의 HWP·HWPX 네 건에서 취소와 승인, 한 번 되돌리기, 저장·재열기를 확인했다. 참고자료가 없는 표 나누기·붙이기도 승인 화면에서 작업 대상 표 수, 전후 행·열 수와 이동하는 행 범위를 확인한다. 실제 Qwen 및 Chrome에서 HWP·HWPX 두 명령의 취소·승인, 되돌리기·다시 실행, 저장·재열기를 확인했다. 관련 없는 표의 주소와 셀 문구는 화면에 표시하지 않았다. 좁은 창의 표 분할 승인에서 취소 초기 포커스를 유지하며 제목과 버튼을 보이게 했다. Tab·Esc와 Enter로 승인과 취소를 실행했고, 합성 HWP·HWPX를 저장·재열어 공식 기준과 저장 파일 바이트를 대조했다. 공식 246에서도 좁은 창 구조 승인·취소와 승인한 변경의 저장·재열기를 확인했다. 253 엔진의 HWP·HWPX에서 2단과 12.7mm가 같아도 실제로 바뀌는 단 종류를 승인 검토에 표시한다. 원본을 보존하고 저장·재열기에서 검증한 앞뒤 값을 대조했다. HWP·HWPX 승인 검토에 재열기로 확인한 기본 탭 값과 HWPX 줄 번호 변경값을 표시한다. 집중 검사 28건이 통과했다. Chrome의 HWP·HWPX 승인 화면이 재열기한 사본에서 확인한 둘째 쪽 머리말·꼬리말 감추기 전후 값만 표시한다. 같은 값인 테두리는 변경 목록에서 빼고 승인·취소 및 재열기를 확인했다. 적용 후 변경 확인 창도 같은 본문·문단·쪽에서 감추기 전후 값이 달라진 항목을 표시한다. 253 r27 Chrome의 HWP·HWPX에서 둘째 쪽 머리말·꼬리말을 대조하고 저장·재열기했다.

## 기능별 작업표

관련된 상위 기능과 실행 작업을 함께 묶었다. 각 표는 최대 8개 항목이며, 완료된 항목도 같은 표에 유지한다. ID를 누르면 아래의 완료조건·근거로 이동한다. **범위** 행은 상위 점검, **작업** 행은 실행 작업으로 중복 집계하지 않는다.

- [모델·Agent · 독립 실행 작업 (1)](<#work-1>)
- [모델·Agent · 독립 실행 작업 (2)](<#work-2>)
- [모델·Agent · 독립 실행 작업 (3)](<#work-3>)
- [검색·반복 · 독립 실행 작업](<#work-4>)

<a id="work-1"></a>

### 모델·Agent · 독립 실행 작업 (1)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G074](<02-agent-and-models.md#g074>) · 작업 | GPT Responses adapter와 연결 설정 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [G075](<02-agent-and-models.md#g075>) · 작업 | Claude Messages adapter와 연결 설정 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [G076](<02-agent-and-models.md#g076>) · 작업 | Gemini GenerateContent adapter와 연결 설정 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [G077](<02-agent-and-models.md#g077>) · 작업 | HyperCLOVA v3 adapter와 연결 설정 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [G078](<02-agent-and-models.md#g078>) · 작업 | 모델·제공자 선택을 실제 요청에 반영 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [G079](<02-agent-and-models.md#g079>) · 작업 | DPAPI 키 보관·교체·삭제·재시작 복원 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G080](<02-agent-and-models.md#g080>) · 작업 | 현재 미저장 문서 snapshot으로 문맥 구성 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G081](<02-agent-and-models.md#g081>) · 작업 | 진행·오류·취소와 실행 기록 | ☑ 완료 | ☑ 완료 | ☑ 연결 |

<a id="work-2"></a>

### 모델·Agent · 독립 실행 작업 (2)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G082](<02-agent-and-models.md#g082>) · 작업 | 요청 변경 확인·undo/redo | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G083](<02-agent-and-models.md#g083>) · 작업 | 읽기·편집 facade와 제공자 Port 분리 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [N024](<02-agent-and-models.md#n024>) · 작업 | 브라우저 인증 링크 기반 계정 연결 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [N025](<02-agent-and-models.md#n025>) · 작업 | GPT 실제 계정·모델 호출 검증 | ☑ 완료 | ☐ 미검증 | ☑ 연결 |
| [N026](<02-agent-and-models.md#n026>) · 작업 | Claude 실제 계정 회귀와 오류 검증 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [N027](<02-agent-and-models.md#n027>) · 작업 | Gemini 실제 계정·모델 호출 검증 | ☑ 완료 | ☐ 미검증 | ☑ 연결 |
| [N028](<02-agent-and-models.md#n028>) · 작업 | 기관 HyperCLOVA endpoint·권한·망 검증 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [N029](<02-agent-and-models.md#n029>) · 작업 | 변경 비교 화면을 문서 구조 중심으로 개선 | ◐ 부분 | ◐ 부분 | ◐ 부분 |

<a id="work-3"></a>

### 모델·Agent · 독립 실행 작업 (3)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [N030](<02-agent-and-models.md#n030>) · 작업 | 전체 문서 장문 context 예산·선택 확장 | ◐ 부분 | ◐ 부분 | ☑ 연결 |
| [N031](<02-agent-and-models.md#n031>) · 작업 | 관찰→도구 실행→결과 확인 Agent loop | ◐ 부분 | ◐ 부분 | ☑ 연결 |
| [N032](<02-agent-and-models.md#n032>) · 작업 | tool 결과 기반 재계획·복구·중단 정책 | ◐ 부분 | ◐ 부분 | ☑ 연결 |
| [G131](<02-agent-and-models.md#g131>) · 작업 | 모델 도구 지원 확인과 허용 주소 제어 | ☑ 완료 | ◐ 부분 | ◐ 부분 |

<a id="work-4"></a>

### 검색·반복 · 독립 실행 작업

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G086](<02-agent-and-models.md#g086>) · 작업 | 2~3회 후보 검토 후 한 번 적용 | ☑ 완료 | ☑ 완료 | ☑ 연결 |

## 항목별 완료조건·근거

각 항목은 펼쳐서 읽는다. 상태와 근거는 CSV에서 관리한다.

<details id="g074">
<summary>G074 · GPT Responses adapter와 연결 설정</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 공통 Port·모델/endpoint/키 선택·합성 프로토콜 검증
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [20-native-providers-and-editing.md](<../20-native-providers-and-editing.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g075">
<summary>G075 · Claude Messages adapter와 연결 설정</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 공통 Port·합성 검증; 계정 실호출은 별도
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [20-native-providers-and-editing.md](<../20-native-providers-and-editing.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g076">
<summary>G076 · Gemini GenerateContent adapter와 연결 설정</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 공통 Port·모델/endpoint/키 선택·합성 검증
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [20-native-providers-and-editing.md](<../20-native-providers-and-editing.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g077">
<summary>G077 · HyperCLOVA v3 adapter와 연결 설정</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 기록된 HCX-005 합성 실호출; 기관 endpoint 별도
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [23-autonomous-work-result.md](<../23-autonomous-work-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g078">
<summary>G078 · 모델·제공자 선택을 실제 요청에 반영</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 네 합성 제공자 채팅에 등록 모델 ID 전달
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g079">
<summary>G079 · DPAPI 키 보관·교체·삭제·재시작 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 평문 fallback 없음; 현재 Windows 계정
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [23-autonomous-work-result.md](<../23-autonomous-work-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g080">
<summary>G080 · 현재 미저장 문서 snapshot으로 문맥 구성</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NA**.
- 완료 범위: 디스크 별도 수정 없이 열린 엔진 소유
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [12-mvp-implementation.md](<../12-mvp-implementation.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g081">
<summary>G081 · 진행·오류·취소와 실행 기록</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 응답만 성공으로 표시하지 않는 요청 수명
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [19-agent-interaction-fix.md](<../19-agent-interaction-fix.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g082">
<summary>G082 · 요청 변경 확인·undo/redo</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 지원 명령 receipt·이력·저장; 모든 동시 변경/영구 이력 제외
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g083">
<summary>G083 · 읽기·편집 facade와 제공자 Port 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 9개 모듈 공개 경계; 전체 lifecycle 이관 제외
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [32-modular-refactor-result.md](<../32-modular-refactor-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g086">
<summary>G086 · 2~3회 후보 검토 후 한 번 적용</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: bounded review 흐름; 자율 tool 실행 loop 제외
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [28-continuation-implementation.md](<../28-continuation-implementation.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="n024">
<summary>N024 · 브라우저 인증 링크 기반 계정 연결</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 제공자가 허용한 OAuth/CLI 흐름·취소·토큰 암호화·만료/철회
- 다음 작업: 승인된 Google 데스크톱 앱 설정에서 Gemini 브라우저 인증을 제공한다. 모의 OAuth의 취소·만료·갱신·철회와 조회 도구 연결을 확인했다. ChatGPT 계정은 OpenAI의 Sign in with ChatGPT(개인 로컬 경로)로 연결해 OpenAI 키가 없을 때 일반 텍스트 요청을 요금제로 스트리밍한다. 도구·구조화 요청은 계정 토큰을 연결 전에 거절하고 API 키를 요구한다. Claude는 약관상 제3자 앱 로그인을 제공하지 않는다. 실제 등록 프로젝트의 Gemini 인증·호출과 실제 ChatGPT 계정의 로그인·요금제 응답 확인이 남았다. 모의 OAuth 연결 결과 확인 중 양식을 잠그고 실제 저장 성공·실패를 표시한다. 실패 시 기존 연결을 유지했고 취소·만료·재인증 후 도착한 이전 인증 결과는 저장하지 않았다. 다른 창이 같은 Gemini 연결을 저장하거나 삭제하면 대기 중인 Google 인증 결과를 무효화한다. 토큰 대기와 확인 대기 상태 모두에서 최신 변경을 유지했다. 다른 연결의 변경, 저장 실패와 먼저 시작한 인증 저장의 순서를 대조했다. 합성 시나리오 11건과 집중 검사 15건이 통과했다.
- 근거: [n024-chatgpt-account-20261205.md](<../evidence/native-rust/n024-chatgpt-account-20261205.md>) · [24-next-development-plan.md](<../24-next-development-plan.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [gemini-oauth.test.mjs](<../../apps/launcher/tests/gemini-oauth.test.mjs>) · [section-review-protected-cell-gemini-253.json](<../evidence/parallel-implementation-2026-11-22/section-review-protected-cell-gemini-253.json>) · [oauth-connection-owner-253.json](<../evidence/parallel-implementation-2026-11-22/oauth-connection-owner-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;GEMINI_OAUTH_COMPLETION_STATUS_2026_11_23;TWO_WINDOW_GOOGLE_CONNECTION_OWNER_253`

</details>

<details id="n025">
<summary>N025 · GPT 실제 계정·모델 호출 검증</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☐ 미검증 / Agent ☑ 연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NA**.
- 완료 범위: 등록된 실제 키·모델로 최소 합성 요청; protocol fixture와 분리
- 다음 작업: 실제 계정/모델 검증만 추가. adapter 구현·연결은 완료; 합성 프로토콜과 실호출은 구분.
- 근거: [20-native-providers-and-editing.md](<../20-native-providers-and-editing.md>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT`

</details>

<details id="n026">
<summary>N026 · Claude 실제 계정 회귀와 오류 검증</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NA**.
- 완료 범위: 사용자 성공 보고와 자동 증거 구분; 키·모델/구조화·빈 명령
- 다음 작업: 실제 계정/모델 검증만 추가. adapter 구현·연결은 완료; 합성 프로토콜과 실호출은 구분.
- 근거: [20-native-providers-and-editing.md](<../20-native-providers-and-editing.md>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT`

</details>

<details id="n027">
<summary>N027 · Gemini 실제 계정·모델 호출 검증</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☐ 미검증 / Agent ☑ 연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NA**.
- 완료 범위: 등록된 실제 키·모델로 최소 합성 요청·안전한 오류
- 다음 작업: 실제 계정/모델 검증만 추가. adapter 구현·연결은 완료; 합성 프로토콜과 실호출은 구분.
- 근거: [20-native-providers-and-editing.md](<../20-native-providers-and-editing.md>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT`

</details>

<details id="n028">
<summary>N028 · 기관 HyperCLOVA endpoint·권한·망 검증</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 일반 개발 계정과 기관 공공/폐쇄망 연결을 구분
- 다음 작업: 허용 모델 주소와 경로를 실행기에서 검사한다. 합성 서비스 앱에서 HCX-005·HCX-007의 문단 조회를 검증했다. 실제 기관망의 승인된 서비스 주소와 접근 권한이 필요하다. 모델 ID가 붙은 실제 호출 경로로 기관 승인 여부를 판단한다. HCX-007 한 모델만 허용한 설정에서 연결 저장·복원과 합성 연결·조회 도구·생성 요청을 확인했다. 기관판의 주소와 모델은 빈칸에서 시작하며 모델 변경 시 새 키를 요구한다. 실제 기관망·서비스 앱 승인·운영 모델 검증은 남았다. 기관판 Chrome에서 승인된 HCX-007 연결 저장·조회 도구 검사와 HCX-005로 바꿀 때 키 재입력·허용 경로 오류를 확인했다. 외부 요청 없이 합성 응답으로 실행했다.
- 근거: [14-hyperclova-x-api-guide.md](<../14-hyperclova-x-api-guide.md>) · [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [expanded-model-tools.test.mjs](<../../apps/launcher/tests/expanded-model-tools.test.mjs>) · [institution-hyperclova-model-route-253.json](<../evidence/parallel-implementation-2026-11-22/institution-hyperclova-model-route-253.json>)
- 원래 기록: `SCOPED_IEUM_FOLLOWUP_2026_11_21;SCOPED_CHECKLIST_COMPLETION_2026_11_21;INSTITUTION_HYPERCLOVA_MODEL_ROUTE_253_2026_11_23;INSTITUTION_HYPERCLOVA_CHROME_253`

</details>

<details id="n029">
<summary>N029 · 변경 비교 화면을 문서 구조 중심으로 개선</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 표/쪽/개체 실제 변경만 표시; 긴 내부 dump와 누락 방지
- 다음 작업: 승인 화면이 본문·표 셀·바탕쪽의 실제 전후 값과 셀 계산식·그림 위치·크기를 표시한다. HWP·HWPX 중첩 캡션의 경로와 문구·줄 수, 도형 채우기, 머리말의 구역·쪽 범위와 전후 문구도 표시한다. Chrome 8건에서 취소 시 원본 보존과 승인 후 저장·재열기를 확인했다. 표의 위치와 쪽 나눔 방식, 제목 행 수, 쪽마다 제목 반복 여부의 전후 값도 표시한다. 모의 모델과 Chrome으로 HWP·HWPX 네 건의 취소·승인·저장·재열기를 검증했다. 로컬 Qwen으로 HWP·HWPX의 첫째 표를 행 단위로 나누는 요청을 승인하고 저장·재열기 결과와 이웃 표·본문 보존을 대조했다. 실제 로컬 Qwen으로 HWP·HWPX의 제목 1행, 제목 반복 켜기, 행 단위 쪽 나눔을 함께 변경했다. 재열기 후 두 쪽에 제목이 한 번씩 표시됐고 둘째 표와 본문이 유지됐다. 다른 복합 개체와 독립 한글 비교가 남았다. 누름틀 사이 문구의 변경 위치·글자 수·두 경계와 교체 문구를 승인 화면에 표시한다. 셀 주소와 변경 개수는 구조 요약에 남기고 보호된 값·이웃 문단 중복을 제거했다. 실제 Qwen 및 Chrome의 HWP·HWPX 네 건에서 취소와 승인, 한 번 되돌리기, 저장·재열기를 확인했다. 참고자료가 없는 표 나누기·붙이기도 승인 화면에서 작업 대상 표 수, 전후 행·열 수와 이동하는 행 범위를 확인한다. 실제 Qwen 및 Chrome에서 HWP·HWPX 두 명령의 취소·승인, 되돌리기·다시 실행, 저장·재열기를 확인했다. 관련 없는 표의 주소와 셀 문구는 화면에 표시하지 않았다. 좁은 창의 표 분할 승인에서 취소 초기 포커스를 유지하며 제목과 버튼을 보이게 했다. Tab·Esc와 Enter로 승인과 취소를 실행했고, 합성 HWP·HWPX를 저장·재열어 공식 기준과 저장 파일 바이트를 대조했다. 공식 246에서도 좁은 창 구조 승인·취소와 승인한 변경의 저장·재열기를 확인했다. 253 엔진의 HWP·HWPX에서 2단과 12.7mm가 같아도 실제로 바뀌는 단 종류를 승인 검토에 표시한다. 원본을 보존하고 저장·재열기에서 검증한 앞뒤 값을 대조했다. HWP·HWPX 승인 검토에 재열기로 확인한 기본 탭 값과 HWPX 줄 번호 변경값을 표시한다. 집중 검사 28건이 통과했다. Chrome의 HWP·HWPX 승인 화면이 재열기한 사본에서 확인한 둘째 쪽 머리말·꼬리말 감추기 전후 값만 표시한다. 같은 값인 테두리는 변경 목록에서 빼고 승인·취소 및 재열기를 확인했다. 적용 후 변경 확인 창도 같은 본문·문단·쪽에서 감추기 전후 값이 달라진 항목을 표시한다. 253 r27 Chrome의 HWP·HWPX에서 둘째 쪽 머리말·꼬리말을 대조하고 저장·재열기했다.
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>) · [145-ieumoffice-implementation.md](<../145-ieumoffice-implementation.md>) · [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [agent-changes.ts](<../../apps/editor/src/ui/agent-changes.ts>) · [agent-changes.test.ts](<../../apps/editor/tests/agent-changes.test.ts>) · [reference-change-review.ts](<../../apps/editor/src/ui/reference-change-review.ts>) · [reference-change-details.ts](<../../apps/editor/src/ui/reference-change-details.ts>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [agent-flow.test.ts](<../../apps/editor/tests/agent-flow.test.ts>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [windowed-and-review.tap](<../evidence/parallel-implementation-2026-11-22/windowed-and-review.tap>) · [nested-caption-review.json](<../evidence/parallel-implementation-2026-11-22/nested-caption-review.json>) · [verified-structure-review.json](<../evidence/parallel-implementation-2026-11-22/verified-structure-review.json>) · [table-policy-change-review.json](<../evidence/parallel-implementation-2026-11-22/table-policy-change-review.json>) · [qwen-table-pagination-review.json](<../evidence/parallel-implementation-2026-11-22/qwen-table-pagination-review.json>) · [qwen-table-header-review.json](<../evidence/parallel-implementation-2026-11-22/qwen-table-header-review.json>) · [qwen-nested-field-gap-review-236.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-field-gap-review-236.json>) · [qwen-table-split-attach-approval-241.json](<../evidence/parallel-implementation-2026-11-22/qwen-table-split-attach-approval-241.json>) · [narrow-reference-change-approval-245.json](<../evidence/parallel-implementation-2026-11-22/narrow-reference-change-approval-245.json>) · [style-import-and-agent-review-253.json](<../evidence/parallel-implementation-2026-11-22/style-import-and-agent-review-253.json>) · [section-review-protected-cell-gemini-253.json](<../evidence/parallel-implementation-2026-11-22/section-review-protected-cell-gemini-253.json>) · [merged-tab-and-page-hide-review-253.json](<../evidence/parallel-implementation-2026-11-22/merged-tab-and-page-hide-review-253.json>) · [post-apply-page-hide-changes-253.json](<../evidence/parallel-implementation-2026-11-22/post-apply-page-hide-changes-253.json>)
- 원래 기록: `SCOPED_IEUM_FOLLOWUP_2026_11_21;SCOPED_CHECKLIST_COMPLETION_2026_11_21;STRUCTURAL_REVIEW_CHECKPOINT_2026_11_22;PARALLEL_REVIEW_2026_11_22;GOAL_RESUMED_2026_11_22;TABLE_POLICY_VERIFIED_STRUCTURE_REVIEW_2026_11_22;TABLE_PAGINATION_REAL_LOCAL_QWEN_2026_11_22;TABLE_HEADER_REAL_LOCAL_QWEN_2026_11_23;NESTED_FIELD_GAP_STRUCTURE_REVIEW_QWEN_236_2026_11_23;TABLE_TOPOLOGY_APPROVAL_ACTUAL_QWEN_241_2026_11_23;NARROW_STRUCTURAL_REVIEW_CHROME_245_2026_11_23;DEFAULT_246_INTEGRATED_2026_11_23;VERIFIED_SECTION_COLUMN_CHANGE_DETAILS_253_2026_11_23;VERIFIED_TAB_AND_LINE_NUMBER_REVIEW_2026_11_23;PAGE_HIDE_VERIFIED_APPROVAL_253_R25;POST_APPLY_PAGE_HIDE_RECEIPT_253_R27`

</details>

<details id="n030">
<summary>N030 · 전체 문서 장문 context 예산·선택 확장</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 초기 목록과 문단별 조회를 분리하고 조회 4,000자·40개 문단 ID 한도를 지킨다. 요청에서 허용한 편집 가능 문단의 읽은 범위 한 곳을 저장 보존 검사와 원자 적용에 연결한다.
- 다음 작업: Chrome에서 실제 로컬 Qwen이 HWP·HWPX 132,352자 중 마지막 문단의 이모지 뒤 3자만 조회해 바꿨다. 미조회 원문은 모델 요청에 포함하지 않았고, 범위 밖 제안은 원본과 리비전 변경 없이 거절했다. 다른 35문단을 보존한 채 저장·재열기했다. 15만 자 HWP·HWPX 두 구역의 Chrome 검사 22건에서 표·필드·글상자·혼합 서식과 미조회 범위의 변경을 차단했다. 실제 Qwen은 별도 12만 자 HWPX에서 일반 문단의 읽은 3자만 바꿨다. 최초 요청에는 구역별 문단 수와 주소만 보냈고, 저장·재열기 뒤 다른 41문단과 각 개체가 유지됐다. 실제 Qwen으로 같은 문단이 두 구역에 있는 134,437자·62쪽 HWP·HWPX를 검증했다. 최초 요청에서 본문을 제외했고 둘째 구역에서 읽은 세 글자만 저장했다. 존재하지 않는 구역 조회와 읽지 않은 첫 구역으로 바뀐 제안을 거절하고 리비전·저장 원본·복구본을 대조했다. 복합 문단의 편집 범위와 다른 운영 모델 검증이 남았다. 253 HWP·HWPX의 장문 조회에서 한 글자 모양 구간 안의 직접 읽은 같은 길이 문구를 교체한다. 세 글자 서식 구간과 문단 서식, 인접 원문, 저장·재열기를 대조했고 서식 경계와 미조회 범위는 거절했다. 공식 253 r8 Chrome에서 132,347자 HWP·HWPX에 모의 모델을 연결해 조회한 두 글자만 교체하고 미조회 범위는 거절했다. 저장·재열기 뒤 세 글자 서식과 문단 서식, 다른 35개 문단을 대조했다. 장문 중간 삽입의 양쪽을 조회하도록 제한했다. 이어 읽은 두 범위의 사이와 문단 양 끝은 허용한다. 실제 HWP의 이모지 뒤 스칼라 4,000 대조와 집중 검사를 통과했다. 같은 1,001문단 HWP·HWPX에서 한쪽만 읽은 삽입 4건을 준비 전에 차단했고 정상 경계·교체 8건은 저장·재열기와 실행 취소·다시 실행을 통과했다.
- 근거: [22-agent-retrieval-execution-design.md](<../22-agent-retrieval-execution-design.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-local-model.mjs](<../../apps/editor/scripts/verify-local-model.mjs>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [document-tool-contract.mjs](<../../apps/launcher/providers/document-tool-contract.mjs>) · [windowed-and-review.tap](<../evidence/parallel-implementation-2026-11-22/windowed-and-review.tap>) · [qwen-windowed-edit.json](<../evidence/parallel-implementation-2026-11-22/qwen-windowed-edit.json>) · [mixed-windowed-edit-scope-236.json](<../evidence/parallel-implementation-2026-11-22/mixed-windowed-edit-scope-236.json>) · [qwen-identical-section-windows-241.json](<../evidence/parallel-implementation-2026-11-22/qwen-identical-section-windows-241.json>) · [windowed-mixed-body-range-253.json](<../evidence/parallel-implementation-2026-11-22/windowed-mixed-body-range-253.json>) · [host-owner-window-edge-native-readback-253.json](<../evidence/parallel-implementation-2026-11-22/host-owner-window-edge-native-readback-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;SCOPED_CHECKLIST_COMPLETION_2026_11_21;PARALLEL_REVIEW_2026_11_22;GOAL_RESUMED_2026_11_22;MIXED_WINDOWED_EDIT_SCOPE_QWEN_236_2026_11_23;IDENTICAL_PARAGRAPHS_SECTION_SCOPED_QWEN_241_2026_11_23;SAME_LENGTH_MIXED_BODY_WINDOW_253_2026_11_23;CHROME_SAME_LENGTH_MIXED_BODY_WINDOW_253_R8_2026_11_23;WINDOWED_INSERTION_BOUNDARY_253_R21_2026_11_23;WINDOW_EDGE_NATIVE_HWP_HWPX_ROUNDTRIP_2026_11_23`

</details>

<details id="n031">
<summary>N031 · 관찰→도구 실행→결과 확인 Agent loop</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 최대 비용/횟수·진행·취소·오류·중복 실행·atomic 경계
- 다음 작업: 5가지 제공자 경로를 연결했다. 로컬 Qwen3.5가 실제 조회 도구를 호출해 HWPX에서 읽은 12,500천원을 단위까지 그대로 답했다. 모의 HCX-005·HCX-007 및 다른 경로의 조회 왕복도 확인했다. 로컬 연결 검사는 기존 문서·자료가 없는 합성 응답과 실제 도구 호출을 각각 확인한다. 단일 본문 문단 전체를 읽은 경우 읽기 전용 최종 답변으로 마친다. 공식 234 앱과 실제 Qwen의 본문 조회 원본 및 12,500천원 단위를 대조했다. 각 운영 계정의 실제 품질 검증이 남았다. Windows Chrome에서 실제 로컬 Qwen의 응답을 중계기에서 보류한 상태로 중지했다. 연결이 닫혔고 뒤늦은 응답이나 문서 변경은 나타나지 않았다. 바로 다음 요청은 본문에서 12,500천원을 읽어 답했고 파일이 유지됐다. 쪽 배치 전용 조회는 모델이 얻은 한 번의 검사 결과를 사용한다. 도구를 호출하지 않은 경우와 중지 뒤 늦은 모의 응답, 다음 정상 요청을 대조했다. 본문과 쪽을 함께 읽을 때 모델이 관찰한 배치를 재사용하고, 본문 조회만 한 경우 배치를 추가 검사하지 않는다. 적용 직후 중지 신호에서 변경 영수증을 유지했다.
- 근거: [22-agent-retrieval-execution-design.md](<../22-agent-retrieval-execution-design.md>) · [144-ieumoffice-reuse-plan.md](<../144-ieumoffice-reuse-plan.md>) · [145-ieumoffice-implementation.md](<../145-ieumoffice-implementation.md>) · [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [expanded-model-tools.test.mjs](<../../apps/launcher/tests/expanded-model-tools.test.mjs>) · [verify-local-model.mjs](<../../apps/editor/scripts/verify-local-model.mjs>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [qwen-body-and-attachment-citations.json](<../evidence/parallel-implementation-2026-11-22/qwen-body-and-attachment-citations.json>) · [local-qwen-cancel-retry-239.json](<../evidence/parallel-implementation-2026-11-22/local-qwen-cancel-retry-239.json>) · [layout-only-observation-and-stop-253.json](<../evidence/parallel-implementation-2026-11-22/layout-only-observation-and-stop-253.json>) · [document-tool-evidence-and-protected-bold-253.json](<../evidence/parallel-implementation-2026-11-22/document-tool-evidence-and-protected-bold-253.json>)
- 원래 기록: `SCOPED_IEUM_FOLLOWUP_2026_11_21;SCOPED_CHECKLIST_COMPLETION_2026_11_21;SCOPED_CHECKLIST_COMPLETION_2026_11_21;LOCAL_CONNECTION_AND_VERIFIED_BODY_READ_2026_11_23;ACTUAL_LOCAL_QWEN_CANCEL_AND_RETRY_239_2026_11_23;LAYOUT_ONLY_REUSES_VERIFIED_RESULT_AFTER_STOP_253_2026_11_23;OBSERVED_COMBINED_LAYOUT_AND_COMMITTED_STOP_2026_11_23`

</details>

<details id="n032">
<summary>N032 · tool 결과 기반 재계획·복구·중단 정책</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 이미 변경한 요청의 무조건 재시도 금지·partial state 기록
- 다음 작업: 읽기 전용 조회에서 먼저 얻은 원문·참고자료 또는 검사한 쪽이 있을 때 남은 호출 안에서 최종 답변을 요청한다. 인용 재시도 중 문단 번호 목록만 받았거나 쪽 배치를 읽지 못했으면 추정 답변을 게시하지 않는다. 빈 읽기 전용 답변은 확인한 조회 근거로 한 번 더 요청하며 답을 얻지 못하면 명시적으로 표시한다. 운영 모델의 복구·무답 평가가 남았다. 실제 Qwen의 HWP·HWPX 조회 중 빈 답변 또는 미확인 인용을 한 번 주입했다. 재조회·읽기 전용 마무리를 거쳐 확인한 12,500천원만 화면에 표시됐고 문서 바이트는 유지됐다. 일반·장문 조회에서 빈 문단이나 공백만 읽은 경우 인용 복구의 근거로 세지 않는다. 모의 응답으로 실제 금액 원문을 확보한 정상 복구와 일반 빈 문단 안내도 대조했다. 파일명만 일치하고 읽은 발췌가 비어 있는 첨부 자료는 인용 복구의 근거에서 제외했다. 금액이 있는 발췌의 인용까지 집중 54건을 대조했다. 새 문서 탭이 열린 뒤 초안 작성이 중지되거나 실패하면 열린 탭을 실행 기록에 보존하고 부분 적용으로 분류했다. 첫 복구 저장 실패와 열기 전 실패, 정상 완료, 자동 재시도 없음도 대조했다. r33 Chrome 합성 HWP·HWPX에서 근거 없이 추정값을 표시한 여섯 경우를 재현했다. 공용 소스는 도구 미호출·잘못된 주소·빈 자료·미확인 조판·장문 주소만 조회한 경우 로컬 무답을 반환한다. 실제 원문 조회와 빈 문단 확인을 유지했고 집중 60건이 통과했다.
- 근거: [22-agent-retrieval-execution-design.md](<../22-agent-retrieval-execution-design.md>) · [144-ieumoffice-reuse-plan.md](<../144-ieumoffice-reuse-plan.md>) · [145-ieumoffice-implementation.md](<../145-ieumoffice-implementation.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [document-tool-loop.test.ts](<../../apps/editor/tests/document-tool-loop.test.ts>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [run-document-tools.ts](<../../apps/editor/src/modules/agent/application/run-document-tools.ts>) · [expanded-model-tools.test.mjs](<../../apps/launcher/tests/expanded-model-tools.test.mjs>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [citation-repair-evidence.tap](<../evidence/parallel-implementation-2026-11-22/citation-repair-evidence.tap>) · [empty-readonly-answer-recovery.tap](<../evidence/parallel-implementation-2026-11-22/empty-readonly-answer-recovery.tap>) · [qwen-document-lookup-recovery-236.json](<../evidence/parallel-implementation-2026-11-22/qwen-document-lookup-recovery-236.json>) · [style-import-and-agent-review-253.json](<../evidence/parallel-implementation-2026-11-22/style-import-and-agent-review-253.json>) · [document-tool-evidence-and-protected-bold-253.json](<../evidence/parallel-implementation-2026-11-22/document-tool-evidence-and-protected-bold-253.json>) · [strict-render-redo-repeated-title-draft-253.json](<../evidence/parallel-implementation-2026-11-22/strict-render-redo-repeated-title-draft-253.json>) · [unobserved-document-tool-answer-253.json](<../evidence/parallel-implementation-2026-11-22/unobserved-document-tool-answer-253.json>)
- 원래 기록: `SCOPED_IEUM_IMPLEMENTATION_2026_11_21;READ_ONLY_RECOVERY_FROM_OBSERVED_RESULTS_2026_11_22;CONTINUED_2026_11_22;EMPTY_READ_ONLY_ANSWER_RECOVERY_2026_11_23;LOCAL_QWEN_LOOKUP_RECOVERY_236_2026_11_23;RECOVERY_REJECTS_BLANK_ONLY_PARAGRAPH_EVIDENCE_253_2026_11_23;BLANK_ATTACHMENT_CITATION_RECOVERY_2026_11_23;NEW_DRAFT_PARTIAL_TAB_OUTCOME_2026_11_23;NO_UNOBSERVED_DOCUMENT_TOOL_ANSWER_253_R34`

</details>

<details id="g131">
<summary>G131 · 모델 도구 지원 확인과 허용 주소 제어</summary>

- 종류: 실행 작업 · 우선순위: P2.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 합성 모델 도구 지원 시험과 실행기에 설정한 호출 origin 제한.
- 다음 작업:  실제 로컬 Qwen의 연결 검사와 본문 조회 도구 호출을 확인했다. 248 r2 기관 오프라인 고정 WebView2에서 빈 허용 목록의 외부 연결을 차단했다. 실제 기관망의 허용 주소와 운영 모델로 연결·도구 응답을 확인해야 한다. HCX-007 합성 응답에서 모델 단위 기관 allowlist로 연결·조회 도구·생성을 확인했다. 승인 목록에 없는 모델은 저장과 요청 전에 거절됐다.
- 근거: [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>) · [qwen-body-and-attachment-citations.json](<../evidence/parallel-implementation-2026-11-22/qwen-body-and-attachment-citations.json>) · [institution-offline-assets-248-r2.json](<../evidence/parallel-implementation-2026-11-22/institution-offline-assets-248-r2.json>) · [institution-hyperclova-model-route-253.json](<../evidence/parallel-implementation-2026-11-22/institution-hyperclova-model-route-253.json>)
- 원래 기록: `SCOPED_IEUM_FOLLOWUP_2026_11_21;ACTUAL_LOCAL_TOOL_AND_INSTITUTION_EMPTY_POLICY_248_R2_2026_11_23;INSTITUTION_HYPERCLOVA_MODEL_ROUTE_253_2026_11_23`

</details>

## 함께 보는 기능

- [참고 자료·검색·RAG](<03-references-and-rag.md>)
- [반복 작업·공무원 업무 양식](<04-macros-and-business.md>)
- [모듈·실행 기반·배포·최종 검수](<16-architecture-and-validation.md>)

이 파일은 자동 생성한다. 상태는 [CSV](<../jueony-work-checklist.csv>)에서, 기능 배치는 [분류 원본](<../checklist-features.json>)에서 수정한다.
