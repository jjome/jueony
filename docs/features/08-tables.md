# 표·셀·크기·계산

[← 종합 진행 현황](<../jueony-progress.md>) · [전체 검색](<../jueony-work-checklist.html>) · [완료 규칙](<../97-master-work-checklist.md>)

표 생성·변환·제목 반복·여백·크기·병합·분할·행열·중첩과 계산.

## 진행 요약

실행 작업 **43개**, 상위 범위 **24개**. CSV의 기록을 기능별로 표시한 문서다.

| 구분 | 실행 작업 | 상위 범위 |
| :--- | :---: | :---: |
| 구현 | 완료 38/43 · 부분 5 | 완료 0/24 · 부분 24 |
| 검증 | 완료 3/43 · 부분 40 | 완료 0/24 · 부분 17 · 미검증 7 |
| Agent 연결 | 연결 32/35 · 부분 3 · 해당 없음 8 | 연결 0/24 · 부분 9 · 미연결 15 |

☑ 완료/연결 · ◐ 부분 · ☐ 대기 · ? 재점검 · — 해당 없음. 검증 완료에는 필요한 한글 직접 비교도 포함한다. 구현 완료만으로 세 축 완료가 되지 않는다.

상위 범위는 세 축 완료 **0/24개**다. 세부 작업 완료 수와 분리해서 읽는다.

## 먼저 할 일

