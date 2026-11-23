# 반복 작업·공무원 업무 양식

[← 종합 진행 현황](<../jueony-progress.md>) · [전체 검색](<../jueony-work-checklist.html>) · [완료 규칙](<../97-master-work-checklist.md>)

문서마당·상용구·기관 양식, 반복 명령, 매크로 기록·재생과 메일 머지.

## 진행 요약

실행 작업 **7개**, 상위 범위 **5개**. CSV의 기록을 기능별로 표시한 문서다.

| 구분 | 실행 작업 | 상위 범위 |
| :--- | :---: | :---: |
| 구현 | 완료 4/7 · 부분 3 | 완료 0/5 · 부분 5 |
| 검증 | 완료 3/7 · 부분 4 | 완료 0/5 · 부분 5 |
| Agent 연결 | 연결 🟢 **6/6** · 부분 0 · 해당 없음 1 | 연결 0/5 · 부분 1 · 미연결 4 |

☑ 완료/연결 · ◐ 부분 · ☐ 대기 · ? 재점검 · — 해당 없음. 검증 완료에는 필요한 한글 직접 비교도 포함한다. 구현 완료만으로 세 축 완료가 되지 않는다.

상위 범위는 세 축 완료 **0/5개**다. 세부 작업 완료 수와 분리해서 읽는다.

## 먼저 할 일

