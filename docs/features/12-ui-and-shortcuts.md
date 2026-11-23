# 화면·메뉴·작업 창·단축키

[← 종합 진행 현황](<../jueony-progress.md>) · [전체 검색](<../jueony-work-checklist.html>) · [완료 규칙](<../97-master-work-checklist.md>)

한글 UI 통합, 보기·배율·패널·문서 탭, 리본·문맥 메뉴와 키 문맥.

## 진행 요약

실행 작업 **11개**, 상위 범위 **30개**. CSV의 기록을 기능별로 표시한 문서다.

| 구분 | 실행 작업 | 상위 범위 |
| :--- | :---: | :---: |
| 구현 | 완료 7/11 · 부분 4 | 완료 1/30 · 부분 29 |
| 검증 | 완료 5/11 · 부분 6 | 완료 0/30 · 부분 15 · 미검증 15 |
| Agent 연결 | 연결 🟢 **1/1** · 부분 0 · 해당 없음 10 | 연결 0/30 · 부분 0 · 미연결 30 |

☑ 완료/연결 · ◐ 부분 · ☐ 대기 · ? 재점검 · — 해당 없음. 검증 완료에는 필요한 한글 직접 비교도 포함한다. 구현 완료만으로 세 축 완료가 되지 않는다.

상위 범위는 세 축 완료 **0/30개**다. 세부 작업 완료 수와 분리해서 읽는다.

## 먼저 할 일