- **구현** [N004](<08-tables.md#n004>) **기존 병합 원본의 후속 Agent 셀 편집** — 기존 혼합 그림·필드 병합 셀의 네이티브 저장·재열기와 재조판을 검증했다. HWP·HWPX에서 두 같은 이름 누름틀이 있는 중첩 세로 병합 셀의 뒤쪽 일반 문구를 실제 로컬 Qwen으로 편집했다. 필드 값과 경계 글자 변경을 거절했고, 이웃 셀과 다음 문단 보존, 저장·재열기와 되돌리기를 확인했다. 두 누름틀 앞의 일반 문구도 첫 필드의 바로 앞 글자를 보존하며 같은 길이의 한 서식 구간으로 바꾼다. 실제 로컬 Qwen의 HWP·HWPX 앞·뒤 문구 편집, 되돌리기와 재열기를 확인했다. 같은 이름과 값을 가진 두 필드 사이도 양쪽 경계 글자를 보존하고 동일 문자 수·UTF-16 길이의 한 서식 구간이면 바꾼다. 실제 로컬 Qwen으로 HWP·HWPX 두 건에서 필드 주소·값·서식, 이웃 셀, 되돌리기와 저장·재열기를 확인했다. 두 누름틀의 값과 길이가 서로 달라도 같은 이름의 누름틀 사이 문구를 같은 길이로 교체한다. 공식 236에서 두 형식의 독립 저장 8건과 실제 Qwen 2건으로 필드 제어 기록과 값, 주소 및 서식을 대조했다. 교체 문구 길이 변경·다른 필드 배치·복합 개체와 독립 한글 비교가 남았다. 같은 서식 구간의 일반 문구를 늘리거나 줄이는 HWP·HWPX 네 건을 실제 Qwen과 Chrome에서 검증했다. 승인·취소, 한 번 되돌리기·다시 실행과 재열기를 확인했다. 뒤 누름틀의 위치만 예상한 만큼 움직였고 저장 값·식별자·경계와 주변 원문이 보존됐다. 실제 요청 여덟 건에서 누름틀 값은 전달하지 않았다. 격리 252에서 이름과 값 길이가 다른 두 누름틀 사이의 같은 길이 한 서식 문구 교체를 모의 채팅으로 검증했다. HWP·HWPX의 승인·취소, 이웃·필드·조판 보존, 원복·저장·재열기를 확인했다. 실제 모델 호출은 이 검증에 포함하지 않았다. 격리 253의 HWP·HWPX에서 실제 Qwen으로 이름이 다른 두 누름틀 사이의 같은 길이 문구를 편집했다. 고정 표식과 교체 문구만 모델에 보내고 잘못된 주소·길이 변경은 호출 전에 차단했다. 승인·취소, 필드·조판 보존과 되돌리기·저장·재열기를 확인했다. 공식 253 r2에서 다른 이름 누름틀 사이의 실제 편집 네 건을 재검증했다. 모델에 보낸 내용은 격리 검증과 바이트가 같았으며 두 형식의 저장·재열기와 잘못된 요청 차단을 대조했다. 한 쪽 일반 병합 셀의 읽기 전용 수평 탭 문단 옆 일반 문단을 Agent에서 수정한다. 두 형식의 탭 배치와 원문·서식·이웃 셀 보존 및 실행 취소·다시 실행과 저장·재열기를 확인했다. 탭 위치가 움직이는 변경은 원복했다. 한 쪽 병합 셀의 기본 십진 번호 문단 옆에 있는 같은 셀의 일반 문단을 Agent로 수정한다. HWP·HWPX에서 번호와 원문의 배치, 저장 정의, 원복·재열기를 대조했다. 번호가 움직이는 수정과 별개 셀의 일반 문단으로 편집 근거를 대신하는 경우를 거절했다. 사본에도 화면 글꼴 측정을 적용해 공식 r29 Chrome의 두 형식에서 번호 문단 옆 편집 4건과 별개 셀 거절 2건을 확인했다. 저장·재열기와 원복이 통과했다. 기존 탭 문단의 측정 차이는 별도 확인 중이다. 동일한 열린 문서·병합 셀·원문 지문을 확인한 탭 문단 옆 편집에 화면 글꼴 측정을 연결했다. 합성 HWP·HWPX 격리 Chrome에서 번호·다른 셀 대조를 포함한 10건을 확인했다. 공식 r30 Chrome에서 HWP·HWPX 탭 편집 두 건, 번호·한글 대조와 다른 셀·탭 없는 이모지 거절 등 10건을 확인했다. 저장바이트는 격리 후보와 같았다. 공식 r31 Chrome의 합성 HWP·HWPX 14건에서 탭 없는 이모지 문단 두 건의 같은 길이 교체와 실행 취소·다시 실행·저장 재열기를 확인했다. 탭·번호·일반 한글 저장 6건은 기존과 같은 바이트였고 다른 병합 행이나 길이 변경 6건은 원본을 보존하며 거절했다. 엔진 14건은 비대상 글줄 이동 시 원복을 확인했다. Chrome은 모의 응답을 사용했다.
- **구현** [N005](<08-tables.md#n005>) **임의 N×M 셀 분할 Agent** — Chrome에서 HWP·HWPX의 임의 셀 분할 55건을 검증했다. 중첩 표, 캡션, 분리된 누름틀 두 개, 여러 쪽에 이어지는 셀 및 서식 있는 문단 분배의 적용·저장·재열기·되돌리기를 확인했다. 보호·겹침 필드와 복합 개체, 독립 한글 비교가 남았다. 참조 자료 한 건으로 지정한 한 쪽 평면 표의 단일 셀을 실제 Qwen으로 2행 × 3열로 분할했다. 기본 Chrome HWP·HWPX에서 승인·취소, 이웃 셀의 값과 서식, 한 번 되돌리기, 저장·재열기를 확인했다. 보호된 대상은 모델 호출 전에 거절했고 여러 표와 병합 표는 기존 분할 경로로 처리했다. HWPX 문서 한 쪽에 일반 본문 표가 두 개 있을 때에도 지정한 셀과 선택한 자료만 실제 Qwen에 전달한다. 둘째 표의 2행 2열을 2행 × 3열로 나눈 뒤 첫째 표의 값·서식·배치를 대조했다. 승인·취소와 한 번 되돌리기, 저장·재열기를 확인했다. 보호된 대상은 모델 호출 전 차단했다. 기존 경로는 45,327토큰에서 오류가 났고 지정 요청은 호출마다 204토큰이었다. 여러 쪽 표는 남았다. 한 쪽에 일반 HWP5 표가 두 개 있을 때 둘째 표의 지정 셀을 분할한다. 격리 246과 실제 Qwen에서 취소·승인, 한 번 원복·다시 실행, 저장 재열기를 확인했다. 첫째 표, 보호된 셀, 뒤 본문 배치가 달라지는 경우와 승인 대기 중 문서 변경을 거절했다. 공식 247에서도 실제 Qwen 분할의 승인·취소와 안전 거절, 저장 재열기를 재확인했다. 한 쪽의 마지막 일반 표 셀을 분할할 때 다른 표 전체와 주변 본문의 표시 위치를 비교한다. 셋째 표를 대상으로 격리 HWP·HWPX의 실제 Qwen에서 2행 × 3열 분할, 승인·취소와 되돌리기·저장 재열기를 확인했다. 보호·복수 자료는 모델 호출 전에, 본문 배치가 밀리거나 모델이 다른 표를 지정한 경우는 승인 전에 거절했다. 공식 251의 HWP·HWPX에서 실제 Qwen의 마지막 표 셀 분할 및 거절을 재검증했다. 공식 251 r3에서 두 쪽으로 나뉜 평면 표의 둘째 쪽에 온전히 들어가는 일반 셀을 실제 Qwen으로 분할했다. HWP·HWPX의 승인·취소, 두 쪽 표의 위치와 이웃 글줄·본문, 되돌리기·저장·재열기를 확인했다. 보호·행 단위·쪽 경계에 걸친 셀은 모델 호출에 포함되지 않았고 배치 이동과 다른 표 응답은 승인 전에 거절했다. 기존 한 쪽과 셋째 표 요청의 전송 바이트도 유지됐다. 두 쪽 경계를 가로지르는 한 문단 셀은 표시된 각 줄이 명시 줄바꿈과 일치할 때 가로 1행 × 3열 분할을 연결했다. HWP·HWPX의 Chrome 모의 검증 14건에서 두 쪽의 줄·이웃 셀·주변 본문을 저장·재열기까지 확인했다. 세로 분할·세 쪽·보호·잘못된 대상을 차단했고 승인 전 조판에서 자동 줄바꿈이 생기는 경우를 거절했다. 이 범위의 실제 로컬 Qwen 검증은 아직 실행하지 않았다. 공식 253의 HWP·HWPX에서도 고정 응답으로 같은 14건을 통과했고 저장본은 격리 검증과 일치했다. 한 쪽 2×2 병합 셀의 저장된 두 문단을 분배할 때 첫 문단의 줄바꿈을 유지한다. HWP·HWPX에서 저장 문단 경계와 이웃 배치·서식, 보호·원복·재열기를 대조했다. 분할 사전검사·저장 재열기에 같은 화면 글꼴 측정값을 적용했다. 공식 r29 Chrome에서 HWP·HWPX 승인·취소 4건과 한 번 원복·다시 실행·저장·재열기를 확인했고 격리 후보와 저장 바이트가 같았다.
- **구현** [N006](<08-tables.md#n006>) **중첩 표 Agent 조회·경로·편집** — Chrome에서 실제 로컬 Qwen이 조회한 중첩 표의 캡션을 두 서식 구간과 이모지를 포함한 문구로 교체했다. HWP·HWPX의 저장·재열기 및 되돌리기·다시 실행에서 캡션 서식과 배치, 이웃 캡션·셀을 확인했다. 다른 방향의 캡션 생성·삭제, 임의 길이와 복합 필드·개체, 독립 한글 비교가 남았다. 위쪽 한 서식 캡션에서 기존 이모지를 유지하며 문구 길이를 바꿨다. 실제 Qwen과 Chrome의 HWP·HWPX 네 건에서 표 너비 안 한 줄, 승인·취소, 원복, 이웃과 저장·재열기를 확인했다. 공개 파일 두 건의 복합 캡션은 원본이 보존됐다. 한 쪽의 아래쪽 단일 서식 캡션도 기존 이모지를 유지하며 길이를 바꿀 수 있다. 242 기본 앱의 실제 Qwen과 Chrome에서 HWP·HWPX의 늘리기와 줄이기 네 건을 검증했다. 표 셀 경계와 다른 글줄을 대조했고 폭이 넘치는 변경은 승인 전에 거절했다. 243의 문맥 메뉴와 실제 Qwen에서 캡션 없는 중첩 표에 아래 캡션 한 줄을 추가했다. HWP·HWPX의 승인·취소, 원복, 주변 글줄·개체와 형제 캡션 및 저장·재열기를 대조했다. 보호·기존 캡션·실제 겹침과 바뀐 모델 응답을 거절했다. 승인 대기 중 수정된 문서와 원본도 보존했다. 같은 쪽의 단순 중첩 표 위쪽에 한 줄 캡션을 붙인다. 격리 Chrome의 HWP·HWPX에서 문맥 메뉴와 실제 Qwen으로 승인·취소와 되돌리기·저장 재열기를 확인했다. 대상 표는 저장 간격만큼 내려가고 부모 셀·본문·형제는 유지됐다. 표가 넘치거나 캡션 또는 이동한 표가 이웃 개체와 겹치면 거절했다. 공식 251에서 위쪽 추가와 기존 아래쪽 추가를 실제 Chrome과 Qwen으로 다시 확인했다. 격리 252의 HWP·HWPX에서 중첩 표 위쪽 캡션을 문맥 메뉴로 삭제했다. 대상 표만 캡션 높이와 간격만큼 올라갔고, 주변 개체와 본문·형제 캡션은 유지됐다. 다른 소유자로 이동하거나 보호된 표 또는 올라간 표가 개체와 겹치는 경우는 거절했다. 공식 252 Chrome에서 위쪽 캡션의 문맥 메뉴 삭제와 원복·저장·재열기 및 보호 등 거절 8건을 재검증했다. 공식 252 HWP·HWPX의 위쪽 캡션 삭제에서 실제 Qwen 승인·취소와 표 위치·원복·저장 재열기를 확인했다. 모델에 보낸 캡션 문구와 표 주소는 고정 표식으로 바꿨고, 다른 소유자와 변조된 응답은 적용 전에 차단했다. 253 HWP·HWPX에서 중첩 주소 확인이 끝난 경우에만 반복 작업 지문을 제공한다. 1,000셀에서 주소·지문 다섯 개씩, 1,001셀에서 둘 다 0개와 원본 바이트를 대조했다.

## 기능별 작업표

관련된 상위 기능과 실행 작업을 함께 묶었다. 각 표는 최대 8개 항목이며, 완료된 항목도 같은 표에 유지한다. ID를 누르면 아래의 완료조건·근거로 이동한다. **범위** 행은 상위 점검, **작업** 행은 실행 작업으로 중복 집계하지 않는다.

- [표 만들기](<#work-1>)
- [입력 · 상위 기능 점검](<#work-2>)
- [표 자동 채우기](<#work-3>)
- [셀 속성](<#work-4>)
- [표 · 상위 기능 점검](<#work-5>)
- [표 나누기](<#work-6>)
- [표 붙이기](<#work-7>)
- [행·열 추가](<#work-8>)
- [행·열 삭제](<#work-9>)
- [셀 분할](<#work-10>)
- [셀 병합](<#work-11>)
- [계산식](<#work-12>)
- [단축키 · 상위 기능 점검](<#work-13>)
- [표·쪽·개체 · 독립 실행 작업 (1)](<#work-14>)
- [표·쪽·개체 · 독립 실행 작업 (2)](<#work-15>)

<a id="work-1"></a>

### 표 만들기

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B067](<08-tables.md#b067>) · 범위 | 표 만들기 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A031](<08-tables.md#a031>) · 작업 | 새 단순 표 생성 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-2"></a>

### 입력 · 상위 기능 점검

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B068](<08-tables.md#b068>) · 범위 | 표 그리기·지우개 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B069](<08-tables.md#b069>) · 범위 | 문자열-표 변환 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-3"></a>

### 표 자동 채우기

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B084](<08-tables.md#b084>) · 범위 | 표 자동 채우기 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [N010](<08-tables.md#n010>) · 작업 | 날짜·수식 자동 채우기 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G121](<08-tables.md#g121>) · 작업 | 날짜 자동 채우기의 실행 거절·실패 보존 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-4"></a>

### 셀 속성

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B153](<08-tables.md#b153>) · 범위 | 셀 속성 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A006](<08-tables.md#a006>) · 작업 | 연속 제목 행 지정·반복 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A007](<08-tables.md#a007>) · 작업 | 표 쪽 나눔 none/cell/row | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A032](<08-tables.md#a032>) · 작업 | 단순 셀 원문 검사·교체 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A033](<08-tables.md#a033>) · 작업 | 단순 셀 서식·안 여백·열 너비·행 높이 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [N006](<08-tables.md#n006>) · 작업 | 중첩 표 Agent 조회·경로·편집 | ◐ 부분 | ◐ 부분 | ☑ 연결 |
| [G095](<08-tables.md#g095>) · 작업 | 속성창 변경값만 적용해 원본 정밀도 유지 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G123](<08-tables.md#g123>) · 작업 | 표·셀 크기 대화상자의 오래된 대상 거절 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-5"></a>

### 표 · 상위 기능 점검

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B154](<08-tables.md#b154>) · 범위 | 각 셀 테두리·배경 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B155](<08-tables.md#b155>) · 범위 | 여러 셀 테두리·배경 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B162](<08-tables.md#b162>) · 범위 | 높이·너비 균등 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [B163](<08-tables.md#b163>) · 범위 | 표마당 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B164](<08-tables.md#b164>) · 범위 | 표 뒤집기 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B165](<08-tables.md#b165>) · 범위 | 블록 계산 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B166](<08-tables.md#b166>) · 범위 | 쉬운 계산식 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B168](<08-tables.md#b168>) · 범위 | 자릿점 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |

<a id="work-6"></a>

### 표 나누기

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B156](<08-tables.md#b156>) · 범위 | 표 나누기 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A048](<08-tables.md#a048>) · 작업 | 표 내부 행 경계 나누기 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [N008](<08-tables.md#n008>) · 작업 | 표 나누기·붙이기 Agent | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-7"></a>

### 표 붙이기

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B157](<08-tables.md#b157>) · 범위 | 표 붙이기 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A049](<08-tables.md#a049>) · 작업 | 조회된 호환 다음 표 붙이기 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-8"></a>

### 행·열 추가

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B158](<08-tables.md#b158>) · 범위 | 행·열 추가 | ◐ 부분 | ☐ 미검증 | ◐ 부분 |
| [A035](<08-tables.md#a035>) · 작업 | 단순 표 행 추가 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A036](<08-tables.md#a036>) · 작업 | 단순 표 열 추가 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [N007](<08-tables.md#n007>) · 작업 | 병합 포함 행/열 추가·삭제 Agent | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [G098](<08-tables.md#g098>) · 작업 | 병합 행 경계 추가·삭제 시 검증된 셀 높이 동기화 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-9"></a>

### 행·열 삭제

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B159](<08-tables.md#b159>) · 범위 | 행·열 삭제 | ◐ 부분 | ☐ 미검증 | ◐ 부분 |
| [A037](<08-tables.md#a037>) · 작업 | 단순 표 행 삭제 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A038](<08-tables.md#a038>) · 작업 | 단순 표 열 삭제 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-10"></a>

### 셀 분할

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B160](<08-tables.md#b160>) · 범위 | 셀 분할 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A047](<08-tables.md#a047>) · 작업 | 기본 병합 셀 증거 격자 분할 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [N003](<08-tables.md#n003>) · 작업 | 병합 셀 기본 분할의 Agent 계약·실행 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [N005](<08-tables.md#n005>) · 작업 | 임의 N×M 셀 분할 Agent | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A051](<08-tables.md#a051>) · 작업 | 비병합 셀의 지정 행·열 분할 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-11"></a>

### 셀 병합

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B161](<08-tables.md#b161>) · 범위 | 셀 병합 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A005](<08-tables.md#a005>) · 작업 | 사각형 셀 병합 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [N004](<08-tables.md#n004>) · 작업 | 기존 병합 원본의 후속 Agent 셀 편집 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A050](<08-tables.md#a050>) · 작업 | 병합 주 셀의 지정 문단 교체 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-12"></a>

### 계산식

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B167](<08-tables.md#b167>) · 범위 | 계산식 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [N009](<08-tables.md#n009>) · 작업 | 표 계산식 Agent 편집·갱신 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G122](<08-tables.md#g122>) · 작업 | 표 계산 결과 자릿수·실제 셀 주소·원자적 적용 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-13"></a>

### 단축키 · 상위 기능 점검

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B169](<08-tables.md#b169>) · 범위 | 첫 셀·셀 블록 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B171](<08-tables.md#b171>) · 범위 | 칸 전체 블록 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B172](<08-tables.md#b172>) · 범위 | 줄 전체 블록 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B173](<08-tables.md#b173>) · 범위 | 셀 이동·표 안 탭 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |

<a id="work-14"></a>

### 표·쪽·개체 · 독립 실행 작업 (1)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G040](<08-tables.md#g040>) · 작업 | 단순 문자열→표·표→문자열 변환 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G041](<08-tables.md#g041>) · 작업 | 정수 자동 채우기 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G042](<08-tables.md#g042>) · 작업 | 셀 높이/너비 수동 균등 경로 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G043](<08-tables.md#g043>) · 작업 | 연속 여러 제목 행과 반복 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G044](<08-tables.md#g044>) · 작업 | 표·셀 보호 상태의 Native 재확인 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [G045](<08-tables.md#g045>) · 작업 | HWPX 셀 안 여백 네 방향·기본값 복귀 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G046](<08-tables.md#g046>) · 작업 | 표 기본 안 여백 변경 뒤 재배치 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G047](<08-tables.md#g047>) · 작업 | HWPX 열 너비 같게·정수 나머지 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-15"></a>

### 표·쪽·개체 · 독립 실행 작업 (2)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G048](<08-tables.md#g048>) · 작업 | HWPX 열 너비 mm 직접 지정 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G049](<08-tables.md#g049>) · 작업 | HWPX 행 높이 같게·정수 나머지 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G050](<08-tables.md#g050>) · 작업 | HWPX 행 높이 mm 직접 지정 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G051](<08-tables.md#g051>) · 작업 | HWPX 한 쪽 평면 표 사각형 병합 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [G052](<08-tables.md#g052>) · 작업 | 병합 중 다른 표의 같은 길이 텍스트 오염 거절 | ☑ 완료 | ☑ 완료 | ☑ 연결 |
| [G125](<08-tables.md#g125>) · 작업 | 쪽 배치와 표 셀 넘침 검사 | ◐ 부분 | ◐ 부분 | ☑ 연결 |
| [G132](<08-tables.md#g132>) · 작업 | 중첩 표의 단일 행 셀 병합과 분할 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

## 항목별 완료조건·근거

각 항목은 펼쳐서 읽는다. 상태와 근거는 CSV에서 관리한다.

<details id="b067">
<summary>B067 · 표 만들기</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 8×10 격자·1~256 키 입력·4096칸 상한과 비어 있지 않은 최상위 본문 문단의 중간/끝 삽입을 단일 snapshot으로 구현하고 앞뒤 텍스트·글자 서식·HWP/HWPX 재열기를 검증함. 실제 Studio table:create 경로·글 있는 문단 offset 0·다구역·고급 크기 옵션은 남음.
- UI 명령: `table:create`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [table-create-b067.ts](<../../apps/editor/src/adapters/rhwp/table-create-b067.ts>) · [table-create-b067.test.ts](<../../apps/editor/tests/table-create-b067.test.ts>)
- 원래 기록: `PARTIAL;SCOPED_BODY_INSERT_ROUNDTRIP_PASS_2026_11_09`

</details>

<details id="b068">
<summary>B068 · 표 그리기·지우개</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한 쪽의 잠금 해제된 빈 단순 표에서 인접 단위 셀 경계를 지우고 검증된 병합 셀의 원래 격자를 다시 그리며 identity·revision·table topology fingerprint를 재검증한다.
- 다음 작업: 커밋 0a2baf63에서 실제 HWP/HWPX 재열기와 정확한 undo·redo·실패 rollback 4/4 통과. 자유 그리기 UI와 내용이 있거나 복잡한 셀은 미지원.
- 근거: [table-boundary-tool-b068.ts](<../../apps/editor/src/adapters/rhwp/table-boundary-tool-b068.ts>) · [table-boundary-tool-b068.test.ts](<../../apps/editor/tests/table-boundary-tool-b068.test.ts>)
- 원래 기록: `PARTIAL;PASS;SAFE_EMPTY_TABLE_BOUNDARY_TOOL_2026_11_09`

</details>

<details id="b069">
<summary>B069 · 문자열-표 변환</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 전체 본문↔평면 비병합 단일 문단 셀, literal 구분자·빈 셀·Unicode·혼합 글자/행 서식·사본/실패 복원/undo/양 형식 저장 검사. 새 구분자는 앞 셀 서식 상속. 필드·병합·중첩·여러 문단 셀과 실제 한글 비교 남음.
- UI 명령: `table:text-to-table; table:table-to-text`
- 근거: [table.json](<../evidence/pre-agent-2026-10-13/checks/table.json>) · [table-engine.json](<../evidence/pre-agent-2026-10-13/checks/table-engine.json>) · [result.json](<../evidence/advanced-editor-2026-10-13/browser/result.json>) · [result.json](<../evidence/advanced-editor-2026-10-13/native/result.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b084">
<summary>B084 · 표 자동 채우기</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 정수·번호·날짜 자동 채우기와 명시적 일/월/년 간격, 원래 일 기준 말일 보정·윤년·역방향·미리보기·undo·저장 구현. 혼합 서식·복수 문단·병합·중첩·요일·수식 추론과 한글 동등성 남음.
- UI 명령: `table:auto-fill-integers`
- 근거: [table.json](<../evidence/pre-agent-2026-10-13/checks/table.json>) · [table-engine.json](<../evidence/pre-agent-2026-10-13/checks/table-engine.json>) · [basic-text-browser.json](<../evidence/remaining-editor-2026-10-13/basic-text-browser.json>) · [result.json](<../evidence/advanced-editor-2026-10-13/browser/result.json>) · [result.json](<../evidence/advanced-editor-2026-10-13/native/result.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b153">
<summary>B153 · 셀 속성</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 2026-10-15: 표 바깥 여백의 HWP/HWPX 모델·저장 불일치 수정, 실제 속성 창 취소·적용·undo/redo·안전 저장·UI 재열기 검증. 모든 속성 조합과 한글 직접 동등성 검수는 남음.
- UI 명령: `table:cell-props`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [verification-summary.json](<../evidence/save-table-controls-2026-10-14/verification-summary.json>) · [94-table-width-and-outer-margins.md](<../94-table-width-and-outer-margins.md>) · [105-file-storage-preservation.md](<../105-file-storage-preservation.md>) · [verification-summary.json](<../evidence/state-storage-2026-10-16/verification-summary.json>)
- 원래 기록: `WIRED;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b154">
<summary>B154 · 각 셀 테두리·배경</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: L/C의 단일·다중 셀 owner와 InputHandler·cursor·WASM bbox 증거를 교차 검증하고 보호·중첩·비직사각·병합 경계·선택 drift는 대화상자 전에 차단한다. 정식 Studio hook·실제 서식 적용·한글 비교는 남아 부분이다.
- UI 명령: `table:border-each`
- 근거: [parity-result.json](<../evidence/features-2026-10-11/parity-result.json>) · [editor-tests.txt](<../evidence/features-2026-10-11/editor-tests.txt>) · [cell-border-shortcut-capability-b154-b155.ts](<../../apps/editor/src/shortcuts/cell-border-shortcut-capability-b154-b155.ts>) · [cell-border-shortcut-capability-b154-b155.test.ts](<../../apps/editor/tests/cell-border-shortcut-capability-b154-b155.test.ts>)
- 원래 기록: `PARTIAL;SELECTED_SHORTCUT_CAPABILITY_2026_11_09`

</details>

<details id="b155">
<summary>B155 · 여러 셀 테두리·배경</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: B/F의 복수 exact owner와 InputHandler·cursor·WASM bbox 증거를 교차 검증하고 보호·중첩·비직사각·병합 경계·선택 drift는 대화상자 전에 차단한다. 정식 Studio hook·실제 서식 적용·한글 비교는 남아 부분이다.
- UI 명령: `table:border-one`
- 근거: [parity-result.json](<../evidence/features-2026-10-11/parity-result.json>) · [editor-tests.txt](<../evidence/features-2026-10-11/editor-tests.txt>) · [cell-border-shortcut-capability-b154-b155.ts](<../../apps/editor/src/shortcuts/cell-border-shortcut-capability-b154-b155.ts>) · [cell-border-shortcut-capability-b154-b155.test.ts](<../../apps/editor/tests/cell-border-shortcut-capability-b154-b155.test.ts>)
- 원래 기록: `PARTIAL;SELECTED_SHORTCUT_CAPABILITY_2026_11_09`

</details>

<details id="b156">
<summary>B156 · 표 나누기</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: HWPX 단순 범위 Agent/자동검사 완료; 복합 원본·모든 옵션·한글 직접 비교 남음
- UI 명령: `table:split`
- Agent 명령: `split_table`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [99-agent-table-structure.md](<../99-agent-table-structure.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b157">
<summary>B157 · 표 붙이기</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: HWPX 단순 범위 Agent/자동검사 완료; 복합 원본·모든 옵션·한글 직접 비교 남음
- UI 명령: `table:attach`
- Agent 명령: `attach_table`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [99-agent-table-structure.md](<../99-agent-table-structure.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b158">
<summary>B158 · 행·열 추가</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ◐ 부분.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 셀 블록/병합 셀 범위 검사
- UI 명령: `table:insert-row-col`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b159">
<summary>B159 · 행·열 삭제</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ◐ 부분.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 마지막 행·중첩 구조 보존
- UI 명령: `table:delete-row-col`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b160">
<summary>B160 · 셀 분할</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 기본 증거 격자 분할 자동 검사 완료; 임의 행/열·복합 원본·IME·한글 직접 비교 남음; 이번 좁은 하위 범위만 구현, 전체 옵션/한글 검증은 미완료.
- UI 명령: `table:cell-split`
- Agent 명령: `split_table_cell`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [98-agent-table-split.md](<../98-agent-table-split.md>) · [104-parallel-editor-integration.md](<../104-parallel-editor-integration.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b161">
<summary>B161 · 셀 병합</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 2026-10-15: HWPX 한 쪽 본문 평면 표의 AI 사각형 병합·문단/글자 서식·모든 표 텍스트 보존·원복·저장 UI 재열기 검증. 셀 속성 차이·병합 원본/중첩·분할 Agent와 한글 직접 검수는 남음.; 이번 좁은 하위 범위만 구현, 전체 옵션/한글 검증은 미완료.
- UI 명령: `table:cell-merge`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [96-agent-table-merge.md](<../96-agent-table-merge.md>) · [verification-summary.json](<../evidence/table-merge-2026-10-15/verification-summary.json>) · [104-parallel-editor-integration.md](<../104-parallel-editor-integration.md>)
- 원래 기록: `WIRED;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b162">
<summary>B162 · 높이·너비 균등</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 비병합 평면 표의 수동 전체 행/열 밴드 균등 경로 재사용. HWPX AI 열 너비 같게와 전체 행 열 너비 mm 직접 지정의 단독 요청·보존·배치·undo/redo·저장 검증. 2026-10-15: HWPX 한 쪽 단순 표의 AI 행 높이 같게·mm 직접 지정과 실제 높이/최소 내용 높이 거절·실패 원복·저장 재열기 검증. 병합/중첩·복합 배치·한글 동등성 검수는 남음.
- UI 명령: `table:cell-height-equal`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [verification-summary.json](<../evidence/save-table-controls-2026-10-14/verification-summary.json>) · [94-table-width-and-outer-margins.md](<../94-table-width-and-outer-margins.md>) · [95-agent-row-heights.md](<../95-agent-row-heights.md>) · [verification-summary.json](<../evidence/row-heights-2026-10-15/verification-summary.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b163">
<summary>B163 · 표마당</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 자체 기본 모양 4종, 제목행/줄무늬·전체 표/직사각 셀 선택·가로/세로 병합·선택 밖 보호 셀 유지·내부 경계만 변경·undo·저장 검사. 한글 원본 표마당·비대칭 경계선·제외 셀·중첩 대상·갤러리 사용자 편집과 실제 한글 비교 남음.
- UI 명령: `table:basic-presets`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [result.json](<../evidence/advanced-editor-2026-10-13/browser/result.json>) · [result.json](<../evidence/advanced-editor-2026-10-13/native/result.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b164">
<summary>B164 · 표 뒤집기</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 본문 전체 표 T 전치에 가로/세로 병합 footprint·복수 문단·혼합 서식·영역 배경·사본/undo/저장 검수 추가. 보호·반복 제목행·중첩 대상/블록 복사·원본 지면 크기 정책·실제 한글 비교 남음.
- UI 명령: `ext:jueony-transpose-table; table:transpose-copy`
- 근거: [result.json](<../evidence/pre-agent-editor-2026-10-12/final/result.json>) · [result.json](<../evidence/advanced-editor-2026-10-13/browser/result.json>) · [result.json](<../evidence/advanced-editor-2026-10-13/native/result.json>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="b165">
<summary>B165 · 블록 계산</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: sum/avg/product 동적 명령 등록
- UI 명령: `table:block-formula`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b166">
<summary>B166 · 쉬운 계산식</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 가로·세로 키 매핑 없음
- UI 명령: `table:formula`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `PARTIAL;NOT_RUN`

</details>

<details id="b167">
<summary>B167 · 계산식</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: Ctrl+N,F 계산식 연결. 한글 전체 계산식 기능과 재계산·저장 동등성 미검증.
- UI 명령: `table:formula`
- 근거: [parity-result.json](<../evidence/features-2026-10-11/parity-result.json>) · [editor-tests.txt](<../evidence/features-2026-10-11/editor-tests.txt>)
- 원래 기록: `PARTIAL;UNIT_TESTED_NATIVE_PENDING`

</details>

<details id="b168">
<summary>B168 · 자릿점</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 수식 값과 문자열 구분
- UI 명령: `table:thousand-sep`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b169">
<summary>B169 · 첫 셀·셀 블록</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: F5 1→2→3단계와 Shift+F5 즉시 확장을 exact owner/path/selection/reason/excluded 상태와 실패 전체 rollback으로 검증했다. 정식 Studio hook·전체 선택 조합·한글 비교는 남아 부분이다.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [cell-selection-shortcuts-b169.ts](<../../apps/editor/src/shortcuts/cell-selection-shortcuts-b169.ts>) · [cell-selection-shortcuts-b169.test.ts](<../../apps/editor/tests/cell-selection-shortcuts-b169.test.ts>)
- 원래 기록: `PARTIAL;SELECTED_CELL_SELECTION_SHORTCUT_2026_11_09`

</details>

<details id="b171">
<summary>B171 · 칸 전체 블록</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 이번 수정; 실제 한글 대조 미실행
- UI 명령: `ext:jueony-select-cell-columns`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b172">
<summary>B172 · 줄 전체 블록</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 이번 수정; 실제 한글 대조 미실행
- UI 명령: `ext:jueony-select-cell-rows`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b173">
<summary>B173 · 셀 이동·표 안 탭</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 일반 Tab·Shift+Tab과 문서 Ctrl+Tab 소유권을 분리하고 단순 최상위 표 마지막 셀에서 실제 insertTableRow·단일 snapshot·서식 fingerprint·새 첫 셀 이동·rollback을 검증했다. HWP/HWPX 재열기도 통과했다. 실제 InputHandler가 정확한 증거를 공급하고 transition을 전역 undo 이력에 채택하는 연결은 남음.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [table-cell-tab-routing-b173.ts](<../../apps/editor/src/shortcuts/table-cell-tab-routing-b173.ts>) · [table-cell-tab-routing-b173.test.ts](<../../apps/editor/tests/table-cell-tab-routing-b173.test.ts>)
- 원래 기록: `PARTIAL;SCOPED_ATOMIC_APPEND_ROUNDTRIP_PASS_2026_11_09`

</details>

<details id="a005">
<summary>A005 · 사각형 셀 병합</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B161](<08-tables.md#b161>) 셀 병합
- Agent 명령: `merge_table_cells`
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a006">
<summary>A006 · 연속 제목 행 지정·반복</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B153](<08-tables.md#b153>) 셀 속성
- Agent 명령: `set_table_header`
- 근거: [87-table-multiple-title-rows.md](<../87-table-multiple-title-rows.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a007">
<summary>A007 · 표 쪽 나눔 none/cell/row</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B153](<08-tables.md#b153>) 셀 속성
- Agent 명령: `set_table_pagination`
- 근거: [84-agent-table-pagination.md](<../84-agent-table-pagination.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a031">
<summary>A031 · 새 단순 표 생성</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B067](<08-tables.md#b067>) 표 만들기
- Agent 명령: `create_table`
- 근거: [17-editor-control-implementation.md](<../17-editor-control-implementation.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a032">
<summary>A032 · 단순 셀 원문 검사·교체</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B153](<08-tables.md#b153>) 셀 속성
- Agent 명령: `set_table_cell`
- 근거: [23-autonomous-work-result.md](<../23-autonomous-work-result.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a033">
<summary>A033 · 단순 셀 서식·안 여백·열 너비·행 높이</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B153](<08-tables.md#b153>) 셀 속성
- Agent 명령: `format_table_cells`
- 근거: [17-editor-control-implementation.md](<../17-editor-control-implementation.md>) · [88-agent-cell-inner-padding.md](<../88-agent-cell-inner-padding.md>) · [94-table-width-and-outer-margins.md](<../94-table-width-and-outer-margins.md>) · [95-agent-row-heights.md](<../95-agent-row-heights.md>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a035">
<summary>A035 · 단순 표 행 추가</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B158](<08-tables.md#b158>) 행·열 추가
- Agent 명령: `insert_table_row`
- 근거: [23-autonomous-work-result.md](<../23-autonomous-work-result.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a036">
<summary>A036 · 단순 표 열 추가</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B158](<08-tables.md#b158>) 행·열 추가
- Agent 명령: `insert_table_column`
- 근거: [23-autonomous-work-result.md](<../23-autonomous-work-result.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a037">
<summary>A037 · 단순 표 행 삭제</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B159](<08-tables.md#b159>) 행·열 삭제
- Agent 명령: `delete_table_row`
- 근거: [23-autonomous-work-result.md](<../23-autonomous-work-result.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a038">
<summary>A038 · 단순 표 열 삭제</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B159](<08-tables.md#b159>) 행·열 삭제
- Agent 명령: `delete_table_column`
- 근거: [23-autonomous-work-result.md](<../23-autonomous-work-result.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a047">
<summary>A047 · 기본 병합 셀 증거 격자 분할</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: HWPX 한 쪽 평면 표의 단일 병합 셀; 단일 셀 증거로 확인한 불균등 폭/높이; 모든 텍스트·서식 첫 셀 유지, 새 셀 비움; cursor·undo/redo·보존·재열기
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B160](<08-tables.md#b160>) 셀 분할
- 선행 작업: [N003](<08-tables.md#n003>)
- Agent 명령: `split_table_cell`
- 근거: [98-agent-table-split.md](<../98-agent-table-split.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>) · [verification-summary.json](<../evidence/table-split-2026-10-15/verification-summary.json>)
- 원래 기록: `CURRENT_47_KIND_CONTRACT`

</details>

<details id="a048">
<summary>A048 · 표 내부 행 경계 나누기</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: HWPX 단일 쪽 평면 미병합 격자; 내부 행 경계 나누기와 호환 nextTarget 붙이기; 빈 host/gap·전체 문단/셀/구역·cursor·undo/redo·재시작·저장재열기
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B156](<08-tables.md#b156>) 표 나누기
- 선행 작업: [N008](<08-tables.md#n008>)
- Agent 명령: `split_table`
- 근거: [99-agent-table-structure.md](<../99-agent-table-structure.md>) · [verification-summary.json](<../evidence/table-structure-2026-10-15/verification-summary.json>)
- 원래 기록: `CURRENT_49_KIND_CONTRACT`

</details>

<details id="a049">
<summary>A049 · 조회된 호환 다음 표 붙이기</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: HWPX 단일 쪽 평면 미병합 격자; 내부 행 경계 나누기와 호환 nextTarget 붙이기; 빈 host/gap·전체 문단/셀/구역·cursor·undo/redo·재시작·저장재열기
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B157](<08-tables.md#b157>) 표 붙이기
- 선행 작업: [N008](<08-tables.md#n008>)
- Agent 명령: `attach_table`
- 근거: [99-agent-table-structure.md](<../99-agent-table-structure.md>) · [verification-summary.json](<../evidence/table-structure-2026-10-15/verification-summary.json>)
- 원래 기록: `CURRENT_49_KIND_CONTRACT`

</details>

<details id="g040">
<summary>G040 · 단순 문자열→표·표→문자열 변환</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 탭/쉼표/세미콜론·빈 셀·Unicode; CSV 인용/병합 제외
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g041">
<summary>G041 · 정수 자동 채우기</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 지원 정수 수열; 날짜/수식 자동 채우기 제외
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g042">
<summary>G042 · 셀 높이/너비 수동 균등 경로</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 일반 평면 표의 전체 행에 걸친 열과 전체 열에 걸친 행의 균등 변경·직접 지정. 병합·보호·중첩 및 복합 원본은 제외한다.
- 다음 작업: HWP와 HWPX의 AI 크기 변경을 연결했다. Chrome에서 열 너비 17건·행 높이 16건을 검증했다. HWP의 균등 변경·밀리미터 지정과 한 번 되돌리기, 다시 실행, 저장·재열기를 확인했다. 로컬 Qwen으로 HWP 한 표의 열 너비와 행 높이를 같게 했다. 보호·병합·혼합 서식과 내용 넘침은 거절한다. 운영 모델과 독립 한글 비교는 남았다.
- 근거: [28-continuation-implementation.md](<../28-continuation-implementation.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-equal-columns.mjs](<../../apps/editor/scripts/verify-equal-columns.mjs>) · [verify-row-heights.mjs](<../../apps/editor/scripts/verify-row-heights.mjs>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION;SCOPED_CHECKLIST_COMPLETION_2026_11_21`

</details>

<details id="g043">
<summary>G043 · 연속 여러 제목 행과 반복</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 제목 행 prefix·쪽 나눔·undo/redo·저장
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [87-table-multiple-title-rows.md](<../87-table-multiple-title-rows.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g044">
<summary>G044 · 표·셀 보호 상태의 Native 재확인</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 읽기 전용 원본·위조 snapshot·보호 이웃 변경 거절
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [86-ai-table-protection.md](<../86-ai-table-protection.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g045">
<summary>G045 · HWPX 셀 안 여백 네 방향·기본값 복귀</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 단순 표·단독 요청·내용 공간·실제 재열기
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [88-agent-cell-inner-padding.md](<../88-agent-cell-inner-padding.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g046">
<summary>G046 · 표 기본 안 여백 변경 뒤 재배치</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 기존 셀·글줄·명시/상속 여백 소유
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [90-table-default-padding-reflow.md](<../90-table-default-padding-reflow.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g047">
<summary>G047 · HWPX 열 너비 같게·정수 나머지</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 전체 행 밴드·총너비 유지·단독 요청
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [91-agent-equal-column-widths.md](<../91-agent-equal-column-widths.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g048">
<summary>G048 · HWPX 열 너비 mm 직접 지정</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 본문 폭 상한·실제 배치·보존·커서
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [94-table-width-and-outer-margins.md](<../94-table-width-and-outer-margins.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g049">
<summary>G049 · HWPX 행 높이 같게·정수 나머지</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 전체 열·연속 행·실제 높이·단독 요청
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [95-agent-row-heights.md](<../95-agent-row-heights.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g050">
<summary>G050 · HWPX 행 높이 mm 직접 지정</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 내용 최소 높이 초과 거절·실제 재열기
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [95-agent-row-heights.md](<../95-agent-row-heights.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g051">
<summary>G051 · HWPX 한 쪽 평면 표 사각형 병합</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 같은 셀 속성·행 우선 문단·형식 보존
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g052">
<summary>G052 · 병합 중 다른 표의 같은 길이 텍스트 오염 거절</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 전체 본문·표 셀 텍스트를 계획 트리로 비교
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="n003">
<summary>N003 · 병합 셀 기본 분할의 Agent 계약·실행</summary>

- 종류: 실행 작업 · 우선순위: P0.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: HWPX 한 쪽 평면 표의 단일 병합 셀; 단일 셀 증거로 확인한 불균등 폭/높이; 모든 텍스트·서식 첫 셀 유지, 새 셀 비움; cursor·undo/redo·보존·재열기
- 다음 작업: 한글 2024 직접 비교; 임의 분할·복합 원본은 N005/N006 별도
- 상위 항목: [B160](<08-tables.md#b160>) 셀 분할
- Agent 명령: `split_table_cell`
- 근거: [98-agent-table-split.md](<../98-agent-table-split.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>) · [verification-summary.json](<../evidence/table-split-2026-10-15/verification-summary.json>)
- 원래 기록: `SCOPED_BASIC_SPLIT_47_KIND_CONTRACT`

</details>

<details id="n004">
<summary>N004 · 기존 병합 원본의 후속 Agent 셀 편집</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 임의 여러 문단/병합 원본 읽기와 원문·서식 보존
- 다음 작업: 기존 혼합 그림·필드 병합 셀의 네이티브 저장·재열기와 재조판을 검증했다. HWP·HWPX에서 두 같은 이름 누름틀이 있는 중첩 세로 병합 셀의 뒤쪽 일반 문구를 실제 로컬 Qwen으로 편집했다. 필드 값과 경계 글자 변경을 거절했고, 이웃 셀과 다음 문단 보존, 저장·재열기와 되돌리기를 확인했다. 두 누름틀 앞의 일반 문구도 첫 필드의 바로 앞 글자를 보존하며 같은 길이의 한 서식 구간으로 바꾼다. 실제 로컬 Qwen의 HWP·HWPX 앞·뒤 문구 편집, 되돌리기와 재열기를 확인했다. 같은 이름과 값을 가진 두 필드 사이도 양쪽 경계 글자를 보존하고 동일 문자 수·UTF-16 길이의 한 서식 구간이면 바꾼다. 실제 로컬 Qwen으로 HWP·HWPX 두 건에서 필드 주소·값·서식, 이웃 셀, 되돌리기와 저장·재열기를 확인했다. 두 누름틀의 값과 길이가 서로 달라도 같은 이름의 누름틀 사이 문구를 같은 길이로 교체한다. 공식 236에서 두 형식의 독립 저장 8건과 실제 Qwen 2건으로 필드 제어 기록과 값, 주소 및 서식을 대조했다. 교체 문구 길이 변경·다른 필드 배치·복합 개체와 독립 한글 비교가 남았다. 같은 서식 구간의 일반 문구를 늘리거나 줄이는 HWP·HWPX 네 건을 실제 Qwen과 Chrome에서 검증했다. 승인·취소, 한 번 되돌리기·다시 실행과 재열기를 확인했다. 뒤 누름틀의 위치만 예상한 만큼 움직였고 저장 값·식별자·경계와 주변 원문이 보존됐다. 실제 요청 여덟 건에서 누름틀 값은 전달하지 않았다. 격리 252에서 이름과 값 길이가 다른 두 누름틀 사이의 같은 길이 한 서식 문구 교체를 모의 채팅으로 검증했다. HWP·HWPX의 승인·취소, 이웃·필드·조판 보존, 원복·저장·재열기를 확인했다. 실제 모델 호출은 이 검증에 포함하지 않았다. 격리 253의 HWP·HWPX에서 실제 Qwen으로 이름이 다른 두 누름틀 사이의 같은 길이 문구를 편집했다. 고정 표식과 교체 문구만 모델에 보내고 잘못된 주소·길이 변경은 호출 전에 차단했다. 승인·취소, 필드·조판 보존과 되돌리기·저장·재열기를 확인했다. 공식 253 r2에서 다른 이름 누름틀 사이의 실제 편집 네 건을 재검증했다. 모델에 보낸 내용은 격리 검증과 바이트가 같았으며 두 형식의 저장·재열기와 잘못된 요청 차단을 대조했다. 한 쪽 일반 병합 셀의 읽기 전용 수평 탭 문단 옆 일반 문단을 Agent에서 수정한다. 두 형식의 탭 배치와 원문·서식·이웃 셀 보존 및 실행 취소·다시 실행과 저장·재열기를 확인했다. 탭 위치가 움직이는 변경은 원복했다. 한 쪽 병합 셀의 기본 십진 번호 문단 옆에 있는 같은 셀의 일반 문단을 Agent로 수정한다. HWP·HWPX에서 번호와 원문의 배치, 저장 정의, 원복·재열기를 대조했다. 번호가 움직이는 수정과 별개 셀의 일반 문단으로 편집 근거를 대신하는 경우를 거절했다. 사본에도 화면 글꼴 측정을 적용해 공식 r29 Chrome의 두 형식에서 번호 문단 옆 편집 4건과 별개 셀 거절 2건을 확인했다. 저장·재열기와 원복이 통과했다. 기존 탭 문단의 측정 차이는 별도 확인 중이다. 동일한 열린 문서·병합 셀·원문 지문을 확인한 탭 문단 옆 편집에 화면 글꼴 측정을 연결했다. 합성 HWP·HWPX 격리 Chrome에서 번호·다른 셀 대조를 포함한 10건을 확인했다. 공식 r30 Chrome에서 HWP·HWPX 탭 편집 두 건, 번호·한글 대조와 다른 셀·탭 없는 이모지 거절 등 10건을 확인했다. 저장바이트는 격리 후보와 같았다. 공식 r31 Chrome의 합성 HWP·HWPX 14건에서 탭 없는 이모지 문단 두 건의 같은 길이 교체와 실행 취소·다시 실행·저장 재열기를 확인했다. 탭·번호·일반 한글 저장 6건은 기존과 같은 바이트였고 다른 병합 행이나 길이 변경 6건은 원본을 보존하며 거절했다. 엔진 14건은 비대상 글줄 이동 시 원복을 확인했다. Chrome은 모의 응답을 사용했다.
- 상위 항목: [B161](<08-tables.md#b161>) 셀 병합
- Agent 명령: `replace_cell_paragraph;set_table_cell`
- 근거: [101-agent-merged-cell-paragraph.md](<../101-agent-merged-cell-paragraph.md>) · [verification-summary.json](<../evidence/parallel-editor-2026-10-15/verification-summary.json>) · [file-table-verification-2026-11-08.md](<../file-table-verification-2026-11-08.md>) · [table-editing-2026-11-08.md](<../table-editing-2026-11-08.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [nested-field-suffix-native.tap](<../evidence/parallel-implementation-2026-11-22/nested-field-suffix-native.tap>) · [qwen-nested-field-suffix.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-field-suffix.json>) · [qwen-nested-field-prefix.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-field-prefix.json>) · [qwen-nested-field-gap.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-field-gap.json>) · [qwen-nested-field-gap-different-values.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-field-gap-different-values.json>) · [qwen-nested-field-gap-resize-236.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-field-gap-resize-236.json>) · [n004-different-name-field-gap-252.json](<../evidence/parallel-implementation-2026-11-22/n004-different-name-field-gap-252.json>) · [merged-tab-and-page-hide-review-253.json](<../evidence/parallel-implementation-2026-11-22/merged-tab-and-page-hide-review-253.json>) · [merged-paragraph-numbering-and-soft-break-253.json](<../evidence/parallel-implementation-2026-11-22/merged-paragraph-numbering-and-soft-break-253.json>) · [merged-tab-canvas-witness-253.json](<../evidence/parallel-implementation-2026-11-22/merged-tab-canvas-witness-253.json>) · [plain-merged-cell-canvas-width-253.json](<../evidence/parallel-implementation-2026-11-22/plain-merged-cell-canvas-width-253.json>)
- 원래 기록: `SCOPED_TABLE_EXTENSION_2026_11_08;PICTURE_FIELD_WRAP_2026_11_08;NESTED_CELL_BYPATH_BLOCKED_2026_11_09;GOAL_RESUMED_2026_11_22;NESTED_FIELD_PREFIX_REAL_LOCAL_QWEN_2026_11_23;NESTED_FIELD_GAP_REAL_LOCAL_QWEN_2026_11_23;NESTED_FIELD_GAP_DISTINCT_VALUES_REAL_QWEN_2026_11_23;VERIFIED_NESTED_FIELD_GAP_RESIZE_QWEN_236_2026_11_23;DIFFERENT_NAME_NESTED_FIELD_GAP_MOCK_CHROME_252_2026_11_23;DIFFERENT_NAME_NESTED_FIELD_GAP_MASKED_QWEN_CANDIDATE_253_2026_11_23;DIFFERENT_NAME_NESTED_FIELD_GAP_MASKED_QWEN_OFFICIAL_253_R2_2026_11_23;MERGED_TAB_ADJACENT_PARAGRAPH_253_R25;MERGED_NUMBERED_SIBLING_253_R28;PUBLISHED_CANVAS_COPY_CHROME_253_R29;MERGED_TAB_CANVAS_WITNESS_253_R30;MERGED_TAB_OFFICIAL_CHROME_253_R30;PLAIN_MERGED_CELL_CANVAS_WIDTH_253_R31`

</details>

<details id="n005">
<summary>N005 · 임의 N×M 셀 분할 Agent</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 새 격자·행/열 참조 이관과 셀 내용 분배 명세
- 다음 작업: Chrome에서 HWP·HWPX의 임의 셀 분할 55건을 검증했다. 중첩 표, 캡션, 분리된 누름틀 두 개, 여러 쪽에 이어지는 셀 및 서식 있는 문단 분배의 적용·저장·재열기·되돌리기를 확인했다. 보호·겹침 필드와 복합 개체, 독립 한글 비교가 남았다. 참조 자료 한 건으로 지정한 한 쪽 평면 표의 단일 셀을 실제 Qwen으로 2행 × 3열로 분할했다. 기본 Chrome HWP·HWPX에서 승인·취소, 이웃 셀의 값과 서식, 한 번 되돌리기, 저장·재열기를 확인했다. 보호된 대상은 모델 호출 전에 거절했고 여러 표와 병합 표는 기존 분할 경로로 처리했다. HWPX 문서 한 쪽에 일반 본문 표가 두 개 있을 때에도 지정한 셀과 선택한 자료만 실제 Qwen에 전달한다. 둘째 표의 2행 2열을 2행 × 3열로 나눈 뒤 첫째 표의 값·서식·배치를 대조했다. 승인·취소와 한 번 되돌리기, 저장·재열기를 확인했다. 보호된 대상은 모델 호출 전 차단했다. 기존 경로는 45,327토큰에서 오류가 났고 지정 요청은 호출마다 204토큰이었다. 여러 쪽 표는 남았다. 한 쪽에 일반 HWP5 표가 두 개 있을 때 둘째 표의 지정 셀을 분할한다. 격리 246과 실제 Qwen에서 취소·승인, 한 번 원복·다시 실행, 저장 재열기를 확인했다. 첫째 표, 보호된 셀, 뒤 본문 배치가 달라지는 경우와 승인 대기 중 문서 변경을 거절했다. 공식 247에서도 실제 Qwen 분할의 승인·취소와 안전 거절, 저장 재열기를 재확인했다. 한 쪽의 마지막 일반 표 셀을 분할할 때 다른 표 전체와 주변 본문의 표시 위치를 비교한다. 셋째 표를 대상으로 격리 HWP·HWPX의 실제 Qwen에서 2행 × 3열 분할, 승인·취소와 되돌리기·저장 재열기를 확인했다. 보호·복수 자료는 모델 호출 전에, 본문 배치가 밀리거나 모델이 다른 표를 지정한 경우는 승인 전에 거절했다. 공식 251의 HWP·HWPX에서 실제 Qwen의 마지막 표 셀 분할 및 거절을 재검증했다. 공식 251 r3에서 두 쪽으로 나뉜 평면 표의 둘째 쪽에 온전히 들어가는 일반 셀을 실제 Qwen으로 분할했다. HWP·HWPX의 승인·취소, 두 쪽 표의 위치와 이웃 글줄·본문, 되돌리기·저장·재열기를 확인했다. 보호·행 단위·쪽 경계에 걸친 셀은 모델 호출에 포함되지 않았고 배치 이동과 다른 표 응답은 승인 전에 거절했다. 기존 한 쪽과 셋째 표 요청의 전송 바이트도 유지됐다. 두 쪽 경계를 가로지르는 한 문단 셀은 표시된 각 줄이 명시 줄바꿈과 일치할 때 가로 1행 × 3열 분할을 연결했다. HWP·HWPX의 Chrome 모의 검증 14건에서 두 쪽의 줄·이웃 셀·주변 본문을 저장·재열기까지 확인했다. 세로 분할·세 쪽·보호·잘못된 대상을 차단했고 승인 전 조판에서 자동 줄바꿈이 생기는 경우를 거절했다. 이 범위의 실제 로컬 Qwen 검증은 아직 실행하지 않았다. 공식 253의 HWP·HWPX에서도 고정 응답으로 같은 14건을 통과했고 저장본은 격리 검증과 일치했다. 한 쪽 2×2 병합 셀의 저장된 두 문단을 분배할 때 첫 문단의 줄바꿈을 유지한다. HWP·HWPX에서 저장 문단 경계와 이웃 배치·서식, 보호·원복·재열기를 대조했다. 분할 사전검사·저장 재열기에 같은 화면 글꼴 측정값을 적용했다. 공식 r29 Chrome에서 HWP·HWPX 승인·취소 4건과 한 번 원복·다시 실행·저장·재열기를 확인했고 격리 후보와 저장 바이트가 같았다.
- 상위 항목: [B160](<08-tables.md#b160>) 셀 분할
- Agent 명령: `split_table_cell_into`
- 근거: [102-agent-cell-subdivision.md](<../102-agent-cell-subdivision.md>) · [verification-summary.json](<../evidence/parallel-editor-2026-10-15/verification-summary.json>) · [file-table-verification-2026-11-08.md](<../file-table-verification-2026-11-08.md>) · [table-editing-2026-11-08.md](<../table-editing-2026-11-08.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [verify-table-subdivision.mjs](<../../apps/editor/scripts/verify-table-subdivision.mjs>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [qwen-explicit-single-cell-subdivision-241.json](<../evidence/parallel-implementation-2026-11-22/qwen-explicit-single-cell-subdivision-241.json>) · [qwen-explicit-cell-subdivision-paired-hwpx-242.json](<../evidence/parallel-implementation-2026-11-22/qwen-explicit-cell-subdivision-paired-hwpx-242.json>) · [qwen-explicit-cell-subdivision-paired-hwp-246.json](<../evidence/parallel-implementation-2026-11-22/qwen-explicit-cell-subdivision-paired-hwp-246.json>) · [qwen-trailing-root-subdivision-251.json](<../evidence/parallel-implementation-2026-11-22/qwen-trailing-root-subdivision-251.json>) · [qwen-two-page-contained-cell-subdivision-251.json](<../evidence/parallel-implementation-2026-11-22/qwen-two-page-contained-cell-subdivision-251.json>) · [offline-mock-two-page-spanning-cell-subdivision-251.json](<../evidence/parallel-implementation-2026-11-22/offline-mock-two-page-spanning-cell-subdivision-251.json>) · [merged-paragraph-numbering-and-soft-break-253.json](<../evidence/parallel-implementation-2026-11-22/merged-paragraph-numbering-and-soft-break-253.json>)
- 원래 기록: `SCOPED_TABLE_EXTENSION_2026_11_08;EMPTY_NEIGHBOR_FIELD_GUARD_2026_11_08;MULTI_CLICKHERE_SPLIT_2026_11_09;REAL_QWEN_EXPLICIT_SINGLE_CELL_SUBDIVISION_241_2026_11_23;REAL_QWEN_SCOPED_PAIRED_HWPX_CELL_SUBDIVISION_242_2026_11_23;TRAILING_HWP_CELL_SUBDIVISION_QWEN_246_2026_11_23;DEFAULT_247_INTEGRATED_2026_11_23;TRAILING_ROOT_SUBDIVISION_QWEN_CANDIDATE_251_2026_11_23;TRAILING_ROOT_SUBDIVISION_QWEN_OFFICIAL_251_2026_11_23;TWO_PAGE_CONTAINED_SUBDIVISION_QWEN_OFFICIAL_251_R3_2026_11_23;TWO_PAGE_SPANNING_SUBDIVISION_FIXED_RESPONSES_2026_11_23;TWO_PAGE_SPANNING_SUBDIVISION_OFFICIAL_253_FIXED_RESPONSES_2026_11_23;SOFT_BREAK_STORED_PARAGRAPH_SPLIT_253_R28;PUBLISHED_CANVAS_COPY_CHROME_253_R29`

</details>

<details id="n006">
<summary>N006 · 중첩 표 Agent 조회·경로·편집</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 부모 list 경로·stable 대상·보호·자원·저장 검증
- 다음 작업: Chrome에서 실제 로컬 Qwen이 조회한 중첩 표의 캡션을 두 서식 구간과 이모지를 포함한 문구로 교체했다. HWP·HWPX의 저장·재열기 및 되돌리기·다시 실행에서 캡션 서식과 배치, 이웃 캡션·셀을 확인했다. 다른 방향의 캡션 생성·삭제, 임의 길이와 복합 필드·개체, 독립 한글 비교가 남았다. 위쪽 한 서식 캡션에서 기존 이모지를 유지하며 문구 길이를 바꿨다. 실제 Qwen과 Chrome의 HWP·HWPX 네 건에서 표 너비 안 한 줄, 승인·취소, 원복, 이웃과 저장·재열기를 확인했다. 공개 파일 두 건의 복합 캡션은 원본이 보존됐다. 한 쪽의 아래쪽 단일 서식 캡션도 기존 이모지를 유지하며 길이를 바꿀 수 있다. 242 기본 앱의 실제 Qwen과 Chrome에서 HWP·HWPX의 늘리기와 줄이기 네 건을 검증했다. 표 셀 경계와 다른 글줄을 대조했고 폭이 넘치는 변경은 승인 전에 거절했다. 243의 문맥 메뉴와 실제 Qwen에서 캡션 없는 중첩 표에 아래 캡션 한 줄을 추가했다. HWP·HWPX의 승인·취소, 원복, 주변 글줄·개체와 형제 캡션 및 저장·재열기를 대조했다. 보호·기존 캡션·실제 겹침과 바뀐 모델 응답을 거절했다. 승인 대기 중 수정된 문서와 원본도 보존했다. 같은 쪽의 단순 중첩 표 위쪽에 한 줄 캡션을 붙인다. 격리 Chrome의 HWP·HWPX에서 문맥 메뉴와 실제 Qwen으로 승인·취소와 되돌리기·저장 재열기를 확인했다. 대상 표는 저장 간격만큼 내려가고 부모 셀·본문·형제는 유지됐다. 표가 넘치거나 캡션 또는 이동한 표가 이웃 개체와 겹치면 거절했다. 공식 251에서 위쪽 추가와 기존 아래쪽 추가를 실제 Chrome과 Qwen으로 다시 확인했다. 격리 252의 HWP·HWPX에서 중첩 표 위쪽 캡션을 문맥 메뉴로 삭제했다. 대상 표만 캡션 높이와 간격만큼 올라갔고, 주변 개체와 본문·형제 캡션은 유지됐다. 다른 소유자로 이동하거나 보호된 표 또는 올라간 표가 개체와 겹치는 경우는 거절했다. 공식 252 Chrome에서 위쪽 캡션의 문맥 메뉴 삭제와 원복·저장·재열기 및 보호 등 거절 8건을 재검증했다. 공식 252 HWP·HWPX의 위쪽 캡션 삭제에서 실제 Qwen 승인·취소와 표 위치·원복·저장 재열기를 확인했다. 모델에 보낸 캡션 문구와 표 주소는 고정 표식으로 바꿨고, 다른 소유자와 변조된 응답은 적용 전에 차단했다. 253 HWP·HWPX에서 중첩 주소 확인이 끝난 경우에만 반복 작업 지문을 제공한다. 1,000셀에서 주소·지문 다섯 개씩, 1,001셀에서 둘 다 0개와 원본 바이트를 대조했다.
- 상위 항목: [B153](<08-tables.md#b153>) 셀 속성
- Agent 명령: `set_table_cell,insert_table_row,delete_table_row,insert_table_column,delete_table_column,replace_nested_caption,attach_nested_table_caption,remove_nested_table_top_caption`
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>) · [file-table-verification-2026-11-08.md](<../file-table-verification-2026-11-08.md>) · [table-editing-2026-11-08.md](<../table-editing-2026-11-08.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [qwen-nested-caption.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-caption.json>) · [qwen-nested-caption-single-line-resize-237.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-caption-single-line-resize-237.json>) · [qwen-bottom-nested-caption-resize-242.json](<../evidence/parallel-implementation-2026-11-22/qwen-bottom-nested-caption-resize-242.json>) · [qwen-new-nested-bottom-caption-243.json](<../evidence/parallel-implementation-2026-11-22/qwen-new-nested-bottom-caption-243.json>) · [qwen-nested-top-caption-attachment-251.json](<../evidence/parallel-implementation-2026-11-22/qwen-nested-top-caption-attachment-251.json>) · [nested-top-caption-removal-251.json](<../evidence/parallel-implementation-2026-11-22/nested-top-caption-removal-251.json>) · [nested-table-complete-read-evidence-253.json](<../evidence/parallel-implementation-2026-11-22/nested-table-complete-read-evidence-253.json>)
- 원래 기록: `SCOPED_TABLE_EXTENSION_2026_11_08;NESTED_CAPTION_TEXT_2026_11_08;MULTIPARAGRAPH_CAPTION_2026_11_09;EMPTY_CAPTION_FILL_2026_11_09;MULTIRUN_CAPTION_2026_11_09;MULTIBLANK_CAPTION_2026_11_09;UNICODE_SCALAR_CAPTION_2026_11_09;LEFT_RIGHT_CAPTION_2026_11_09;CONTINUED_2026_11_22;SINGLE_LINE_UNICODE_CAPTION_RESIZE_QWEN_237_2026_11_23;BOTTOM_SINGLE_LINE_NESTED_CAPTION_QWEN_242_2026_11_23;REAL_QWEN_NEW_NESTED_BOTTOM_CAPTION_243_2026_11_23;NESTED_TOP_CAPTION_ATTACHMENT_QWEN_CANDIDATE_251_2026_11_23;NESTED_TOP_CAPTION_ATTACHMENT_QWEN_OFFICIAL_251_2026_11_23;NESTED_TOP_CAPTION_REMOVAL_MANUAL_CANDIDATE_252_2026_11_23;NESTED_TOP_CAPTION_REMOVAL_MANUAL_OFFICIAL_252_2026_11_23;NESTED_TOP_CAPTION_REMOVAL_QWEN_OFFICIAL_252_2026_11_23;NESTED_READ_BUDGET_PUBLISHES_ONLY_COMPLETE_EVIDENCE_253_2026_11_23`

</details>

<details id="n007">
<summary>N007 · 병합 포함 행/열 추가·삭제 Agent</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 반복 제목행의 마지막 제목행·첫 본문행 경계와 비병합 연속 제목 구간 index 0에서 삽입·삭제하고 제목/본문 분류·행 span·셀 값·원본 문서 구조를 재검증하며 HWP/HWPX 저장·재열기와 exact undo/redo를 보존
- 다음 작업: 한 행에 끝나는 가로 병합 일반 텍스트 셀은 제목 마지막 행 또는 본문 첫 행과 함께 삭제할 수 있다. HWP·HWPX 단일 쪽과 다쪽 8건에서 저장·재열기, 되돌리기·다시 실행과 반복 제목 배치를 대조했다. 마지막 반복 제목 행 삭제 시 바로 앞 제목 행에서 시작하는 일반 세로 병합 셀을 한 행으로 줄인다. 모의 모델과 Chrome에서 HWP·HWPX의 단일 쪽·다쪽 포함 8건을 검증했다. 한 쪽 HWP·HWPX의 마지막 반복 제목 행 삭제를 실제 로컬 Qwen에 연결했다. 승인 전 취소와 적용, 저장·재열기 및 한 번 되돌리기를 확인했다. 앞 제목의 세로 병합은 두 행에서 한 행으로 줄었고 문구와 서식이 보존됐다. 두 형식에서 제목과 본문을 가로지르는 병합 및 복합 셀은 모델 호출 전에 거절했다. 두 쪽 표도 양쪽 반복 제목과 본문 셀 배치가 저장·재열기까지 확인되면 실제 로컬 Qwen으로 마지막 반복 제목 행을 삭제한다. 변형 뒤 둘째 쪽 마지막 본문 셀이 잘리는 경우는 미리보기에서 적용을 거절했고 세 쪽 표는 모델에 전달하지 않았다. 독립 한글 비교와 그 밖의 복합 범위가 남았다. 두 쪽 반복 제목 표의 일반 본문 4행 앞에 명시된 셀 값 세 개로 새 행을 삽입했다. 실제 로컬 Qwen과 Windows Chrome에서 HWP·HWPX의 승인·취소, 되돌리기·다시 실행, 제목 배치 및 저장·재열기를 확인했다. 제목과 본문을 가로지르는 병합과 세 쪽 표는 모델 호출 전에 거절했다. 두 쪽 반복 제목 유지와 본문 한 행 삭제를 명시한 요청에서 표 요약과 선택 자료 하나를 전달했다. 실제 Qwen으로 HWP·HWPX의 둘째 쪽 13행만 삭제하고 반복 제목, 서식과 두 쪽을 유지해 저장·재열기했다. 병합·보호와 한 쪽으로 줄어드는 삭제는 승인 전에 거절했고 일반 삭제는 기존대로 동작했다. 두 쪽 반복 제목 표의 본문행에 일반 가로 병합 셀 하나가 있으면 행의 실제 열 범위를 확인해 삭제를 검토한다. 격리 249 HWP·HWPX의 3행과 12행에서 실제 Qwen으로 승인·취소와 원복·재열기를 대조했다. 보호 셀과 제목 경계를 가로지르는 병합은 모델 호출 전에 거절했다. 공식 249 r2에서 HWP·HWPX의 승인·저장과 거절을 실제 Qwen으로 재검증했다. 253 HWP·HWPX의 캡션·병합이 없는 두 쪽 반복 제목 표에서 첫 본문 행을 지우고 양쪽 제목 6셀과 글자 서식, 14행 결과를 저장·재열기로 대조했다. 253 r9 Chrome에서 합성 HWP·HWPX의 첫 본문 행을 취소·승인하고 원복·저장·재열기와 반복 제목 두 쪽을 대조했다. 뒤쪽 행은 모의 모델 호출 전에 거절했다. 병합·캡션 없는 두 쪽 반복 제목 표의 첫 본문 행 앞 삽입을 Agent에 연결했다. 합성 HWP·HWPX 13~16행 8건에서 제목과 기존 셀·서식을 유지했다. 삽입 뒤 제목 배치를 확인하지 못한 17행 사례는 승인 전에 차단했다. 모의 모델 응답을 사용했다. 253 r25 Chrome에서 실제 로컬 Qwen으로 HWP·HWPX 15행 표의 첫 본문 행 삽입을 승인·취소하고 실행 취소·다시 실행, 저장·재열기했다. 17행 대조는 모델 응답을 검증한 뒤 제목 배치가 확인되지 않아 승인 전에 중단했다. 실제 로컬 응답은 6회였다. 병합·캡션 없는 한 쪽 또는 두 쪽 표의 첫 반복 제목 행을 삽입·삭제한다. 지정한 표와 행·작업·값을 첨부 자료와 대조하고 사본에서 제목 구분, 셀과 저장 배치를 확인한다. 합성 HWP·HWPX 승인·취소·원복·재열기 14건과 2쪽에서 3쪽으로 커지는 승인 전 거절 2건을 확인했다. 실제 Qwen이 첫 제목 행 삭제를 unknown으로 반환해 작업별 안내와 스키마를 적용했다. 공식 r27 편집기와 수정 런처로 Chrome HWP·HWPX 1쪽·2쪽 삽입·삭제 8건과 배치·쪽 수 차단 4건을 대조했다. 실제 모델 응답은 18회였다. 마지막 반복 제목 행 앞 삽입을 Agent에 연결했다. 일반 표와 마지막 제목 가로 병합 한 곳의 HWP·HWPX 1쪽·2쪽 양성 8건에서 저장·재열기와 원복을 대조했다. 쪽 증가, 3쪽, 세로 병합, 보호 및 다른 인용을 승인 또는 모델 호출 전에 거절했다. 공식 r30 실제 Qwen·Chrome의 마지막 제목 앞 삽입 4건과 배치·3쪽 차단 4건이 통과했다. 일부 쪽 수 거절 메시지가 첫 제목으로 표시돼 공유 소스에서 중립 문구로 수정했다. 공식 r31 Chrome·로컬 Qwen 8건에서 정상 삽입 4건과 기존 제한 4건을 재확인했다. 새 쪽이 생기는 HWP·HWPX 두 경우는 승인 전에 정확한 반복 제목 경고를 표시했고 메모리와 파일의 원본이 유지됐다. 마지막 반복 제목의 삽입 위치보다 앞에서 끝나는 1열×2행 세로 병합 한 곳을 허용했다. 합성 HWP·HWPX 1·2쪽의 4건에서 원문과 서식, 쪽별 프레임과 저장 재열기를 확인했다. 경계를 가로지르는 4건은 모의 모델 요청 전에 막았다. 편집기·실행기 집중 59건이 통과했다. 공식 r32 Chrome에서 실제 로컬 Qwen으로 같은 세로 병합 4건의 승인·취소와 보존, 삽입 경계를 가로지르는 4건의 모델 무호출과 원본 보존을 확인했다. 반복 제목 앞 삽입의 기존 병합을 완전 격자와 행·열 치수로 검증한다. HWP·HWPX 24건에서 복수 병합 위치·서식·쪽 수를 보존했다. 공식 r34 Chrome과 실제 로컬 Qwen에서 승인·저장·재열기 4건과 경계 교차의 모델 무호출 거절 4건을 확인했다.
- 상위 항목: [B158](<08-tables.md#b158>) 행·열 추가
- Agent 명령: `insert_table_row,delete_table_row,insert_table_column,delete_table_column`
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>) · [105-file-storage-preservation.md](<../105-file-storage-preservation.md>) · [verification-summary.json](<../evidence/state-storage-2026-10-16/verification-summary.json>) · [file-table-verification-2026-11-08.md](<../file-table-verification-2026-11-08.md>) · [table-editing-2026-11-08.md](<../table-editing-2026-11-08.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [table-title-boundary-n007.test.ts](<../../apps/editor/tests/table-title-boundary-n007.test.ts>) · [plain-merged-title-rows.tap](<../evidence/parallel-implementation-2026-11-22/plain-merged-title-rows.tap>) · [vertical-merged-title-rows.json](<../evidence/parallel-implementation-2026-11-22/vertical-merged-title-rows.json>) · [vertical-merged-title-rows.tap](<../evidence/parallel-implementation-2026-11-22/vertical-merged-title-rows.tap>) · [qwen-single-page-merged-title-row-delete-236.json](<../evidence/parallel-implementation-2026-11-22/qwen-single-page-merged-title-row-delete-236.json>) · [qwen-two-page-merged-title-row-delete-236.json](<../evidence/parallel-implementation-2026-11-22/qwen-two-page-merged-title-row-delete-236.json>) · [qwen-two-page-title-body-row-insert-239.json](<../evidence/parallel-implementation-2026-11-22/qwen-two-page-title-body-row-insert-239.json>) · [qwen-two-page-title-body-row-delete-242.json](<../evidence/parallel-implementation-2026-11-22/qwen-two-page-title-body-row-delete-242.json>) · [qwen-horizontal-merged-body-row-249.json](<../evidence/parallel-implementation-2026-11-22/qwen-horizontal-merged-body-row-249.json>) · [repeated-title-style-gallery-field-lock-253.json](<../evidence/parallel-implementation-2026-11-22/repeated-title-style-gallery-field-lock-253.json>) · [repeated-title-first-body-insert-253.json](<../evidence/parallel-implementation-2026-11-22/repeated-title-first-body-insert-253.json>) · [first-repeated-title-row-agent-253.json](<../evidence/parallel-implementation-2026-11-22/first-repeated-title-row-agent-253.json>) · [last-repeated-title-row-insertion-253.json](<../evidence/parallel-implementation-2026-11-22/last-repeated-title-row-insertion-253.json>) · [last-repeated-title-earlier-vertical-merge-253.json](<../evidence/parallel-implementation-2026-11-22/last-repeated-title-earlier-vertical-merge-253.json>) · [disjoint-repeated-title-grid-253.json](<../evidence/parallel-implementation-2026-11-22/disjoint-repeated-title-grid-253.json>)
- 원래 기록: `SCOPED_TABLE_EXTENSION_2026_11_08;TABLE_TITLE_BOUNDARY_2026_11_09;NONMERGED_TITLE_SEGMENT_2026_11_09;CONTINUED_2026_11_22;REPEATED_VERTICAL_TITLE_ROW_DELETE_2026_11_23;LOCAL_QWEN_SINGLE_PAGE_TITLE_MERGE_DELETE_2026_11_23;LOCAL_QWEN_TWO_PAGE_TITLE_MERGE_DELETE_2026_11_23;LOCAL_QWEN_TWO_PAGE_TITLE_BODY_INSERT_239_2026_11_23;REPEATED_TWO_PAGE_TITLE_BODY_ROW_DELETE_242_2026_11_23;REPEATED_TITLE_HORIZONTAL_MERGED_BODY_ROW_249_2026_11_23;REPEATED_TITLE_HORIZONTAL_MERGED_BODY_ROW_OFFICIAL_249_R2_2026_11_23;UNMERGED_REPEATED_TITLE_FIRST_BODY_DELETE_253_2026_11_23;CHROME_UNMERGED_REPEATED_TITLE_FIRST_BODY_DELETE_253_R9_2026_11_23;FIRST_BODY_REPEAT_TITLE_INSERT_253_R25;ACTUAL_LOCAL_QWEN_FIRST_BODY_INSERT_253_R25;FIRST_REPEATED_TITLE_ROW_AGENT_253_R27;ACTUAL_QWEN_FIRST_REPEATED_TITLE_253;BEFORE_LAST_REPEATED_TITLE_INSERTION_253_R30;ACTUAL_QWEN_LAST_REPEATED_TITLE_253_R30;LAST_REPEATED_TITLE_ROW_WARNING_253_R31;LAST_REPEATED_TITLE_EARLIER_VERTICAL_MERGE_253_R32;LAST_REPEATED_TITLE_EARLIER_VERTICAL_MERGE_LOCAL_QWEN_253_R32;DISJOINT_REPEATED_TITLE_GRID_253_R34`

</details>

<details id="n008">
<summary>N008 · 표 나누기·붙이기 Agent</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한 쪽의 평면 HWP·HWPX 표에서 확인한 내부 행 경계 나누기와 호환 nextTarget 붙이기. 빈 사이 문단, 셀·서식·구역·커서 및 저장·재열기 보존. 수동 경로에서는 분할 경계를 가로지르지 않는 병합도 검증.
- 다음 작업: 239 엔진에서 HWP5 표를 나눈 뒤 재열기할 때 뒤 표가 올라오던 문제를 수정했다. Chrome 수동 경로는 평면·분할선 비횡단 병합 HWP·HWPX 네 건과 거절 두 건을 통과했다. 실제 Qwen으로 두 형식의 평면 표에 나누기·붙이기 및 원래 형식 저장·재열기를 검증했다. 병합·중첩 Agent 경로와 독립 한글 비교가 남았다.
- 상위 항목: [B156](<08-tables.md#b156>) 표 나누기
- Agent 명령: `split_table;attach_table`
- 근거: [99-agent-table-structure.md](<../99-agent-table-structure.md>) · [verification-summary.json](<../evidence/table-structure-2026-10-15/verification-summary.json>) · [hwp-table-split-attach-qwen-239.json](<../evidence/parallel-implementation-2026-11-22/hwp-table-split-attach-qwen-239.json>)
- 원래 기록: `SCOPED_49_KIND_CONTRACT;NATIVE_HWP_TABLE_SPLIT_ATTACH_QWEN_239_2026_11_23`

</details>

<details id="n009">
<summary>N009 · 표 계산식 Agent 편집·갱신</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 수식 파싱·참조 변경·오류·재계산·저장 형식
- 다음 작업: 본문·중첩·병합 표의 계산식 생성·편집·연쇄 갱신과 대화상자의 지원 함수, 보호·오류·저장 재열기를 검사했다. 최대 200칸, 중첩 8단계, 한 문단 전체 필드. 한글 2024 직접 비교가 남음.
- 상위 항목: [B167](<08-tables.md#b167>) 계산식
- Agent 명령: `insert_table_formula_field,update_table_formula_field`
- 근거: [47-remaining-editor-implementation.md](<../47-remaining-editor-implementation.md>) · [file-table-verification-2026-11-08.md](<../file-table-verification-2026-11-08.md>) · [table-editing-2026-11-08.md](<../table-editing-2026-11-08.md>)
- 원래 기록: `SCOPED_IMPLEMENTED_ENGINE_EDGE_2026_11_08`

</details>

<details id="n010">
<summary>N010 · 날짜·수식 자동 채우기</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 수열/참조 규칙·locale·중단·원복
- 다음 작업: 본문·중첩 표, 병합 주 셀, 직사각형에 날짜·번호·수식·고정값을 채우고 요일, 참조, 공유 셀 충돌, 원복과 저장 재열기를 확인했다. 한글 2024 직접 비교가 남음.
- 상위 항목: [B084](<08-tables.md#b084>) 표 자동 채우기
- Agent 명령: `fill_table_series`
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [140-table-editing-followup.md](<../140-table-editing-followup.md>) · [manifest.json](<../evidence/table-editing-2026-10-24/manifest.json>) · [file-table-verification-2026-11-08.md](<../file-table-verification-2026-11-08.md>) · [table-editing-2026-11-08.md](<../table-editing-2026-11-08.md>)
- 원래 기록: `SCOPED_IMPLEMENTED_ENGINE_2026_11_08`

</details>

<details id="a050">
<summary>A050 · 병합 주 셀의 지정 문단 교체</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한 쪽 평면 비보호 HWPX의 병합 주 셀·단순 문단; 정확한 원문/버전·다른 본문/문단/서식/자원·portable/Canvas 배치·커서·undo/redo·실패원복·저장/UI 재열기
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B161](<08-tables.md#b161>) 셀 병합
- 선행 작업: [N004](<08-tables.md#n004>)
- Agent 명령: `replace_cell_paragraph`
- 근거: [101-agent-merged-cell-paragraph.md](<../101-agent-merged-cell-paragraph.md>) · [verification-summary.json](<../evidence/parallel-editor-2026-10-15/verification-summary.json>)
- 원래 기록: `CURRENT_51_KIND_CONTRACT`

</details>

<details id="a051">
<summary>A051 · 비병합 셀의 지정 행·열 분할</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한 쪽 한 단 평면 HWPX 비병합 셀; 외곽·이웃 span·원래 내용/서식/자원 보존; 정확히 zero zone 관측·최소크기·실패원복·저장/UI 재열기
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B160](<08-tables.md#b160>) 셀 분할
- 선행 작업: [N005](<08-tables.md#n005>)
- Agent 명령: `split_table_cell_into`
- 근거: [102-agent-cell-subdivision.md](<../102-agent-cell-subdivision.md>) · [verification-summary.json](<../evidence/parallel-editor-2026-10-15/verification-summary.json>)
- 원래 기록: `CURRENT_51_KIND_CONTRACT`

</details>

<details id="g095">
<summary>G095 · 속성창 변경값만 적용해 원본 정밀도 유지</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 표/셀 속성의 표시된 초기값과 사용자가 바꾼 값을 비교한다. 확인만 한 경우 bytes/revision/history/dirty 불변; 셀 여백만 바꾸면 원래 141HU 표 기본값을 보존한다.
- 다음 작업: 다른 대화상자의 모든 수치·서식 조합은 별도 점검.
- 상위 항목: [B153](<08-tables.md#b153>) 셀 속성
- UI 명령: `table:cell-props`
- 근거: [105-file-storage-preservation.md](<../105-file-storage-preservation.md>) · [verification-summary.json](<../evidence/state-storage-2026-10-16/verification-summary.json>)
- 원래 기록: `SCOPED_IMPLEMENTED;ENGINE_BROWSER_VERIFIED_2026_10_16`

</details>

<details id="g098">
<summary>G098 · 병합 행 경계 추가·삭제 시 검증된 셀 높이 동기화</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: Native/수동 UI의 이미 알려진 행 높이 합이 검증된 병합 span을 교차하는 추가·삭제에 한해 높이를 동기화. 양 형식·독립 기대값·undo/redo/저장/재열기 검증. 불명 높이는 추측하지 않는다.
- 다음 작업: 한글 직접 비교와 N007 병합 행열 Agent 전체 지원은 별도이며 보호를 유지한다.
- 상위 항목: [B158](<08-tables.md#b158>) 행·열 추가
- UI 명령: `table:insert-row-above;table:insert-row-below;table:delete-row`
- 근거: [105-file-storage-preservation.md](<../105-file-storage-preservation.md>) · [verification-summary.json](<../evidence/state-storage-2026-10-16/verification-summary.json>)
- 원래 기록: `SCOPED_IMPLEMENTED;ENGINE_BROWSER_VERIFIED_2026_10_16`

</details>

<details id="g121">
<summary>G121 · 날짜 자동 채우기의 실행 거절·실패 보존</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 기존 일·월·년 수열을 재검증하고 명령 라우터 실행 거절을 성공으로 표시하지 않는다. HWP/HWPX 미리보기·undo/redo·서식·저장 재열기·부분 삽입 실패 롤백.
- 다음 작업: 이 세부 수정의 자동 검증 완료. 한글 직접 비교와 상위 기능 전체 범위·Agent 연결은 별도.
- 상위 항목: [B084](<08-tables.md#b084>) 표 자동 채우기
- 근거: [140-table-editing-followup.md](<../140-table-editing-followup.md>) · [manifest.json](<../evidence/table-editing-2026-10-24/manifest.json>)
- 원래 기록: `SCOPED_TABLE_FIX_AUTOMATED_2026_10_24`

</details>

<details id="g122">
<summary>G122 · 표 계산 결과 자릿수·실제 셀 주소·원자적 적용</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 정수·소수1/2자리와 쉼표 설정을 독립 적용하고 실제 셀 row/col을 사용한다. 계산·결과 대체 실패와 라우터 거절 시 성공으로 닫지 않으며 snapshot rollback.
- 다음 작업: 이 세부 수정의 자동 검증 완료. 한글 직접 비교와 상위 기능 전체 범위·Agent 연결은 별도.
- 상위 항목: [B167](<08-tables.md#b167>) 계산식
- 근거: [140-table-editing-followup.md](<../140-table-editing-followup.md>) · [manifest.json](<../evidence/table-editing-2026-10-24/manifest.json>)
- 원래 기록: `SCOPED_TABLE_FIX_AUTOMATED_2026_10_24`

</details>

<details id="g123">
<summary>G123 · 표·셀 크기 대화상자의 오래된 대상 거절</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 문서·버전·선택이 바뀐 속성창은 원본에 쓰기 전 거절. 무변경/취소 정밀도 보존, 정상40mm 적용·undo/redo·HWP/HWPX 재열기.
- 다음 작업: 이 세부 수정의 자동 검증 완료. 한글 직접 비교와 상위 기능 전체 범위·Agent 연결은 별도.
- 상위 항목: [B153](<08-tables.md#b153>) 셀 속성
- 근거: [140-table-editing-followup.md](<../140-table-editing-followup.md>) · [manifest.json](<../evidence/table-editing-2026-10-24/manifest.json>)
- 원래 기록: `SCOPED_TABLE_FIX_AUTOMATED_2026_10_24`

</details>

<details id="g125">
<summary>G125 · 쪽 배치와 표 셀 넘침 검사</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 편집기가 배치한 일반·중첩 표 글줄의 셀과 종이 경계, 다음 쪽 제목, 결과에서 문단과 셀로 이동.
- 다음 작업: 일반 본문·표 셀·확인된 본문 사각 글상자의 원문을 쪽 배치와 대조한다. HWP·HWPX에서 종이 밖 글상자를 표와 구분하고 원본을 보존한 채 실제 글상자 글자 위치로 이동했다. 실제 로컬 Qwen의 읽기 전용 답도 검사 문구와 대조했다. Chrome 일반 인쇄의 HWP·HWPX 한 쪽에서 같은 글상자 문구가 종이 경계를 넘고 종이 밖 픽셀이 잘리는 것을 확인했다. 편집 화면과 인쇄의 글자 폭 계산이 달라 처음 경계를 넘는 문구는 달랐다. 실제 로컬 Qwen의 쪽 검사와 편집기 주소가 일치했다. 독립 한글과 인쇄 장치, 그 밖의 특수 영역은 남았다. 같은 투영 주소를 가진 꼬리말 표의 글줄이 본문 셀 경계 초과로 표시되는 문제를 수정했다. Chrome의 HWP·HWPX 대조 네 건에서 잘못된 이동 버튼이 사라지고 실제 본문 중첩 셀로 이동했다. 본문 주소가 확인되지 않는 머리말·꼬리말과 미주는 부분 검사로 표시했다. 검사와 이동 후에도 원본 파일이 유지됐다. 오른쪽 중첩 표 캡션이 일부 잘릴 때 종이 경계 검사에 위치를 표시한다. 공식 246 r2의 HWP·HWPX에서 여섯 경우를 대조하고 확인한 캡션 첫 글자로 이동했다. 쪽 배치만 요청하면 공식 246 r3의 Qwen이 본문 없이 검사 도구를 사용해 두 형식의 확인된 쪽 번호와 결과를 답했다. 일반 본문 표의 오른쪽 캡션이 종이 경계에 걸리면 표 프레임과 원문, 캐럿, 클릭 위치가 같은 캡션을 가리킬 때 이동 위치를 표시한다. 253의 HWP·HWPX 여섯 경우와 기존 중첩 표 여섯 경우를 대조했다. 253 HWP·HWPX에서 반복 제목의 2쪽 경고를 고르면 실제 가시 제목을 확인한 4건에서 같은 쪽과 셀로 이동한다. 확인 불가 두 건은 이동을 거절했다. 원본과 기존 경고는 유지했다. 공식 253 r19 Chrome에서 공개 쪽 배치 검사 경고의 실제 클릭 8건을 확인했다. 2쪽 캐럿과 스크롤, 확인 불가 경고의 이동 차단과 원본을 대조했다.
- UI 명령: `ext:jueony-layout-diagnostics`
- Agent 명령: `inspect_layout`
- 근거: [145-ieumoffice-implementation.md](<../145-ieumoffice-implementation.md>) · [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [layout-coverage.tap](<../evidence/parallel-implementation-2026-11-22/layout-coverage.tap>) · [textbox-layout.json](<../evidence/parallel-implementation-2026-11-22/textbox-layout.json>) · [textbox-layout-diagnostic-print-236.json](<../evidence/parallel-implementation-2026-11-22/textbox-layout-diagnostic-print-236.json>) · [layout-report-special-owner-chrome-239.json](<../evidence/parallel-implementation-2026-11-22/layout-report-special-owner-chrome-239.json>) · [nested-caption-paper-layout-chrome-246.json](<../evidence/parallel-implementation-2026-11-22/nested-caption-paper-layout-chrome-246.json>) · [root-table-right-caption-layout-253.json](<../evidence/parallel-implementation-2026-11-22/root-table-right-caption-layout-253.json>) · [strict-render-redo-repeated-title-draft-253.json](<../evidence/parallel-implementation-2026-11-22/strict-render-redo-repeated-title-draft-253.json>)
- 원래 기록: `SCOPED_IEUM_FOLLOWUP_2026_11_21;PARALLEL_REVIEW_2026_11_22;CONTINUED_2026_11_22;CHROME_PRINT_TEXTBOX_GEOMETRY_AND_QWEN_2026_11_23;SPECIAL_OWNER_LAYOUT_REPORT_CHROME_239_2026_11_23;NESTED_CAPTION_PAPER_AND_LAYOUT_ONLY_QWEN_246_2026_11_23;ROOT_TABLE_RIGHT_CAPTION_PAPER_OVERFLOW_253_2026_11_23;REPEATED_TITLE_OVERFLOW_REPORTED_PAGE_253_2026_11_23;REPEATED_TITLE_OVERFLOW_CHROME_253_R19_2026_11_23`

</details>

<details id="g132">
<summary>G132 · 중첩 표의 단일 행 셀 병합과 분할</summary>

- 종류: 실행 작업 · 우선순위: P2.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: HWP/HWPX 좁은 가로 범위의 기존 너비, 문단·글자·이웃 보존과 재열기·되돌림.
- 다음 작업: 세로 병합과 필드·복합 셀, 한글 직접 비교가 남았다.
- 근거: [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>)
- 원래 기록: `SCOPED_IEUM_FOLLOWUP_2026_11_21`

</details>

## 함께 보는 기능

- [파일·저장·복구·형식 보존](<05-files-storage-recovery.md>)
- [머리말·각주·필드·책갈피](<10-headers-notes-fields.md>)
- [그림·도형·글상자·수식·개체](<11-objects.md>)

이 파일은 자동 생성한다. 상태는 [CSV](<../jueony-work-checklist.csv>)에서, 기능 배치는 [분류 원본](<../checklist-features.json>)에서 수정한다.