- **구현** [N038](<04-macros-and-business.md#n038>) **반복 작업의 표·개체 명령 확장** — 로컬 Qwen의 본문 글상자 단색 채우기를 반복 작업으로 저장했다. HWP·HWPX의 글상자 내부 굵게·내용과 다른 글상자를 보존하고, 실행 취소와 모델 재호출 없는 재생·저장·재열기를 확인했다. 표 쪽 나눔 변경을 반복 작업으로 저장하고 같은 원문·서식·격자의 표에 직접 적용한다. HWP·HWPX의 취소, 모델 재호출 없는 재생, 한 번 되돌리기 및 저장·재열기를 확인했다. 공식 234 앱에서 로컬 Qwen의 쪽 나눔을 승인하고 둘째 표에 모델 재호출 없이 반복하는 두 형식을 대조했다. 제목 행 수·쪽마다 반복·쪽 나눔을 묶어 저장할 수 있다. 실제 Qwen과 Chrome의 HWP·HWPX에서 모델 재호출 없이 둘째 표에 재생하고, 이미 제목 상태가 달라진 표의 재생은 거절했다. 저장·재열기와 원본 되돌리기를 대조했다. 로컬 Qwen으로 승인한 일반 사각 글상자의 저장 글자 스타일도 반복 작업으로 저장한다. 같은 원문·초기 글자 모양·저장 스타일 정의인 별도 글상자를 직접 선택하고 미리 본다. HWP·HWPX에서 추가 모델 호출 없는 승인과 취소, 한 번 되돌리기, 옆 개체·본문 보존 및 저장·재열기를 확인했다. 그 밖의 일반 개체 명령 확장이 남았다. 239 Chrome의 HWP·HWPX에서 실제 Qwen의 누름틀 사이 문구 늘리기를 등록하고 다른 중첩 표에 재생했다. 필드 값과 초기 서식이 같은 대상을 직접 선택해 확인하고, 추가 모델 호출 없이 취소·원복·저장 재열기를 검증했다. 245 엔진 기반 격리 앱에서 실제 Qwen이 바꾼 중첩 표의 아래 한 줄 캡션을 HWP·HWPX의 반복 작업으로 기록했다. 다른 문서의 같은 원문·서식·배치를 가진 표를 직접 선택해 승인·취소, 모델 재호출 없는 실행, 원복, 저장 재열기를 확인했다. 캡션의 늘리기·줄이기 모두 두 파일 형식에서 검증했다. 공식 246의 HWP·HWPX에서도 실제 Qwen 기록 뒤 늘리기·줄이기 총 4건을 모델 재호출 없이 반복했다. 247 r2의 HWP·HWPX에서 위쪽 한 줄 캡션 늘리기·줄이기를 실제 Qwen으로 기록했다. 같은 원문·서식·간격을 검증한 다른 문서의 표에 모델 재호출 없이 반복했다. 아래쪽 캡션의 기존 저장 형식과 검증 지문을 유지했다. 공식 248에서 HWP·HWPX의 위·아래 한 줄 일반 한글 캡션을 실제 Qwen으로 바꿨다. 변경 전후를 검증한 뒤 승인하고, 원문·서식이 일치하는 다른 문서 표에서 모델 재호출 없이 반복했다. 원래 위치와 원문·조판이 같은 중첩 표를 직접 선택해 위쪽 한 줄 캡션 삭제를 재실행한다. 253 엔진의 HWP·HWPX에서 저장·재열기와 한 번의 되돌리기, 다른 표·보호·겹침·승인 중 원문 변경의 거절을 검사했다. 공식 253 r6 Chrome의 HWP·HWPX에서 모의 응답으로 기록하고, 다른 표는 선택을 막았다. 취소·승인, 추가 모델 호출 없는 재실행, 한 번 되돌리기·다시 실행, 저장·재열기와 Chrome에서 다시 열었을 때의 반복 작업 보존을 확인했다. 중첩 표의 새 아래쪽 캡션을 반복 작업 v9로 기록한다. 다른 HWP·HWPX에서 원문·조판이 일치하는 무캡션 표를 직접 선택해 모델 재호출 없이 실행하고 저장·재열기와 한 번 되돌리기 바이트를 검증했다. r34 실제 메뉴 재실행 검증은 남았다.
- **구현** [N040](<04-macros-and-business.md#n040>) **기관별 공식 양식·공문 업무 흐름** — 실제 로컬 Qwen으로 만든 검토 문장을 같은 HWP·HWPX 양식의 혼합 서식 병합 셀과 확인 가능한 단일 문단 머리말·홀수 꼬리말에 채웠다. 짝수 꼬리말과 원본을 보존하고 사본과 검토 ZIP을 Chrome에서 재열었다. 혼합 서식 한 문단에서 표시가 양쪽에 같은 글자 모양이 있는 구간 안에 있을 때 입력한다. 로컬 Qwen과 Chrome에서 HWP·HWPX의 기본 머리말 수동값과 홀수 꼬리말 AI 값을 저장·재열어 전체 서식, 짝수 꼬리말과 원본을 확인했다. 서식 경계를 넘는 표시는 모델 호출 전에 거절했다. 혼합 서식 한 문단에 표시한 복수 항목을 채운다. 실제 Qwen과 Chrome의 HWP·HWPX에서 같은 모양과 서로 다른 모양의 두 항목, 반복 수동값, 초안 값, 원본과 짝수 꼬리말을 저장·재열기 뒤 대조했다. 다문단·복합 개체, 기관 전자결재와 공식 보존소 검증이 남았다. 237 엔진의 HWP·HWPX 양식에서 두 문단짜리 머리말·홀수 꼬리말의 표시를 채웠다. 실제 Qwen에는 안내 항목과 작성 메모만 보냈다. Chrome에서 서식·쪽 적용 범위·짝수 꼬리말·원본을 별도 사본 저장 뒤 대조했다. 숨은 필드가 있으면 모델 요청 전에 거절했다. 복합 양식과 독립 한글 비교가 남았다. 244로 세 문단짜리 머리말과 홀수 꼬리말을 HWP·HWPX에서 채웠다. 세 번째 문단까지 서식과 쪽 적용 범위를 확인했고 실제 Qwen에는 안내 항목과 작성 메모를 전달했다. 숨은 필드·표시를 가로지르는 서식·네 문단 원본은 모델 호출 전에 거절했다. 공식 249의 HWP·HWPX에서 네 문단의 머리말·홀수 꼬리말을 채웠다. 현재 쪽의 실제 표시 범위를 원본·사본·재열기에서 검증했다. 보이는 영역이 모자라거나 입력 뒤 글자가 잘리는 경우와 숨은 필드를 거절했다. 실제 Qwen에는 초안 항목과 작성 메모만 전달했다. 합성 HWP·HWPX의 검토 ZIP 보관 취소가 다른 작성자의 같은 이름 빈 파일을 지우지 않도록 했다. 정상 보관의 원본·붙임·잔존 조건과 취소 시 파일 보호를 모의 폴더에서 대조했다.
- **구현** [N039](<04-macros-and-business.md#n039>) **수동 편집 동작의 매크로 기록·재생** — Chrome에서 실제 Ctrl+V·Ctrl+X로 HWP·HWPX의 일반 본문과 표 셀을 편집하고 기록을 재생했다. 로컬 Qwen에는 붙여넣은 실제 값 대신 표식만 전달했다. 구역 마지막 일반 본문 문단 끝에서 선택 없이 붙인 일반 텍스트 두 줄도 기록한다. 실제 Chrome과 로컬 Qwen으로 HWP·HWPX의 재실행·재생·한 번 되돌리기·저장·재열기를 확인했다. 지원 범위를 벗어난 여러 줄 붙여넣기와 다중 문단 잘라내기는 일반 편집 뒤 기록을 취소한다. 가려진 표 셀 기록에도 같은 전용 모델 요청을 적용해 실제 로컬 Qwen의 HWP·HWPX 표 셀 두 건과 전체 Chrome 8건을 통과했다. 원문과 값은 자리표식으로 전달했고, 기록과 다른 명령의 거절·저장·재열기·되돌리기를 대조했다. 그 외 복합 편집 기록과 운영 모델 검증이 남았다. 마지막 문단 바로 앞의 일반 본문 끝에서 선택 없이 붙인 두 줄을 기록했다. 실제 Chrome의 HWP·HWPX에서 새로고침 후 재생, 아래 문단의 본문과 서식, 한 번 되돌리기, 저장·재열기를 확인했다. 아래 문단의 서식이 바뀐 대상은 재생 전에 거절했다. HWP의 이 기록을 실제 로컬 Qwen에 전송했다. 원문과 입력값을 보내지 않았고 모델이 자리표식으로 된 두 명령을 그대로 돌려줬다. 검증된 응답을 적용하기 전 문서와 원본을 유지했고, 한 번 되돌리기와 다시 실행 및 저장·재열기를 확인했다. 두 줄 편집 기록의 검증된 작업과 자리표식에 맞춰 실제 로컬 Qwen의 JSON 응답을 제한했다. 기본 241에서 HWP·HWPX 각 한 번의 호출로 정확한 두 작업을 반환했고, 원본 보존과 되돌리기·다시 실행·저장·재열기를 대조했다. 문서 마지막 구역의 마지막 일반 본문 문단 끝에서 선택 없이 붙인 세 줄을 기록한다. 243의 HWP·HWPX에서 새로고침 후 재생·되돌리기·다시 실행·저장과 실제 Qwen의 자리표식 응답을 대조했다. 별도로 일반 본문 한 문단 안의 정·역방향 선택을 실제 Ctrl+V로 바꾼 뒤 한 번의 실행 취소로 원래 글자를 복원했다. 두 형식에서 오류 주입 시 문서와 선택을 보존했다. 같은 쪽의 이어진 일반 본문 문단 두 개를 선택해 Ctrl+V로 바꾼 뒤, HWP·HWPX의 정·역방향에서 한 번의 실행 취소로 두 문단 경계와 원래 글자를 복원했다. 다시 실행, 저장·재열기와 주변 서식을 대조했고 오류 주입에서 문서와 선택을 유지했다. 격리 247의 한 쪽 일반 본문에서 이어진 세 문단을 선택해 Ctrl+V로 바꿨다. HWP·HWPX 정·역방향에서 한 번의 실행 취소로 원래 경계·텍스트·서식을 복원했고 저장·재열기와 오류 보호를 확인했다. 두 문단과 가운데 표가 있는 기존 선택을 대조했다. 공식 247 r2에서도 세 문단·가운데 표·두 문단의 Chrome 검증 14건을 통과했다. 한 쪽·한 구역에서 제어가 없는 연속 본문 문단을 붙여넣기 전에 실제 문단 수와 범위를 검사한다. 격리 Chrome의 HWP·HWPX에서 4문단과 8문단의 정·역방향, 한 번 되돌리기, 저장·재열기와 실패 복원을 확인했다. 공식 248에서 4문단·8문단과 가운데 표를 포함해 실제 클립보드 14건을 재검증했다. 같은 쪽의 인접 일반 본문 두 문단을 선택해 두 줄을 붙일 때, 원문·실제 저장 서식과 두 저장 사본이 일치하면 기록한다. 격리 Chrome의 HWP·HWPX에서 재생·원복·재열기를 확인했고 실제 Qwen에는 고정 주소와 범위·입력값의 자리표식만 전달했다. 저장 사본이 다르면 일반 붙여넣기의 실행 취소를 유지하고 기록을 취소했다. 공식 249 기본 앱에서 두 문서 형식의 매크로와 실제 Qwen 응답을 재검증했다. 한 일반 본문 문단의 기존 탭 양쪽 입력·삭제를 수동으로 재생한다. HWP·HWPX 네 경우에서 탭과 서식, 한 번 되돌리기와 저장·재열기를 유지했다.

## 기능별 작업표

관련된 상위 기능과 실행 작업을 함께 묶었다. 각 표는 최대 8개 항목이며, 완료된 항목도 같은 표에 유지한다. ID를 누르면 아래의 완료조건·근거로 이동한다. **범위** 행은 상위 점검, **작업** 행은 실행 작업으로 중복 집계하지 않는다.

- [문서마당](<#work-1>)
- [파일 · 상위 기능 점검](<#work-2>)
- [입력 · 상위 기능 점검](<#work-3>)
- [도구 · 상위 기능 점검](<#work-4>)
- [스크립트 매크로](<#work-5>)
- [검색·반복 · 독립 실행 작업](<#work-6>)

<a id="work-1"></a>

### 문서마당

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B003](<04-macros-and-business.md#b003>) · 범위 | 문서마당 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [N040](<04-macros-and-business.md#n040>) · 작업 | 기관별 공식 양식·공문 업무 흐름 | ◐ 부분 | ◐ 부분 | ☑ 연결 |

<a id="work-2"></a>

### 파일 · 상위 기능 점검

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B004](<04-macros-and-business.md#b004>) · 범위 | 문서 시작 도우미 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-3"></a>

### 입력 · 상위 기능 점검

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B081](<04-macros-and-business.md#b081>) · 범위 | 상용구 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-4"></a>

### 도구 · 상위 기능 점검

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B141](<04-macros-and-business.md#b141>) · 범위 | 메일 머지 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-5"></a>

### 스크립트 매크로

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B142](<04-macros-and-business.md#b142>) · 범위 | 스크립트 매크로 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [N039](<04-macros-and-business.md#n039>) · 작업 | 수동 편집 동작의 매크로 기록·재생 | ◐ 부분 | ◐ 부분 | ☑ 연결 |

<a id="work-6"></a>

### 검색·반복 · 독립 실행 작업

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G087](<04-macros-and-business.md#g087>) · 작업 | 업무별 반복 명령 저장·변수·재실행 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [G088](<04-macros-and-business.md#g088>) · 작업 | 구역·쪽·바탕쪽 반복 recipe 확장 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [G089](<04-macros-and-business.md#g089>) · 작업 | 공문·계획·결과 보고 기본 초안 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [N038](<04-macros-and-business.md#n038>) · 작업 | 반복 작업의 표·개체 명령 확장 | ◐ 부분 | ◐ 부분 | ☑ 연결 |
| [G133](<04-macros-and-business.md#g133>) · 작업 | 변수를 채운 기본 업무 양식 사본 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

## 항목별 완료조건·근거

각 항목은 펼쳐서 읽는다. 상태와 근거는 CSV에서 관리한다.

<details id="b003">
<summary>B003 · 문서마당</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 공문·계획·회의 결과·보고서 4개 자체 기본 양식: 빈 문서, 제목/항목 스타일·표, 단일 undo·양 형식 저장 검사. 한글 문서마당 원본·기관 양식·자동 새 탭·외부 템플릿 갤러리 남음.
- UI 명령: `file:work-template`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [basic-text-browser.json](<../evidence/remaining-editor-2026-10-13/basic-text-browser.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b004">
<summary>B004 · 문서 시작 도우미</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 빈 문서·정확한 recent fingerprint·승인된 로컬 HWP/HWPX 템플릿만 새 문서 owner로 열도록 제한한다.
- 다음 작업: 파일 메뉴의 문서 시작 도우미에서 빈 HWP 또는 번들 업무 보고서 HWPX 사본을 별도 탭으로 연다. Chrome에서 취소와 열린 탭 변경을 거절하고 미저장 HWP·HWPX 원본과 복구본을 확인했다. 새 문서의 별도 저장소 ID, 저장·재열기, 기존 새 탭과 양식 사본을 확인했다. 최근 문서는 기존 메뉴에서 열며 Windows 실파일 22건에서 원본 지문을 확인했다. 기관이 승인한 로컬 HWP·HWPX 양식 목록과 독립 한글 비교가 남았다. 시작 도우미에서 현재 업무의 최근 문서 한 건을 지문과 실제 읽은 바이트가 일치할 때 새 탭으로 연다. 243 엔진을 담은 격리 Windows WebView2로 HWP·HWPX를 열었고 같은 파일의 미저장 탭과 목록 이후 바뀐 파일을 거절했다. 기존 최근 문서 메뉴의 Chrome 회귀도 아홉 건 통과했다. 245 r2 기반 격리 후보에서 최근 HWP·HWPX를 연 뒤 280·330 CSS 픽셀과 DPR 1.5에서 탭을 양방향으로 전환했다. 미저장 원본과 각 탭의 소유자를 유지했고 중복 열기와 바뀐 원본을 거절했다. 공식 246에서도 네 가지 창 폭과 두 형식의 검증 32건을 통과했다.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [document-start-assistant-b004.ts](<../../apps/editor/src/adapters/browser/document-start-assistant-b004.ts>) · [document-start-assistant-b004.test.ts](<../../apps/editor/tests/document-start-assistant-b004.test.ts>) · [document-start-assistant-242.json](<../evidence/parallel-implementation-2026-11-22/document-start-assistant-242.json>) · [document-start-assistant-native-recent-243.json](<../evidence/parallel-implementation-2026-11-22/document-start-assistant-native-recent-243.json>) · [document-start-assistant-narrow-tabs-245.json](<../evidence/parallel-implementation-2026-11-22/document-start-assistant-narrow-tabs-245.json>)
- 원래 기록: `PARTIAL;SAFE_START_ASSISTANT_CONTRACT_PASS_2026_11_09;UI_HOST_WIRING_PENDING;FILE_MENU_DOCUMENT_START_ASSISTANT_242_2026_11_23;DOCUMENT_START_NATIVE_RECENT_FINGERPRINT_243_2026_11_23;NARROW_DOCUMENT_TAB_RETURN_245_2026_11_23;DEFAULT_246_INTEGRATED_2026_11_23`

</details>

<details id="b081">
<summary>B081 · 상용구</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 공통 일반 텍스트 상용구 등록·수정·이름 변경·삭제·본문 삽입·동시 변경/손상 보호·재실행·undo·저장 검사. 서식/필드/변수, 한글 상용구 파일·약어 키·셀/특수 영역 남음.
- UI 명령: `insert:snippets`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [basic-text-browser.json](<../evidence/remaining-editor-2026-10-13/basic-text-browser.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b141">
<summary>B141 · 메일 머지</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. 명시적 로컬 행과 검증된 필드로 독립 문서 사본을 만드는 안전 코어만 구현한다.
- 다음 작업: commit 91af64ca 기준 template revision·fingerprint·필드 스키마와 행/열/값/출력 이름 한도를 검증하고 각 행을 독립 clone에서 치환·재조회·export한 뒤 transactional stage·commit한다. 실제 WASM HWP/HWPX 두 사본 저장·재열기와 원본 바이트 불변·stale/중간 실패 전체 rollback을 4/4로 확인했다. 실제 파일시스템 transactional output port·UI·한글 비교는 미연결이라 부분이다.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [mail-merge-b141.ts](<../../apps/editor/src/modules/document/application/mail-merge-b141.ts>) · [mail-merge-b141.test.ts](<../../apps/editor/tests/mail-merge-b141.test.ts>)
- 원래 기록: `PARTIAL;TRANSACTIONAL_MAIL_MERGE_CORE_PASS_2026_11_09;FILESYSTEM_UI_WIRING_PENDING`

</details>

<details id="b142">
<summary>B142 · 스크립트 매크로</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024의 스크립트 매크로 상위 항목. 일반 본문의 입력·삭제·선택 글자 교체와 정렬의 기록·재생을 연결했다.
- 다음 작업: Chrome의 HWP·HWPX에서 키 입력·삭제, 같은 문단의 선택 교체, 한글 조합 확정, 정렬을 기록했다. JSON 가져오기와 업무 다시 열기, 로컬 Qwen에서 입력값 표식만 보내는 AI 재생, 저장·재열기와 한 번 되돌리기를 확인했다. 여러 문단의 삭제는 기록을 취소한다. 특수 영역·개체·문단 구조, 운영 모델과 독립 한글 비교는 남았다.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [script-macro-b142.ts](<../../apps/editor/src/modules/script-macros/domain/script-macro-b142.ts>) · [script-macro-runtime-b142.ts](<../../apps/editor/src/adapters/rhwp/script-macro-runtime-b142.ts>) · [script-macro-runtime-b142.test.ts](<../../apps/editor/tests/script-macro-runtime-b142.test.ts>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [alignment-macros.ts](<../../apps/editor/src/ui/alignment-macros.ts>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [verify-manual-edit-macro.mjs](<../../apps/editor/scripts/verify-manual-edit-macro.mjs>)
- 원래 기록: `PARTIAL;SCOPED_SAFE_RECORD_REPLAY_CORE_PASS_2026_11_09;SCOPED_CHECKLIST_COMPLETION_2026_11_21`

</details>

<details id="g087">
<summary>G087 · 업무별 반복 명령 저장·변수·재실행</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 현재 지원 본문/새 표·일부 구역 recipe 범위
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [28-continuation-implementation.md](<../28-continuation-implementation.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g088">
<summary>G088 · 구역·쪽·바탕쪽 반복 recipe 확장</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 허용 명령/대상 매핑·버전·실패 원복
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [64-section-repeat-work.md](<../64-section-repeat-work.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g089">
<summary>G089 · 공문·계획·결과 보고 기본 초안</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 입력한 사실 기반 합성 양식; 공식 기관 인증 제외
- 다음 작업: 공문 초안 등 기본 양식의 필수값과 미리보기·일괄 서식을 추가했다. 원본 기관 서식 연동은 기관 파일과 적용 규칙이 필요하다.
- 근거: [28-continuation-implementation.md](<../28-continuation-implementation.md>) · [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>)
- 원래 기록: `SCOPED_IEUM_FOLLOWUP_2026_11_21`

</details>

<details id="n038">
<summary>N038 · 반복 작업의 표·개체 명령 확장</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 기존 평면 표의 셀·서식, 행·열 추가·삭제를 AI 실행 뒤 반복 작업으로 저장한다. 표 직접 선택과 원문·격자·서식 대조, 변수와 한 번 되돌리기를 제공한다.
- 다음 작업: 로컬 Qwen의 본문 글상자 단색 채우기를 반복 작업으로 저장했다. HWP·HWPX의 글상자 내부 굵게·내용과 다른 글상자를 보존하고, 실행 취소와 모델 재호출 없는 재생·저장·재열기를 확인했다. 표 쪽 나눔 변경을 반복 작업으로 저장하고 같은 원문·서식·격자의 표에 직접 적용한다. HWP·HWPX의 취소, 모델 재호출 없는 재생, 한 번 되돌리기 및 저장·재열기를 확인했다. 공식 234 앱에서 로컬 Qwen의 쪽 나눔을 승인하고 둘째 표에 모델 재호출 없이 반복하는 두 형식을 대조했다. 제목 행 수·쪽마다 반복·쪽 나눔을 묶어 저장할 수 있다. 실제 Qwen과 Chrome의 HWP·HWPX에서 모델 재호출 없이 둘째 표에 재생하고, 이미 제목 상태가 달라진 표의 재생은 거절했다. 저장·재열기와 원본 되돌리기를 대조했다. 로컬 Qwen으로 승인한 일반 사각 글상자의 저장 글자 스타일도 반복 작업으로 저장한다. 같은 원문·초기 글자 모양·저장 스타일 정의인 별도 글상자를 직접 선택하고 미리 본다. HWP·HWPX에서 추가 모델 호출 없는 승인과 취소, 한 번 되돌리기, 옆 개체·본문 보존 및 저장·재열기를 확인했다. 그 밖의 일반 개체 명령 확장이 남았다. 239 Chrome의 HWP·HWPX에서 실제 Qwen의 누름틀 사이 문구 늘리기를 등록하고 다른 중첩 표에 재생했다. 필드 값과 초기 서식이 같은 대상을 직접 선택해 확인하고, 추가 모델 호출 없이 취소·원복·저장 재열기를 검증했다. 245 엔진 기반 격리 앱에서 실제 Qwen이 바꾼 중첩 표의 아래 한 줄 캡션을 HWP·HWPX의 반복 작업으로 기록했다. 다른 문서의 같은 원문·서식·배치를 가진 표를 직접 선택해 승인·취소, 모델 재호출 없는 실행, 원복, 저장 재열기를 확인했다. 캡션의 늘리기·줄이기 모두 두 파일 형식에서 검증했다. 공식 246의 HWP·HWPX에서도 실제 Qwen 기록 뒤 늘리기·줄이기 총 4건을 모델 재호출 없이 반복했다. 247 r2의 HWP·HWPX에서 위쪽 한 줄 캡션 늘리기·줄이기를 실제 Qwen으로 기록했다. 같은 원문·서식·간격을 검증한 다른 문서의 표에 모델 재호출 없이 반복했다. 아래쪽 캡션의 기존 저장 형식과 검증 지문을 유지했다. 공식 248에서 HWP·HWPX의 위·아래 한 줄 일반 한글 캡션을 실제 Qwen으로 바꿨다. 변경 전후를 검증한 뒤 승인하고, 원문·서식이 일치하는 다른 문서 표에서 모델 재호출 없이 반복했다. 원래 위치와 원문·조판이 같은 중첩 표를 직접 선택해 위쪽 한 줄 캡션 삭제를 재실행한다. 253 엔진의 HWP·HWPX에서 저장·재열기와 한 번의 되돌리기, 다른 표·보호·겹침·승인 중 원문 변경의 거절을 검사했다. 공식 253 r6 Chrome의 HWP·HWPX에서 모의 응답으로 기록하고, 다른 표는 선택을 막았다. 취소·승인, 추가 모델 호출 없는 재실행, 한 번 되돌리기·다시 실행, 저장·재열기와 Chrome에서 다시 열었을 때의 반복 작업 보존을 확인했다. 중첩 표의 새 아래쪽 캡션을 반복 작업 v9로 기록한다. 다른 HWP·HWPX에서 원문·조판이 일치하는 무캡션 표를 직접 선택해 모델 재호출 없이 실행하고 저장·재열기와 한 번 되돌리기 바이트를 검증했다. r34 실제 메뉴 재실행 검증은 남았다.
- 근거: [64-section-repeat-work.md](<../64-section-repeat-work.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [table-macros.test.ts](<../../apps/editor/tests/table-macros.test.ts>) · [shape-fill-macros.test.ts](<../../apps/editor/tests/shape-fill-macros.test.ts>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [qwen-textbox-macro.json](<../evidence/parallel-implementation-2026-11-22/qwen-textbox-macro.json>) · [table-pagination-repeat.json](<../evidence/parallel-implementation-2026-11-22/table-pagination-repeat.json>) · [qwen-table-pagination-repeat.json](<../evidence/parallel-implementation-2026-11-22/qwen-table-pagination-repeat.json>) · [qwen-table-header-repeat.json](<../evidence/parallel-implementation-2026-11-22/qwen-table-header-repeat.json>) · [qwen-textbox-stored-style-repeat-236.json](<../evidence/parallel-implementation-2026-11-22/qwen-textbox-stored-style-repeat-236.json>) · [qwen-nested-field-gap-repeat-239.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-field-gap-repeat-239.json>) · [qwen-nested-bottom-caption-repeat-245.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-bottom-caption-repeat-245.json>) · [qwen-nested-top-caption-repeat-247-r2.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-top-caption-repeat-247-r2.json>) · [qwen-plain-nested-caption-repeat-248.json](<../evidence/parallel-implementation-2026-11-22/qwen-plain-nested-caption-repeat-248.json>) · [launcher-start-and-caption-removal-replay-253.json](<../evidence/parallel-implementation-2026-11-22/launcher-start-and-caption-removal-replay-253.json>) · [bottom-caption-attachment-repeat-253.json](<../evidence/parallel-implementation-2026-11-22/bottom-caption-attachment-repeat-253.json>)
- 원래 기록: `SCOPED_CHECKLIST_COMPLETION_2026_11_21;PARALLEL_REVIEW_2026_11_22;TABLE_PAGINATION_REPEAT_2026_11_23;TABLE_PAGINATION_REPEAT_REAL_LOCAL_QWEN_2026_11_23;TABLE_HEADER_REPEAT_REAL_LOCAL_QWEN_2026_11_23;REVIEWED_TEXTBOX_STORED_STYLE_REPEAT_2026_11_23;NESTED_FIELD_GAP_V6_REPEAT_QWEN_239_2026_11_23;NESTED_BOTTOM_CAPTION_V7_REPEAT_QWEN_245_2026_11_23;DEFAULT_246_INTEGRATED_2026_11_23;NESTED_TOP_CAPTION_V7_REPEAT_QWEN_247_R2_2026_11_23;PLAIN_TOP_BOTTOM_CAPTION_REPEAT_QWEN_248_2026_11_23;EXACT_NESTED_TOP_CAPTION_REMOVAL_REPLAY_253_2026_11_23;CHROME_EXACT_NESTED_TOP_CAPTION_REMOVAL_REPLAY_253_R6_2026_11_23;BOTTOM_CAPTION_ATTACHMENT_REPEAT_253_R34`

</details>

<details id="n039">
<summary>N039 · 수동 편집 동작의 매크로 기록·재생</summary>

- 종류: 실행 작업 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 일반 본문의 입력·삭제·선택 글자 교체와 다섯 정렬을 기록하고 같은 원문의 재생과 JSON 내보내기, AI 요청을 제공한다.
- 다음 작업: Chrome에서 실제 Ctrl+V·Ctrl+X로 HWP·HWPX의 일반 본문과 표 셀을 편집하고 기록을 재생했다. 로컬 Qwen에는 붙여넣은 실제 값 대신 표식만 전달했다. 구역 마지막 일반 본문 문단 끝에서 선택 없이 붙인 일반 텍스트 두 줄도 기록한다. 실제 Chrome과 로컬 Qwen으로 HWP·HWPX의 재실행·재생·한 번 되돌리기·저장·재열기를 확인했다. 지원 범위를 벗어난 여러 줄 붙여넣기와 다중 문단 잘라내기는 일반 편집 뒤 기록을 취소한다. 가려진 표 셀 기록에도 같은 전용 모델 요청을 적용해 실제 로컬 Qwen의 HWP·HWPX 표 셀 두 건과 전체 Chrome 8건을 통과했다. 원문과 값은 자리표식으로 전달했고, 기록과 다른 명령의 거절·저장·재열기·되돌리기를 대조했다. 그 외 복합 편집 기록과 운영 모델 검증이 남았다. 마지막 문단 바로 앞의 일반 본문 끝에서 선택 없이 붙인 두 줄을 기록했다. 실제 Chrome의 HWP·HWPX에서 새로고침 후 재생, 아래 문단의 본문과 서식, 한 번 되돌리기, 저장·재열기를 확인했다. 아래 문단의 서식이 바뀐 대상은 재생 전에 거절했다. HWP의 이 기록을 실제 로컬 Qwen에 전송했다. 원문과 입력값을 보내지 않았고 모델이 자리표식으로 된 두 명령을 그대로 돌려줬다. 검증된 응답을 적용하기 전 문서와 원본을 유지했고, 한 번 되돌리기와 다시 실행 및 저장·재열기를 확인했다. 두 줄 편집 기록의 검증된 작업과 자리표식에 맞춰 실제 로컬 Qwen의 JSON 응답을 제한했다. 기본 241에서 HWP·HWPX 각 한 번의 호출로 정확한 두 작업을 반환했고, 원본 보존과 되돌리기·다시 실행·저장·재열기를 대조했다. 문서 마지막 구역의 마지막 일반 본문 문단 끝에서 선택 없이 붙인 세 줄을 기록한다. 243의 HWP·HWPX에서 새로고침 후 재생·되돌리기·다시 실행·저장과 실제 Qwen의 자리표식 응답을 대조했다. 별도로 일반 본문 한 문단 안의 정·역방향 선택을 실제 Ctrl+V로 바꾼 뒤 한 번의 실행 취소로 원래 글자를 복원했다. 두 형식에서 오류 주입 시 문서와 선택을 보존했다. 같은 쪽의 이어진 일반 본문 문단 두 개를 선택해 Ctrl+V로 바꾼 뒤, HWP·HWPX의 정·역방향에서 한 번의 실행 취소로 두 문단 경계와 원래 글자를 복원했다. 다시 실행, 저장·재열기와 주변 서식을 대조했고 오류 주입에서 문서와 선택을 유지했다. 격리 247의 한 쪽 일반 본문에서 이어진 세 문단을 선택해 Ctrl+V로 바꿨다. HWP·HWPX 정·역방향에서 한 번의 실행 취소로 원래 경계·텍스트·서식을 복원했고 저장·재열기와 오류 보호를 확인했다. 두 문단과 가운데 표가 있는 기존 선택을 대조했다. 공식 247 r2에서도 세 문단·가운데 표·두 문단의 Chrome 검증 14건을 통과했다. 한 쪽·한 구역에서 제어가 없는 연속 본문 문단을 붙여넣기 전에 실제 문단 수와 범위를 검사한다. 격리 Chrome의 HWP·HWPX에서 4문단과 8문단의 정·역방향, 한 번 되돌리기, 저장·재열기와 실패 복원을 확인했다. 공식 248에서 4문단·8문단과 가운데 표를 포함해 실제 클립보드 14건을 재검증했다. 같은 쪽의 인접 일반 본문 두 문단을 선택해 두 줄을 붙일 때, 원문·실제 저장 서식과 두 저장 사본이 일치하면 기록한다. 격리 Chrome의 HWP·HWPX에서 재생·원복·재열기를 확인했고 실제 Qwen에는 고정 주소와 범위·입력값의 자리표식만 전달했다. 저장 사본이 다르면 일반 붙여넣기의 실행 취소를 유지하고 기록을 취소했다. 공식 249 기본 앱에서 두 문서 형식의 매크로와 실제 Qwen 응답을 재검증했다. 한 일반 본문 문단의 기존 탭 양쪽 입력·삭제를 수동으로 재생한다. HWP·HWPX 네 경우에서 탭과 서식, 한 번 되돌리기와 저장·재열기를 유지했다.
- 상위 항목: [B142](<04-macros-and-business.md#b142>) 스크립트 매크로
- 근거: [28-continuation-implementation.md](<../28-continuation-implementation.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [alignment-macros.ts](<../../apps/editor/src/ui/alignment-macros.ts>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [verify-manual-edit-macro.mjs](<../../apps/editor/scripts/verify-manual-edit-macro.mjs>) · [qwen-manual-macros.json](<../evidence/parallel-implementation-2026-11-22/qwen-manual-macros.json>) · [qwen-manual-paste.json](<../evidence/parallel-implementation-2026-11-22/qwen-manual-paste.json>) · [manual-cut.json](<../evidence/parallel-implementation-2026-11-22/manual-cut.json>) · [manual-two-line-paste-236.json](<../evidence/parallel-implementation-2026-11-22/manual-two-line-paste-236.json>) · [manual-cell-recorded-edit-qwen-236.json](<../evidence/parallel-implementation-2026-11-22/manual-cell-recorded-edit-qwen-236.json>) · [manual-middle-two-line-paste-239.json](<../evidence/parallel-implementation-2026-11-22/manual-middle-two-line-paste-239.json>) · [qwen-masked-body-paste-json-241.json](<../evidence/parallel-implementation-2026-11-22/qwen-masked-body-paste-json-241.json>) · [three-line-recording-and-selected-paste-undo-243.json](<../evidence/parallel-implementation-2026-11-22/three-line-recording-and-selected-paste-undo-243.json>) · [adjacent-body-selection-paste-undo-245.json](<../evidence/parallel-implementation-2026-11-22/adjacent-body-selection-paste-undo-245.json>) · [three-paragraph-selection-paste-undo-247.json](<../evidence/parallel-implementation-2026-11-22/three-paragraph-selection-paste-undo-247.json>) · [contiguous-body-selection-paste-undo-248.json](<../evidence/parallel-implementation-2026-11-22/contiguous-body-selection-paste-undo-248.json>) · [adjacent-body-selection-macro-qwen-249.json](<../evidence/parallel-implementation-2026-11-22/adjacent-body-selection-macro-qwen-249.json>) · [manual-replay-preserved-body-tabs-253.json](<../evidence/parallel-implementation-2026-11-22/manual-replay-preserved-body-tabs-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;SCOPED_CHECKLIST_COMPLETION_2026_11_21;PARALLEL_REVIEW_2026_11_22;CONTINUED_2026_11_22;TWO_LINE_BODY_PASTE_MACRO_QWEN_2026_11_23;MASKED_CELL_MACRO_COMPACT_QWEN_2026_11_23;TRUSTED_TWO_LINE_MIDDLE_PASTE_239_2026_11_23;ACTUAL_QWEN_MASKED_MIDDLE_PASTE_239_2026_11_23;QWEN_EXACT_MARKED_PASTE_JSON_241_2026_11_23;THREE_LINES_AND_SELECTION_UNDO_243_2026_11_23;ADJACENT_BODY_SELECTION_PASTE_UNDO_245_2026_11_23;THREE_PLAIN_BODY_PARAGRAPH_SELECTION_PASTE_247_2026_11_23;DEFAULT_247_R2_INTEGRATED_2026_11_23;CONTIGUOUS_BODY_SELECTION_PASTE_248_2026_11_23;CONTIGUOUS_BODY_SELECTION_PASTE_OFFICIAL_248_2026_11_23;ADJACENT_SELECTION_PASTE_MACRO_QWEN_CANDIDATE_249_2026_11_23;ADJACENT_SELECTION_PASTE_MACRO_QWEN_OFFICIAL_249_2026_11_23;LOCAL_MANUAL_REPLAY_PRESERVES_EXISTING_BODY_TABS_253_2026_11_23`

</details>

<details id="n040">
<summary>N040 · 기관별 공식 양식·공문 업무 흐름</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 초안/결재/붙임/보존·기관 사실 입력·문서 유출 방지
- 다음 작업: 실제 로컬 Qwen으로 만든 검토 문장을 같은 HWP·HWPX 양식의 혼합 서식 병합 셀과 확인 가능한 단일 문단 머리말·홀수 꼬리말에 채웠다. 짝수 꼬리말과 원본을 보존하고 사본과 검토 ZIP을 Chrome에서 재열었다. 혼합 서식 한 문단에서 표시가 양쪽에 같은 글자 모양이 있는 구간 안에 있을 때 입력한다. 로컬 Qwen과 Chrome에서 HWP·HWPX의 기본 머리말 수동값과 홀수 꼬리말 AI 값을 저장·재열어 전체 서식, 짝수 꼬리말과 원본을 확인했다. 서식 경계를 넘는 표시는 모델 호출 전에 거절했다. 혼합 서식 한 문단에 표시한 복수 항목을 채운다. 실제 Qwen과 Chrome의 HWP·HWPX에서 같은 모양과 서로 다른 모양의 두 항목, 반복 수동값, 초안 값, 원본과 짝수 꼬리말을 저장·재열기 뒤 대조했다. 다문단·복합 개체, 기관 전자결재와 공식 보존소 검증이 남았다. 237 엔진의 HWP·HWPX 양식에서 두 문단짜리 머리말·홀수 꼬리말의 표시를 채웠다. 실제 Qwen에는 안내 항목과 작성 메모만 보냈다. Chrome에서 서식·쪽 적용 범위·짝수 꼬리말·원본을 별도 사본 저장 뒤 대조했다. 숨은 필드가 있으면 모델 요청 전에 거절했다. 복합 양식과 독립 한글 비교가 남았다. 244로 세 문단짜리 머리말과 홀수 꼬리말을 HWP·HWPX에서 채웠다. 세 번째 문단까지 서식과 쪽 적용 범위를 확인했고 실제 Qwen에는 안내 항목과 작성 메모를 전달했다. 숨은 필드·표시를 가로지르는 서식·네 문단 원본은 모델 호출 전에 거절했다. 공식 249의 HWP·HWPX에서 네 문단의 머리말·홀수 꼬리말을 채웠다. 현재 쪽의 실제 표시 범위를 원본·사본·재열기에서 검증했다. 보이는 영역이 모자라거나 입력 뒤 글자가 잘리는 경우와 숨은 필드를 거절했다. 실제 Qwen에는 초안 항목과 작성 메모만 전달했다. 합성 HWP·HWPX의 검토 ZIP 보관 취소가 다른 작성자의 같은 이름 빈 파일을 지우지 않도록 했다. 정상 보관의 원본·붙임·잔존 조건과 취소 시 파일 보호를 모의 폴더에서 대조했다.
- 상위 항목: [B003](<04-macros-and-business.md#b003>) 문서마당
- 근거: [28-continuation-implementation.md](<../28-continuation-implementation.md>) · [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>) · [manifest.json](<../evidence/ieum-followup-2026-11-21/manifest.json>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [institution-template-copy.test.ts](<../../apps/editor/tests/institution-template-copy.test.ts>) · [institution-review-bundle.test.ts](<../../apps/editor/tests/institution-review-bundle.test.ts>) · [qwen-institution-form.json](<../evidence/parallel-implementation-2026-11-22/qwen-institution-form.json>) · [qwen-institution-mixed-hwp.json](<../evidence/parallel-implementation-2026-11-22/qwen-institution-mixed-hwp.json>) · [qwen-institution-mixed-hwpx.json](<../evidence/parallel-implementation-2026-11-22/qwen-institution-mixed-hwpx.json>) · [qwen-institution-mixed-header-footer.json](<../evidence/parallel-implementation-2026-11-22/qwen-institution-mixed-header-footer.json>) · [qwen-institution-multiple-mixed-markers-236.json](<../evidence/parallel-implementation-2026-11-22/qwen-institution-multiple-mixed-markers-236.json>) · [qwen-institution-two-paragraph-stories-237.json](<../evidence/parallel-implementation-2026-11-22/qwen-institution-two-paragraph-stories-237.json>) · [qwen-institution-three-paragraph-stories-244.json](<../evidence/parallel-implementation-2026-11-22/qwen-institution-three-paragraph-stories-244.json>) · [qwen-institution-four-paragraph-stories-249.json](<../evidence/parallel-implementation-2026-11-22/qwen-institution-four-paragraph-stories-249.json>) · [layout-query-and-review-archive-race-253.json](<../evidence/parallel-implementation-2026-11-22/layout-query-and-review-archive-race-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;SCOPED_IEUM_FOLLOWUP_2026_11_21;SCOPED_CHECKLIST_COMPLETION_2026_11_21;PARALLEL_REVIEW_2026_11_22;CONTINUED_2026_11_22;MIXED_INSTITUTION_HEADER_AND_FOOTER_REAL_QWEN_2026_11_23;MULTIPLE_MIXED_HEADER_FOOTER_MARKERS_2026_11_23;TWO_PARAGRAPH_FORM_STORIES_QWEN_237_2026_11_23;REAL_QWEN_THREE_PARAGRAPH_FORM_STORIES_244_2026_11_23;INSTITUTION_VISIBLE_FOUR_PARAGRAPH_STORIES_249_2026_11_23;ARCHIVE_CANCEL_PRESERVES_CONCURRENT_EMPTY_ENTRY_253_2026_11_23`

</details>

<details id="g133">
<summary>G133 · 변수를 채운 기본 업무 양식 사본</summary>

- 종류: 실행 작업 · 우선순위: P2.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 양식별 필수값과 미리보기, 확인된 HWPX 새 탭과 반복 실행, 기존 문서와 기본 정의 보존.
- 다음 작업: 기관 서식 파일과 한글에서의 서식 대조는 남았다.
- 근거: [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>)
- 원래 기록: `SCOPED_IEUM_FOLLOWUP_2026_11_21`

</details>

## 함께 보는 기능

- [AI 연결·Agent 실행](<02-agent-and-models.md>)
- [참고 자료·검색·RAG](<03-references-and-rag.md>)
- [본문 편집·입력·선택·찾기](<06-editing-and-selection.md>)

이 파일은 자동 생성한다. 상태는 [CSV](<../jueony-work-checklist.csv>)에서, 기능 배치는 [분류 원본](<../checklist-features.json>)에서 수정한다.