- **구현** [N019](<12-ui-and-shortcuts.md#n019>) **한글의 모든 리본·빠른 메뉴·문맥 메뉴 비교** — 문단 띠와 삽입 메모 자리표시의 비활성 조건을 Chrome 메뉴·문맥 메뉴에서 검증했다. 본문 일반 그림의 우클릭 속성을 기존 개체 검증 명령에 연결했다. HWP·HWPX에서 확인·취소·저장 재열기와 개체가 바뀐 대화상자의 거절을 확인했다. 본문 수식 속성에도 같은 문서·개체 검증을 연결했다. HWP·HWPX의 크기 적용, 취소, 문서 또는 개체가 바뀐 경우의 거절과 저장·재열기를 확인했다. 최상위 표를 우클릭한 속성에도 같은 검증을 연결했다. HWP·HWPX에서 실제 표 테두리로 열어 취소·변경·재열기와, 열린 뒤 표가 바뀐 경우의 거절을 확인했다. 입력 메뉴의 메모 넣기에서 본문 한 지점에 한 줄 메모를 추가하고 검토 메뉴의 문서 메모에서 확인한다. Chrome의 HWP·HWPX에서 취소, 바뀐 위치와 선택 범위의 거절, 기존 본문·메모 보존, 한 번 되돌리기·저장·재열기를 확인했다. 입력 메뉴에서 단일 단 본문의 문단 띠를 적용했다. HWP·HWPX에서 원문 보존, 되돌리기·다시 실행과 저장·재열기를 확인했다. 여러 단에서 비활성 상태를 대조했다. 그 밖의 주석과 독립 한글 전체 메뉴 비교가 남았다. 문맥 메뉴의 계산식 명령을 작업창 표 메뉴와 Studio 표 리본에 연결했다. HWP·HWPX에서 계산 결과와 이웃 셀, 실행 취소 및 저장·재열기를 확인했다. 공식 253 r16 Chrome에서 HWP·HWPX 작업창 표 메뉴의 계산식 클릭, 본문 비활성, 기존 블록 계산식, 취소와 결과 12.00의 저장·재열기를 확인했다.
- **구현** [N020](<12-ui-and-shortcuts.md#n020>) **한글 대화상자 활성화 오류 재현·해결** — 정책·coordinator 19/19와 strict TypeScript 검사를 통과했다. 실제 host/Computer Use 관찰·실행 경로와 실제 한글 대화상자 검증은 미연결·미실행이라 부분이다. OS 보호 우회와 SendKeys fallback·무한 재시도는 없다.
- **구현** [N021](<12-ui-and-shortcuts.md#n021>) **본문/표/특수 영역 전체 단축키 매트릭스** — Chrome의 Ctrl+N,P로 HWP·HWPX의 쪽 번호를 원래 문단에서 바꿨다. 세 구역 문서에서 2구역 번호 위치를 바꾸면 1구역은 유지되고 설정이 없는 3구역은 새 위치를 이어받았다. 저장·재열기와 같은 커서 위치에서 한 번 되돌린 바이트를 확인했다. 셀 미주에서 Alt+V로 기존 다른 이름으로 저장을 연다. HWP·HWPX에서 취소, 별도 파일 저장과 재열기 및 미주 선택과 원본 보존을 확인했다. 일반 표 셀의 글상자에서 수정 키 없는 좌우 방향키를 해당 문단의 Unicode 문자 단위로 적용한다. HWP·HWPX에서 문단 경계와 원본 보존을 확인했다. 일반 셀 글상자에서 하나의 물리 줄로 확인된 경우 End로 같은 줄 끝에 이동한다. HWP·HWPX의 Unicode 문자, 반복 입력, 네이티브 좌표 및 원본을 대조했다. 여러 줄로 감긴 일반 셀 글상자에서도 현재 줄의 끝 좌표를 확인하면 End로 그 줄 끝에 이동한다. HWP·HWPX에서 원래 글상자 경로, 반복 End와 잘린 줄의 거절을 대조했다. 여러 줄 Home과 다른 특수 영역·독립 한글 비교가 남았다. HWP·HWPX의 줄바꿈된 일반 표 셀 글상자에서 Home이 현재 줄의 시작에 표시됐다. 둘째·셋째 줄, 반복 키, 잘린 범위 차단과 본문·다른 글상자·병합 셀·합성 조합 상태 대조 10건을 확인했다. HWP·HWPX의 일반 셀 글상자에서 Shift+Home·Shift+End가 현재 줄 시작과 끝까지 선택한다. 244 Chrome에서 선택 기준점, 한 번 더 눌렀을 때의 범위, 잘린 줄과 원본 보존을 20건 대조했다. 격리 253 Chrome의 HWP·HWPX에서 일반 셀 글상자의 위·아래 키가 같은 문단의 인접 줄로 이동했다. 짧은 줄을 지나도 원래 가로 위치를 기억했고 잘린 줄과 문단 경계에서 멈췄다. Home·End·좌우·이모지·수정키·합성 IME와 일반 본문의 기존 동작을 대조했다. 공식 253 r3 Chrome의 실제 키 입력에서 HWP·HWPX의 줄 이동과 잘린 줄 차단을 4건 다시 통과했다. 합성 HWP·HWPX에서 보호 셀 직접 선택과 F5 혼합 선택에 Ctrl+B·Alt+Shift+B를 적용하지 않아 바이트와 이력을 보존했다. 보호 셀을 제외한 선택의 일반 동작도 대조했다.

## 기능별 작업표

관련된 상위 기능과 실행 작업을 함께 묶었다. 각 표는 최대 8개 항목이며, 완료된 항목도 같은 표에 유지한다. ID를 누르면 아래의 완료조건·근거로 이동한다. **범위** 행은 상위 점검, **작업** 행은 실행 작업으로 중복 집계하지 않는다.

- [보기 · 상위 기능 점검 (1)](<#work-1>)
- [보기 · 상위 기능 점검 (2)](<#work-2>)
- [보기 · 상위 기능 점검 (3)](<#work-3>)
- [기본 도구 상자](<#work-4>)
- [문서 탭·상황선·눈금자](<#work-5>)
- [도구 · 상위 기능 점검](<#work-6>)
- [단축키 · 상위 기능 점검](<#work-7>)
- [UI·단축키 · 독립 실행 작업 (1)](<#work-8>)
- [UI·단축키 · 독립 실행 작업 (2)](<#work-9>)

<a id="work-1"></a>

### 보기 · 상위 기능 점검 (1)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B041](<12-ui-and-shortcuts.md#b041>) · 범위 | 확대 축소 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B042](<12-ui-and-shortcuts.md#b042>) · 범위 | 쪽·폭 맞춤 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B043](<12-ui-and-shortcuts.md#b043>) · 범위 | 조판 부호 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B044](<12-ui-and-shortcuts.md#b044>) · 범위 | 문단 부호 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B045](<12-ui-and-shortcuts.md#b045>) · 범위 | 투명 선 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B046](<12-ui-and-shortcuts.md#b046>) · 범위 | 쪽 윤곽 | ☑ 완료 | ◐ 부분 | ☐ 미연결 |
| [B047](<12-ui-and-shortcuts.md#b047>) · 범위 | 교정 부호·그림 표시 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B048](<12-ui-and-shortcuts.md#b048>) · 범위 | 메모 표시·안내선 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-2"></a>

### 보기 · 상위 기능 점검 (2)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B049](<12-ui-and-shortcuts.md#b049>) · 범위 | 한자 발음 표시 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B050](<12-ui-and-shortcuts.md#b050>) · 범위 | 격자 표시 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B051](<12-ui-and-shortcuts.md#b051>) · 범위 | 격자 설정 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B052](<12-ui-and-shortcuts.md#b052>) · 범위 | 개체 이동 안내선 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B053](<12-ui-and-shortcuts.md#b053>) · 범위 | 문서 보기 색 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B055](<12-ui-and-shortcuts.md#b055>) · 범위 | 서식 도구 상자 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B056](<12-ui-and-shortcuts.md#b056>) · 범위 | 도구 상자 사용자 설정 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B057](<12-ui-and-shortcuts.md#b057>) · 범위 | 스타일 작업 창 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |

<a id="work-3"></a>

### 보기 · 상위 기능 점검 (3)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B058](<12-ui-and-shortcuts.md#b058>) · 범위 | 탐색 작업 창 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B059](<12-ui-and-shortcuts.md#b059>) · 범위 | 책갈피·개요·클립보드 작업 창 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B060](<12-ui-and-shortcuts.md#b060>) · 범위 | 번역·사전·스크립트 작업 창 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B062](<12-ui-and-shortcuts.md#b062>) · 범위 | 편집 화면 분할 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B063](<12-ui-and-shortcuts.md#b063>) · 범위 | 문서 창 배열 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-4"></a>

### 기본 도구 상자

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B054](<12-ui-and-shortcuts.md#b054>) · 범위 | 기본 도구 상자 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [N019](<12-ui-and-shortcuts.md#n019>) · 작업 | 한글의 모든 리본·빠른 메뉴·문맥 메뉴 비교 | ◐ 부분 | ◐ 부분 | — 해당 없음 |

<a id="work-5"></a>

### 문서 탭·상황선·눈금자

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B061](<12-ui-and-shortcuts.md#b061>) · 범위 | 문서 탭·상황선·눈금자 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [N023](<12-ui-and-shortcuts.md#n023>) · 작업 | 큰 DPI·배율·좁은 화면 전체 환경 | ◐ 부분 | ◐ 부분 | — 해당 없음 |

<a id="work-6"></a>

### 도구 · 상위 기능 점검

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B148](<12-ui-and-shortcuts.md#b148>) · 범위 | 글자판 설정 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B150](<12-ui-and-shortcuts.md#b150>) · 범위 | 사용자 설정 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B151](<12-ui-and-shortcuts.md#b151>) · 범위 | 환경 설정 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B152](<12-ui-and-shortcuts.md#b152>) · 범위 | 스킨 설정 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |

<a id="work-7"></a>

### 단축키 · 상위 기능 점검

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B179](<12-ui-and-shortcuts.md#b179>) · 범위 | 메뉴 키팁 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B180](<12-ui-and-shortcuts.md#b180>) · 범위 | 빠른 메뉴 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B181](<12-ui-and-shortcuts.md#b181>) · 범위 | 문서 탭 순환 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-8"></a>

### UI·단축키 · 독립 실행 작업 (1)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G012](<12-ui-and-shortcuts.md#g012>) · 작업 | 앱과 편집기의 중복 메뉴 통합 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G013](<12-ui-and-shortcuts.md#g013>) · 작업 | 채팅·문서 사이 가변 너비 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G014](<12-ui-and-shortcuts.md#g014>) · 작업 | 채팅 목록·폴더 트리 사이 가변 높이 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G015](<12-ui-and-shortcuts.md#g015>) · 작업 | 문서 집중 보기·패널 복원 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G016](<12-ui-and-shortcuts.md#g016>) · 작업 | 문서 탭 순환과 활성 탭 소유 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G017](<12-ui-and-shortcuts.md#g017>) · 작업 | 채팅 Enter 전송·Shift+Enter 줄바꿈 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G018](<12-ui-and-shortcuts.md#g018>) · 작업 | 미지원 기능의 성공 표시 차단 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [N020](<12-ui-and-shortcuts.md#n020>) · 작업 | 한글 대화상자 활성화 오류 재현·해결 | ◐ 부분 | ◐ 부분 | — 해당 없음 |

<a id="work-9"></a>

### UI·단축키 · 독립 실행 작업 (2)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [N021](<12-ui-and-shortcuts.md#n021>) · 작업 | 본문/표/특수 영역 전체 단축키 매트릭스 | ◐ 부분 | ◐ 부분 | — 해당 없음 |

## 항목별 완료조건·근거

각 항목은 펼쳐서 읽는다. 상태와 근거는 CSV에서 관리한다.

<details id="b041">
<summary>B041 · 확대 축소</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 수치·맞춤 모드·복원은 상태 트랙
- UI 명령: `view:zoom-dialog`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b042">
<summary>B042 · 쪽·폭 맞춤</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 창 크기 변경 재계산 필요
- UI 명령: `view:zoom-fit-page`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b043">
<summary>B043 · 조판 부호</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 문서 내용 비변경 검수
- UI 명령: `view:ctrl-mark`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b044">
<summary>B044 · 문단 부호</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 탭 간 사용자 설정 동기화 검사
- UI 명령: `view:para-mark`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b045">
<summary>B045 · 투명 선</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 표 진입·이탈 표시 비교
- UI 명령: `view:border-transparent`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b046">
<summary>B046 · 쪽 윤곽</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 앱 보기 설정·메뉴·상태바·탭 간 동기화와 page gap·canvas shadow를 한 렌더 트랜잭션으로 토글한다. 문서 revision·dirty·undo·저장 bytes에는 관여하지 않는다.
- 다음 작업: HWP/HWPX 바이트 비변경·재열기와 고정 upstream 통합 patch 11/11·격리 전체 build·실제 Edge 메뉴/상태바 클릭과 교차 탭 동기화 smoke를 통과했다. 빈 문서 stored-time 초기화는 현재 엔진에서 경고가 발생해 소유 HWPX를 연 뒤 검증했으며 이 제한과 한글 비교는 남았다.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>)
- 원래 기록: `PAGE_OUTLINE_VIEW_2026_11_09;FULL_BUILD_2026_11_09;EDGE_SMOKE_2026_11_09;EMPTY_DOCUMENT_STORED_TIME_WARNING_2026_11_09;PARTIAL_VERIFICATION`

</details>

<details id="b047">
<summary>B047 · 교정 부호·그림 표시</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 현재 문단 부호와 조판 부호는 실제 명령·설정·렌더러까지 연결됐지만 그림 표시/숨기기는 완료 범위가 아님.
- 다음 작업: Ctrl+G+C와 Ctrl+G+T가 실제 Studio 명령으로 해석되고 WASM 표시 상태·사용자 설정·document-view-changed를 거쳐 페이지 렌더 트리에 문단 끝 부호와 제어 라벨을 출력함을 검증. 그림 가시성 상태·이미지 렌더 필터·설정/메뉴 연결과 한글 직접 비교는 남음.
- UI 명령: `view:ctrl-mark;view:para-mark`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [view-marks-b047.test.ts](<../../apps/editor/tests/view-marks-b047.test.ts>)
- 원래 기록: `PARTIAL;SCOPED_PARAGRAPH_CONTROL_MARK_RENDER_PASS_2026_11_09`

</details>

<details id="b048">
<summary>B048 · 메모 표시·안내선</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. B092의 검증된 본문 point memo만 view-state로 투영한다.
- 다음 작업: commit 77e4a472 기준 메모 표시 on/off와 안내선 anchor 상태를 document identity·revision·목록 fingerprint로 재검증한다. stale·malformed·범위 메모·특수 story는 fail-closed이며 HWP/HWPX 바이트와 편집 history 호출이 변하지 않음을 3/3으로 확인했다. 실제 Studio overlay·메뉴/단축키·설정 저장과 한글 비교는 남아 부분이다.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [memo-view-state-b048.ts](<../../apps/editor/src/adapters/rhwp/memo-view-state-b048.ts>) · [memo-view-state-b048.test.ts](<../../apps/editor/tests/memo-view-state-b048.test.ts>)
- 원래 기록: `PARTIAL;BODY_POINT_MEMO_VIEW_STATE_PASS_2026_11_09;STUDIO_OVERLAY_PENDING`

</details>

<details id="b049">
<summary>B049 · 한자 발음 표시</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 명시적으로 주입된 offline·ko-KR 사전만 사용해 본문 viewport 한자 원문의 발음 overlay를 만들고 문서 identity·revision·범위·원문·provider fingerprint를 재검증하며 문서 바이트를 변경하지 않는다.
- 다음 작업: 커밋 98426582에서 실제 HWP/HWPX export와 undo snapshot 불변 4/4 통과. 실제 발음 사전 데이터와 Studio 표시 UI·설정은 미구현.
- 근거: [hanja-pronunciation-overlay-b049.ts](<../../apps/editor/src/adapters/rhwp/hanja-pronunciation-overlay-b049.ts>) · [hanja-pronunciation-overlay-b049.test.ts](<../../apps/editor/tests/hanja-pronunciation-overlay-b049.test.ts>)
- 원래 기록: `PARTIAL;PASS;SAFE_OFFLINE_HANJA_PRONUNCIATION_OVERLAY_2026_11_09`

</details>

<details id="b050">
<summary>B050 · 격자 표시</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 그리기 기준 검수
- UI 명령: `view:toggle-grid`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b051">
<summary>B051 · 격자 설정</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 간격·맞추기·수명 검수
- UI 명령: `view:grid-settings`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b052">
<summary>B052 · 개체 이동 안내선</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 용지·다른 개체의 좌/중/우·상/중/하 기준으로 확대율을 반영해 안내선과 선택적 스냅을 계산한다.
- 다음 작업: 좌표·개체 수 검증·사용자 설정·전용 오버레이와 실제 WASM HWP/HWPX export 바이트 불변을 검증했다. Studio의 실제 pointer drag/resize 명령 경로 배선과 한글 직접 비교는 남음.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [object-movement-guides-b052.ts](<../../apps/editor/src/adapters/browser/object-movement-guides-b052.ts>) · [object-movement-guides-b052.test.ts](<../../apps/editor/tests/object-movement-guides-b052.test.ts>)
- 원래 기록: `PARTIAL;GUIDE_GEOMETRY_VIEW_CONTRACT_PASS_2026_11_09;DRAG_RESIZE_WIRING_PENDING`

</details>

<details id="b053">
<summary>B053 · 문서 보기 색</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 작업 영역·용지 색상은 문서 모델과 분리한 사용자 설정으로만 다루며 HWP/HWPX 저장 바이트를 변경하지 않는다.
- 다음 작업: 색상 검증·사용자별 저장·미리보기·취소·저장 실패 롤백과 실제 WASM HWP/HWPX export 바이트 불변을 검증했다. 실제 설정 대화상자와 시작 시 초기화 배선 및 한글 직접 비교는 남음.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [document-view-colors-b053.ts](<../../apps/editor/src/adapters/browser/document-view-colors-b053.ts>) · [document-view-colors-b053.test.ts](<../../apps/editor/tests/document-view-colors-b053.test.ts>)
- 원래 기록: `PARTIAL;UI_ONLY_VIEW_COLOR_CONTRACT_PASS_2026_11_09;RUNTIME_WIRING_PENDING`

</details>

<details id="b054">
<summary>B054 · 기본 도구 상자</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 이번 누락키 복구; 한글 단계별 접기 전체는 미검증
- UI 명령: `view:toolbox-basic`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b055">
<summary>B055 · 서식 도구 상자</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 재실행 및 전체 chrome 연결 검수
- UI 명령: `view:toolbox-format`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b056">
<summary>B056 · 도구 상자 사용자 설정</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 등록된 명령만 사용자별로 표시·숨김·재배치하고 필수 명령과 저장 실패를 fail-close한다.
- 다음 작업: 버전 설정 저장·복원·기본값·미리보기·취소·DOM 투영과 실제 WASM HWP/HWPX export 바이트 불변을 검증했다. 기존 리본/빠른 도구 상자 명령 목록 배선·설정 대화상자·한글 직접 비교는 남음.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [toolbar-customization-b056.ts](<../../apps/editor/src/adapters/browser/toolbar-customization-b056.ts>) · [toolbar-customization-b056.test.ts](<../../apps/editor/tests/toolbar-customization-b056.test.ts>)
- 원래 기록: `PARTIAL;TOOLBAR_CUSTOMIZATION_CONTRACT_PASS_2026_11_09;CHROME_DIALOG_WIRING_PENDING`

</details>

<details id="b057">
<summary>B057 · 스타일 작업 창</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: Jueony style panel; 한글 창 동작 비교 필요
- UI 명령: `format:apply-style`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b058">
<summary>B058 · 탐색 작업 창</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 본문·표 텍스트 탐색만 지원. 개체·수식·머리말·꼬리말·주석·고급 조건 미지원.
- UI 명령: `ext:jueony-navigation-pane`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b059">
<summary>B059 · 책갈피·개요·클립보드 작업 창</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 검증된 본문 책갈피·개요와 업무별 클립보드 기록을 하나의 읽기 전용 작업 창 상태로 투영하고 문서 identity·revision·목록 fingerprint·workspace scope를 재검증한다.
- 다음 작업: a0a381ab 선택 검사 5/5 및 실제 HWP/HWPX 바이트·undo snapshot 불변 통과. Studio 작업 창 UI와 설정 저장 연결은 남음.
- 근거: [bookmark-outline-clipboard-pane-b059.ts](<../../apps/editor/src/adapters/browser/bookmark-outline-clipboard-pane-b059.ts>) · [bookmark-outline-clipboard-pane-b059.test.ts](<../../apps/editor/tests/bookmark-outline-clipboard-pane-b059.test.ts>)
- 원래 기록: `PARTIAL;PASS;SAFE_READ_ONLY_TASK_PANE_STATE_2026_11_09`

</details>

<details id="b060">
<summary>B060 · 번역·사전·스크립트 작업 창</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: dictionary·translation·script-macro 중 명시적 offline 기능만 등록하고 문서 identity·instance·revision·active 소유권을 재검증하며 열기·탭 전환·닫기 상태를 비밀 없는 1KB 이하 설정 스키마로 보존한다.
- 다음 작업: 커밋 6754cd5e에서 실제 HWP/HWPX export 바이트·기존 undo snapshot 불변과 설정 재열기 4/4 통과. 실제 작업 창 DOM·도구 데이터·번역/매크로 실행 배선은 미구현.
- 근거: [offline-tool-pane-b060.ts](<../../apps/editor/src/adapters/browser/offline-tool-pane-b060.ts>) · [offline-tool-pane-b060.test.ts](<../../apps/editor/tests/offline-tool-pane-b060.test.ts>)
- 원래 기록: `PARTIAL;PASS;SAFE_OFFLINE_TOOL_PANE_STATE_2026_11_09`

</details>

<details id="b061">
<summary>B061 · 문서 탭·상황선·눈금자</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 기본 표시 존재; 개별 표시 옵션·수명 미검증
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b062">
<summary>B062 · 편집 화면 분할</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 두 viewport가 동일 document owner·identity·instance·revision·mutation coordinator를 공유해야 하며 복제 엔진은 차단한다.
- 다음 작업: 가로/세로·비율·활성 뷰·닫기/복원·사용자 설정과 cloned/stale/중복 뷰 차단 및 실제 WASM HWP/HWPX export 바이트 불변을 검증했다. shell DOM/iframe 생성·스크롤/선택 동기화·한글 직접 비교는 남음.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [document-split-view-b062.ts](<../../apps/editor/src/adapters/iframe/document-split-view-b062.ts>) · [document-split-view-b062.test.ts](<../../apps/editor/tests/document-split-view-b062.test.ts>)
- 원래 기록: `PARTIAL;SHARED_DOCUMENT_SPLIT_CONTRACT_PASS_2026_11_09;SHELL_IFRAME_WIRING_PENDING`

</details>

<details id="b063">
<summary>B063 · 문서 창 배열</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 다중 문서 창 descriptor와 OS batch callback의 안전 계약만 구현한다.
- 다음 작업: commit 28efb1ae 기준 가로/세로 바둑판·계단식 계획과 document identity·revision·window epoch 재검증·단일 batch 적용·readback 실패 전체 rollback을 5/5로 확인했다. 한 창·hidden·modal·이동 불가·중복·stale은 callback 전에 차단한다. 실제 native host callback·메뉴 UI·한글 창 배열 비교는 미연결이라 부분이다.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [document-window-arrangement-b063.ts](<../../apps/editor/src/adapters/browser/document-window-arrangement-b063.ts>) · [document-window-arrangement-b063.test.ts](<../../apps/editor/tests/document-window-arrangement-b063.test.ts>)
- 원래 기록: `PARTIAL;SAFE_WINDOW_LAYOUT_CONTRACT_PASS_2026_11_09;NATIVE_HOST_WIRING_PENDING`

</details>

<details id="b148">
<summary>B148 · 글자판 설정</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: system-ime·두벌식·세벌식390·로마자의 앱 내부 전역 선택만 버전·크기 제한 설정으로 보존하고 활성 문서 identity·instance와 IME 조합 상태를 재검증한다.
- 다음 작업: 커밋 71eeb1b6에서 실제 HWP/HWPX export 바이트·재열기·기존 undo snapshot 불변과 설정 손상/저장 실패 차단 4/4 통과. Windows IME·한글 글자판 자체 변경·Studio UI는 미구현.
- 근거: [keyboard-profile-b148.ts](<../../apps/editor/src/adapters/browser/keyboard-profile-b148.ts>) · [keyboard-profile-b148.test.ts](<../../apps/editor/tests/keyboard-profile-b148.test.ts>)
- 원래 기록: `PARTIAL;PASS;SAFE_APP_LOCAL_KEYBOARD_PROFILE_2026_11_09`

</details>

<details id="b150">
<summary>B150 · 사용자 설정</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 메뉴·도구 모음·키매핑만 포함하는 이식 가능 v1 사용자 프로필과 allowlist·크기 제한·단축키 충돌 검사·revision CAS·원자적 롤백 저장소를 제공한다.
- 다음 작업: 0bed1a17·3418b2da 선택 검사 6/6 및 strict TypeScript·모듈 경계 검사 통과. 실제 설정 UI와 Studio 명령 소비 연결은 남음.
- 근거: [user-profile-b150.ts](<../../apps/editor/src/modules/preferences/application/user-profile-b150.ts>) · [index.ts](<../../apps/editor/src/modules/preferences/public/index.ts>) · [atomic-user-profile-repository-b150.ts](<../../apps/editor/src/adapters/browser/atomic-user-profile-repository-b150.ts>) · [user-profile-b150.test.ts](<../../apps/editor/tests/user-profile-b150.test.ts>)
- 원래 기록: `PARTIAL;PASS;PORTABLE_USER_CUSTOMIZATION_PROFILE_2026_11_09`

</details>

<details id="b151">
<summary>B151 · 환경 설정</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 대표 글꼴·보기·테마·대화상자 옵션·복구·새 문서 기본값 JSON 교환, 버전/범위·동시 변경·부분 저장 실패 복원·재실행 검사. 업무/문서별 커서·전체 한글 환경 이관과 수명 비교 남음.
- UI 명령: `tool:options; tool:settings-backup`
- 근거: [session.json](<../evidence/pre-agent-2026-10-13/checks/session.json>) · [formatting.json](<../evidence/pre-agent-2026-10-13/checks/formatting.json>) · [basic-text-browser.json](<../evidence/remaining-editor-2026-10-13/basic-text-browser.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b152">
<summary>B152 · 스킨 설정</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: Studio theme/skin 일부 재사용
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b179">
<summary>B179 · 메뉴 키팁</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: Studio 메뉴 포커스와 한글 키팁 체계 차이
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b180">
<summary>B180 · 빠른 메뉴</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 현재 선택의 Shift+F10 빠른 메뉴·비활성 건너뛰기·방향/Home/End/Enter/Space/Esc·포커스 복원 검사. 한글 전체 메뉴 항목·접근키·특수 개체 문맥 비교 남음.
- UI 명령: `; ext:jueony-context-menu`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [basic-text-browser.json](<../evidence/remaining-editor-2026-10-13/basic-text-browser.json>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b181">
<summary>B181 · 문서 탭 순환</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 동일 업무 본문 문서 Ctrl+Tab/Ctrl+Shift+Tab 순환, 순서 wrap·선택/bytes 보존·modal/IME/채팅 격리 검수. 표 Ctrl+Tab 문자 삽입·Ctrl+Shift+Tab 내어쓰기 분리. 특수 영역/단일 창 전체 한글 비교는 남음.
- UI 명령: `host:document-tab-cycle`
- 근거: [session.json](<../evidence/pre-agent-2026-10-13/checks/session.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="g012">
<summary>G012 · 앱과 편집기의 중복 메뉴 통합</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 통합 메뉴; 전체 한글 리본/작업 창 동등성 제외
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g013">
<summary>G013 · 채팅·문서 사이 가변 너비</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 드래그·키보드·초기화·재실행 저장
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [18-pane-resize-agent-check.md](<../18-pane-resize-agent-check.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g014">
<summary>G014 · 채팅 목록·폴더 트리 사이 가변 높이</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 업무 화면 분할 조절; Chrome에서 키보드·마우스 조절과 재열기 확인; OS 조합 검증 별도
- 다음 작업: 관련 변경 시 키보드·마우스 및 높이 복원 회귀 검사
- 근거: [12-mvp-implementation.md](<../12-mvp-implementation.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>)
- 원래 기록: `CHROME_SIDEBAR_POINTER_KEYBOARD_AND_RELOAD_PASS_2026_11_22`

</details>

<details id="g015">
<summary>G015 · 문서 집중 보기·패널 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 동일 문서 엔진 유지·패널 표시 환경 저장
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [28-continuation-implementation.md](<../28-continuation-implementation.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g016">
<summary>G016 · 문서 탭 순환과 활성 탭 소유</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 지원 문서 탭·키 경로; 모든 창 관리 제외
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g017">
<summary>G017 · 채팅 Enter 전송·Shift+Enter 줄바꿈</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 입력·진행·오류 표시와 실제 요청 흐름
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [19-agent-interaction-fix.md](<../19-agent-interaction-fix.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g018">
<summary>G018 · 미지원 기능의 성공 표시 차단</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 불가 명령·잘못된 범위·보호 원본 요청 거절
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="n019">
<summary>N019 · 한글의 모든 리본·빠른 메뉴·문맥 메뉴 비교</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 하위 dialog/표·개체·특수 영역·disabled 조건까지
- 다음 작업: 문단 띠와 삽입 메모 자리표시의 비활성 조건을 Chrome 메뉴·문맥 메뉴에서 검증했다. 본문 일반 그림의 우클릭 속성을 기존 개체 검증 명령에 연결했다. HWP·HWPX에서 확인·취소·저장 재열기와 개체가 바뀐 대화상자의 거절을 확인했다. 본문 수식 속성에도 같은 문서·개체 검증을 연결했다. HWP·HWPX의 크기 적용, 취소, 문서 또는 개체가 바뀐 경우의 거절과 저장·재열기를 확인했다. 최상위 표를 우클릭한 속성에도 같은 검증을 연결했다. HWP·HWPX에서 실제 표 테두리로 열어 취소·변경·재열기와, 열린 뒤 표가 바뀐 경우의 거절을 확인했다. 입력 메뉴의 메모 넣기에서 본문 한 지점에 한 줄 메모를 추가하고 검토 메뉴의 문서 메모에서 확인한다. Chrome의 HWP·HWPX에서 취소, 바뀐 위치와 선택 범위의 거절, 기존 본문·메모 보존, 한 번 되돌리기·저장·재열기를 확인했다. 입력 메뉴에서 단일 단 본문의 문단 띠를 적용했다. HWP·HWPX에서 원문 보존, 되돌리기·다시 실행과 저장·재열기를 확인했다. 여러 단에서 비활성 상태를 대조했다. 그 밖의 주석과 독립 한글 전체 메뉴 비교가 남았다. 문맥 메뉴의 계산식 명령을 작업창 표 메뉴와 Studio 표 리본에 연결했다. HWP·HWPX에서 계산 결과와 이웃 셀, 실행 취소 및 저장·재열기를 확인했다. 공식 253 r16 Chrome에서 HWP·HWPX 작업창 표 메뉴의 계산식 클릭, 본문 비활성, 기존 블록 계산식, 취소와 결과 12.00의 저장·재열기를 확인했다.
- 상위 항목: [B054](<12-ui-and-shortcuts.md#b054>) 기본 도구 상자
- 근거: [25-hangul-parity-and-state-plan.md](<../25-hangul-parity-and-state-plan.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [insert-placeholder-capability-n019.ts](<../../apps/editor/src/shortcuts/insert-placeholder-capability-n019.ts>) · [insert-placeholder-command-patches-n019.mjs](<../../apps/editor/scripts/integration/insert-placeholder-command-patches-n019.mjs>) · [insert-placeholder-capability-n019.test.ts](<../../apps/editor/tests/insert-placeholder-capability-n019.test.ts>) · [insert-placeholder-studio-browser-n019.test.ts](<../../apps/editor/tests/insert-placeholder-studio-browser-n019.test.ts>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [picture-context-properties.json](<../evidence/parallel-implementation-2026-11-22/picture-context-properties.json>) · [root-equation-context-properties.json](<../evidence/parallel-implementation-2026-11-22/root-equation-context-properties.json>) · [root-table-context-properties-236.json](<../evidence/parallel-implementation-2026-11-22/root-table-context-properties-236.json>) · [point-memo-insert-menu-236.json](<../evidence/parallel-implementation-2026-11-22/point-memo-insert-menu-236.json>) · [paragraph-band-insert-menu-236.json](<../evidence/parallel-implementation-2026-11-22/paragraph-band-insert-menu-236.json>) · [table-formula-menu-routing-253.json](<../evidence/parallel-implementation-2026-11-22/table-formula-menu-routing-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;STATIC_MENU_REACHABILITY_2026_11_08;INSERT_PLACEHOLDER_CAPABILITY_GATE_2026_11_09;INSERT_PLACEHOLDER_ACTUAL_UI_DISABLED_2026_11_09;GOAL_RESUMED_2026_11_22;ROOT_EQUATION_CONTEXT_PROPERTIES_2026_11_23;ROOT_TABLE_CONTEXT_PROPERTIES_2026_11_23;SUPPORTED_BODY_POINT_MEMO_MENU_2026_11_23;PARAGRAPH_BAND_ACTUAL_INPUT_MENU_2026_11_23;TABLE_FORMULA_SHARED_MENU_ENTRY_2026_11_23;TABLE_FORMULA_WORKBENCH_CHROME_253_R16_2026_11_23`

</details>

<details id="n020">
<summary>N020 · 한글 대화상자 활성화 오류 재현·해결</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: capture/foreground/modal owner/session/integrity/input binding 증거 수집에서 정책 판정·최대 1회 refresh·activate·post-activation 증거 재검증·semantic input까지 순서화하고 모든 drift와 권한 실패를 입력 전에 fail-closed
- 다음 작업: 정책·coordinator 19/19와 strict TypeScript 검사를 통과했다. 실제 host/Computer Use 관찰·실행 경로와 실제 한글 대화상자 검증은 미연결·미실행이라 부분이다. OS 보호 우회와 SendKeys fallback·무한 재시도는 없다.
- 상위 항목: [B098](<07-formatting-and-styles.md#b098>) 스타일
- 근거: [39-native-dialog-investigation.md](<../39-native-dialog-investigation.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;NATIVE_DIALOG_ACTIVATION_POLICY_2026_11_09;NATIVE_DIALOG_ACTIVATION_COORDINATOR_2026_11_09`

</details>

<details id="n021">
<summary>N021 · 본문/표/특수 영역 전체 단축키 매트릭스</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 단일 구역의 최상위 본문에서 쪽 번호를 만들거나 변경하고, 쪽 메뉴와 Ctrl+N,P로 같은 대화상자를 연다. 특수 영역, 다구역, 모호한 컨트롤과 입력 조합 중에는 적용을 거절한다.
- 다음 작업: Chrome의 Ctrl+N,P로 HWP·HWPX의 쪽 번호를 원래 문단에서 바꿨다. 세 구역 문서에서 2구역 번호 위치를 바꾸면 1구역은 유지되고 설정이 없는 3구역은 새 위치를 이어받았다. 저장·재열기와 같은 커서 위치에서 한 번 되돌린 바이트를 확인했다. 셀 미주에서 Alt+V로 기존 다른 이름으로 저장을 연다. HWP·HWPX에서 취소, 별도 파일 저장과 재열기 및 미주 선택과 원본 보존을 확인했다. 일반 표 셀의 글상자에서 수정 키 없는 좌우 방향키를 해당 문단의 Unicode 문자 단위로 적용한다. HWP·HWPX에서 문단 경계와 원본 보존을 확인했다. 일반 셀 글상자에서 하나의 물리 줄로 확인된 경우 End로 같은 줄 끝에 이동한다. HWP·HWPX의 Unicode 문자, 반복 입력, 네이티브 좌표 및 원본을 대조했다. 여러 줄로 감긴 일반 셀 글상자에서도 현재 줄의 끝 좌표를 확인하면 End로 그 줄 끝에 이동한다. HWP·HWPX에서 원래 글상자 경로, 반복 End와 잘린 줄의 거절을 대조했다. 여러 줄 Home과 다른 특수 영역·독립 한글 비교가 남았다. HWP·HWPX의 줄바꿈된 일반 표 셀 글상자에서 Home이 현재 줄의 시작에 표시됐다. 둘째·셋째 줄, 반복 키, 잘린 범위 차단과 본문·다른 글상자·병합 셀·합성 조합 상태 대조 10건을 확인했다. HWP·HWPX의 일반 셀 글상자에서 Shift+Home·Shift+End가 현재 줄 시작과 끝까지 선택한다. 244 Chrome에서 선택 기준점, 한 번 더 눌렀을 때의 범위, 잘린 줄과 원본 보존을 20건 대조했다. 격리 253 Chrome의 HWP·HWPX에서 일반 셀 글상자의 위·아래 키가 같은 문단의 인접 줄로 이동했다. 짧은 줄을 지나도 원래 가로 위치를 기억했고 잘린 줄과 문단 경계에서 멈췄다. Home·End·좌우·이모지·수정키·합성 IME와 일반 본문의 기존 동작을 대조했다. 공식 253 r3 Chrome의 실제 키 입력에서 HWP·HWPX의 줄 이동과 잘린 줄 차단을 4건 다시 통과했다. 합성 HWP·HWPX에서 보호 셀 직접 선택과 F5 혼합 선택에 Ctrl+B·Alt+Shift+B를 적용하지 않아 바이트와 이력을 보존했다. 보호 셀을 제외한 선택의 일반 동작도 대조했다.
- 상위 항목: [B169](<08-tables.md#b169>) 첫 셀·셀 블록
- UI 명령: `page:page-number-dialog`
- 근거: [16-hangul-shortcuts-plan.md](<../16-hangul-shortcuts-plan.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [page-number-position-n021.ts](<../../apps/editor/src/adapters/rhwp/page-number-position-n021.ts>) · [page-number-position-dialog-n021.ts](<../../apps/editor/src/adapters/browser/page-number-position-dialog-n021.ts>) · [page-number-position-n021-patches.mjs](<../../apps/editor/scripts/integration/page-number-position-n021-patches.mjs>) · [page-number-position-n021.test.ts](<../../apps/editor/tests/page-number-position-n021.test.ts>) · [page-number-position-n021-studio-patches.test.ts](<../../apps/editor/tests/page-number-position-n021-studio-patches.test.ts>) · [zzzzzzzzzzzzzzzzzzz-page-number-position.patch](<../../engine/patches/zzzzzzzzzzzzzzzzzzz-page-number-position.patch>) · [verify-document-engine-package.mjs](<../../scripts/verify-document-engine-package.mjs>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-session-expansion.mjs](<../../apps/editor/scripts/verify-session-expansion.mjs>) · [zzzzzzzzzzzzzzzzzzzzz-page-number-position-update.patch](<../../engine/patches/zzzzzzzzzzzzzzzzzzzzz-page-number-position-update.patch>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [table-cell-endnote-save-as.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-save-as.json>) · [ordinary-cell-textbox-horizontal-keys.json](<../evidence/parallel-implementation-2026-11-22/ordinary-cell-textbox-horizontal-keys.json>) · [ordinary-cell-textbox-end-236.json](<../evidence/parallel-implementation-2026-11-22/ordinary-cell-textbox-end-236.json>) · [ordinary-cell-textbox-wrapped-end-236.json](<../evidence/parallel-implementation-2026-11-22/ordinary-cell-textbox-wrapped-end-236.json>) · [ordinary-cell-textbox-wrapped-home-236.json](<../evidence/parallel-implementation-2026-11-22/ordinary-cell-textbox-wrapped-home-236.json>) · [wrapped-cell-textbox-shift-home-end-244.json](<../evidence/parallel-implementation-2026-11-22/wrapped-cell-textbox-shift-home-end-244.json>) · [wrapped-table-cell-textbox-vertical-253.json](<../evidence/parallel-implementation-2026-11-22/wrapped-table-cell-textbox-vertical-253.json>) · [document-tool-evidence-and-protected-bold-253.json](<../evidence/parallel-implementation-2026-11-22/document-tool-evidence-and-protected-bold-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;SHORTCUT_CONTEXT_AUDIT_2026_11_08;CLEAR_CHARACTER_STYLE_2026_11_09;MACRO_RECORDING_API_BLOCKER_2026_11_09;SPECIAL_STORY_CONTEXT_2026_11_09;SPECIAL_STORY_SAFE_GLOBALS_2026_11_09;PAGE_NUMBER_POSITION_ENGINE_2026_11_09;PAGE_NUMBER_POSITION_DIALOG_2026_11_09;SCOPED_CHECKLIST_COMPLETION_2026_11_21;CELL_ENDNOTE_SAVE_AS_SHORTCUT_2026_11_23;ORDINARY_CELL_TEXTBOX_HORIZONTAL_KEYS_2026_11_23;ORDINARY_CELL_TEXTBOX_END_2026_11_23;VISIBLE_WRAPPED_CELL_TEXTBOX_LINE_END_2026_11_23;WRAPPED_CELL_TEXTBOX_HOME_CHROME_236_2026_11_23;WRAPPED_CELL_TEXTBOX_SHIFT_HOME_END_244_2026_11_23;WRAPPED_CELL_TEXTBOX_VERTICAL_KEYS_CANDIDATE_253_2026_11_23;WRAPPED_CELL_TEXTBOX_VERTICAL_KEYS_OFFICIAL_253_R3_2026_11_23;PROTECTED_CELL_BOLD_ALIASES_2026_11_23`

</details>

<details id="n023">
<summary>N023 · 큰 DPI·배율·좁은 화면 전체 환경</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: visualViewport CSS 좌표의 DOM 경계 clamp·상단 flip·resize/scroll 재배치·devicePixelRatio 이중 적용 방지와 다중 browser surface에서 활성 문서 identity·instance·geometry sequence가 정확히 일치하는 evidence 기반 popup 배치
- 다음 작업: Chrome에서 DPR·좁은 화면·뷰포트 배율 등 6건을 다시 검증했다. 화면·콘솔·외부·누락 리소스 오류가 모두 0이었다. Chrome 120%·150%에서 탭 교체와 문서 스크롤 때 표 문맥 메뉴를 닫고, 다시 연 메뉴를 보이는 영역 안에 배치했다. 키보드 End로 마지막 항목에 갈 때 메뉴 내부가 스크롤됐다. Windows OS 배율·다중 모니터와 독립 한글은 별도다. Windows Chrome의 760×690 창에서 120%·150%와 기기 픽셀비 1.25·2를 조합했다. 좁은 표 메뉴의 이름과 단축키를 줄바꿈해 기존 글자 잘림 16개 관측 단계를 해소했다. 가로 스크롤, Shift+F10·End·Esc, 포커스·캐럿, 탭 전환과 더 넓은 창을 검증했다. 물리 다중 모니터는 남았다. 책갈피 상호참조 추가와 변경에서 긴 이름이 선택 상자의 너비를 늘리던 문제를 수정했다. DPR 1.5의 CSS 너비 279인 편집기에서 HWP·HWPX 선택·취소·적용을 검증했다. 245 격리 Chrome의 280·330 CSS 픽셀과 DPR 1.5에서 변경 승인 창 제목과 버튼을 보이게 했다. 긴 문서명·참고자료명과 구조 미리보기를 본문에서 스크롤했다. 두 번째 열기, 키보드와 1200픽셀 배치를 대조했다. 245 r2 기반 격리 후보에서 저장 상태를 다음 줄로 배치해 280·330 CSS 픽셀의 문서 탭과 상태 표시를 함께 표시했다. 두 파일 형식에서 실제 탭 클릭을 확인했고 420·850 CSS 픽셀의 배치와 클릭 좌표는 기존과 같다. 공식 246에서 승인 창의 세 폭과 키보드 승인·취소 6회를 확인했다. 280·330픽셀에서 휠과 키보드로 미리보기 끝까지 이동했다. 메뉴 기준점이 보이는 영역을 완전히 벗어나면 경계에 맞춘 뒤 남은 높이를 계산한다. 여백보다 작은 영역과 기존 배율·메뉴 뒤집기를 집중 검사 13건으로 대조했다. Chrome에서 새 너비에 맞춘 메뉴 높이를 다시 측정해 화면 위·아래 기준점, 확대·스크롤을 포함한 여덟 가지를 확인했다.
- 상위 항목: [B061](<12-ui-and-shortcuts.md#b061>) 문서 탭·상황선·눈금자
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [viewport-placement-browser-n023.html](<../../apps/editor/scripts/fixtures/viewport-placement-browser-n023.html>) · [viewport-placement-browser-n023.ts](<../../apps/editor/scripts/fixtures/viewport-placement-browser-n023.ts>) · [verify-viewport-placement-browser-n023.mjs](<../../apps/editor/scripts/verify-viewport-placement-browser-n023.mjs>) · [viewport-placement-n023-evidence.ts](<../../apps/editor/src/adapters/browser/viewport-placement-n023-evidence.ts>) · [viewport-placement-n023-evidence.test.ts](<../../apps/editor/tests/viewport-placement-n023-evidence.test.ts>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-viewport-placement-browser-n023.mjs](<../../apps/editor/scripts/verify-viewport-placement-browser-n023.mjs>) · [table-context-menu-viewport-236.json](<../evidence/parallel-implementation-2026-11-22/table-context-menu-viewport-236.json>) · [table-context-menu-narrow-236.json](<../evidence/parallel-implementation-2026-11-22/table-context-menu-narrow-236.json>) · [bookmark-page-dialog-narrow-241.json](<../evidence/parallel-implementation-2026-11-22/bookmark-page-dialog-narrow-241.json>) · [narrow-reference-change-approval-245.json](<../evidence/parallel-implementation-2026-11-22/narrow-reference-change-approval-245.json>) · [document-start-assistant-narrow-tabs-245.json](<../evidence/parallel-implementation-2026-11-22/document-start-assistant-narrow-tabs-245.json>) · [offscreen-popup-viewport-253.json](<../evidence/parallel-implementation-2026-11-22/offscreen-popup-viewport-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;VISUAL_VIEWPORT_MENU_PLACEMENT_2026_11_09;EDGE_VIEWPORT_PLACEMENT_2026_11_09;MULTI_SURFACE_CSS_EVIDENCE_2026_11_09;NATIVE_DPI_COORDINATES_BLOCKED_2026_11_09;SCOPED_CHECKLIST_COMPLETION_2026_11_21;TABLE_CONTEXT_MENU_VIEWPORT_236_2026_11_23;NARROW_TABLE_MENU_REFLOW_CHROME_236_2026_11_23;BOOKMARK_DIALOG_NARROW_REFLOW_CHROME_241_2026_11_23;NARROW_APPROVAL_FIXED_TITLE_AND_ACTIONS_245_2026_11_23;NARROW_DOCUMENT_TAB_RETURN_245_2026_11_23;DEFAULT_246_INTEGRATED_2026_11_23;OFFSCREEN_POPUP_ANCHOR_VIEWPORT_CLAMP_253_2026_11_23;CHROME_OFFSCREEN_MENU_NATURAL_HEIGHT_253_2026_11_23`

</details>

## 함께 보는 기능

- [상태 저장·환경·선택 복원](<13-state-and-preferences.md>)
- [본문 편집·입력·선택·찾기](<06-editing-and-selection.md>)
- [글자·문단·스타일·번호](<07-formatting-and-styles.md>)

이 파일은 자동 생성한다. 상태는 [CSV](<../jueony-work-checklist.csv>)에서, 기능 배치는 [분류 원본](<../checklist-features.json>)에서 수정한다.
