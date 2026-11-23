# 상태 저장·환경·선택 복원

[← 종합 진행 현황](<../jueony-progress.md>) · [전체 검색](<../jueony-work-checklist.html>) · [완료 규칙](<../97-master-work-checklist.md>)

문서·환경·세션의 저장 수명, 커서·선택·스크롤·탭·복구와 재시작.

## 진행 요약

실행 작업 **21개**, 상위 범위 **33개**. CSV의 기록을 기능별로 표시한 문서다.

| 구분 | 실행 작업 | 상위 범위 |
| :--- | :---: | :---: |
| 구현 | 완료 16/21 · 부분 5 | 완료 4/33 · 부분 6 · 재점검 23 |
| 검증 | 완료 0/21 · 부분 21 | 완료 0/33 · 부분 33 |
| Agent 연결 | 연결 🟢 **1/1** · 부분 0 · 해당 없음 20 | 해당 없음 33 |

☑ 완료/연결 · ◐ 부분 · ☐ 대기 · ? 재점검 · — 해당 없음. 검증 완료에는 필요한 한글 직접 비교도 포함한다. 구현 완료만으로 세 축 완료가 되지 않는다.

상위 범위는 세 축 완료 **0/33개**다. 세부 작업 완료 수와 분리해서 읽는다.

## 먼저 할 일

- **구현** [N014](<13-state-and-preferences.md#n014>) **글상자 내부 커서·선택 복원** — HWP·HWPX의 회전 글상자와 캡션이 달린 최상위 사각형 글상자 본문에서 Unicode 커서와 역방향 선택을 복원했다. 실제 Chrome에서 재실행·탭 전환·한글 조합 입력을 포함한 12건을 통과했다. 일반 표의 비보호·비병합 셀 안 사각형 글상자에서도 HWP·HWPX 재실행과 탭 전환 뒤 커서와 정·역방향 선택을 복원했다. 같은 내용의 형제 셀은 거절했다. 한 행 표에서 두 칸을 가로 병합한 일반 셀의 사각형 글상자도 복원한다. HWP·HWPX에서 실제 역방향 드래그와 Chrome 재실행 후 문단·앵커·좌표·저장본을 대조했다. 같은 쪽 안에서 두 행을 세로 병합한 일반 셀 글상자도 복원한다. HWP·HWPX의 한 열과 두 열 사례에서 역방향 선택, 탭 왕복과 Chrome 재실행 뒤 같은 경계와 원본·복구 바이트를 확인했다. 세 행 이상 병합, 셀 글상자 캡션, 더 깊은 표·특수 그룹과 독립 한글 비교가 남았다. 평면 2열 표에서 반대 열의 세 셀과 두 행 경계가 독립 확인되면 세 행 병합 글상자 선택도 복원한다. 신규 HWP·HWPX 네 건과 기존 양성 여섯 건의 탭·Chrome 재실행을 검증했다. 누락·잘림·보호·중첩·한 열 전체 병합은 거절했다. 243 기본 Chrome으로 네 행을 세로 병합한 셀의 글상자 선택을 HWP·HWPX의 좌우 배치 네 건에서 복원했다. 독립 열의 네 셀과 세 경계를 대조했다. 독립 열이나 셀이 빠진 경우, 보호·다쪽·중첩·전경 가림 열두 건을 거절했다. 최초 저장 뒤 탭 전환과 새 프로세스의 연결 파일 바이트는 유지됐다. 일반 사각 글상자의 자동 줄바꿈 다음 줄 첫 캐럿을 같은 줄로 복원한다. 253 HWP·HWPX에서 역방향 선택과 복원 도중 검사 실패 뒤 기존 시각 위치·원본 보존 및 재시도를 확인했다.
- **구현** [N015](<13-state-and-preferences.md#n015>) **다중 개체·그룹 선택 복원** — HWP·HWPX에서 본문 도형 또는 그룹과 수식·그림을 함께 선택한 순서와 활성 개체가 실제 Chrome 재실행 후 복원됐다. 그룹 하위 내용이나 문서가 바뀌면 거절한다. 한 쪽의 단일 일반 표 개체는 문서 저장 구조와 셀 속성, 화면 경계를 대조해 복원한다. HWP·HWPX에서 셀 채우기나 뒤 본문이 바뀌면 이전 선택을 거절했다. 이 범위의 구형 표 선택 지문은 문자만 대조했으므로 복원하지 않는다. 다쪽 문서와 두 표의 기존 복원도 두 형식에서 확인했다. 중첩 영역의 혼합·OLE 선택과 다른 표 유형의 강화된 대조는 남았다. 한 구역에서 두 쪽에 걸쳐 12행×2열 일반 표가 행 단위로 나뉘는 HWP·HWPX를 검증했다. Chrome을 다시 시작해 두 쪽의 선택 표시를 복원했다. 첫 쪽이 같아도 둘째 쪽 셀의 채우기·텍스트·보호나 이전 지문이 달라지면 선택을 거절했다. 기존 캐럿과 리비전, 원본·복구본을 대조했다. 244 Chrome에서 일반 14행×2열 표가 세 쪽에 나뉜 HWP·HWPX의 선택 표식과 파일 바이트를 새 프로세스에서 확인했다. 앞 두 쪽이 같아도 마지막 쪽의 값·채우기·보호가 바뀌거나 이전 지문이면 기존 선택을 거절했다. 거절한 여덟 건의 포커스와 파일을 대조했다. 공식 253 엔진을 사용한 격리 검사에서 네 쪽 평면 표의 조각과 논리 셀을 검증했다. 저장·재열기에서 같은 표의 선택 지문을 복원하고 마지막 쪽의 값·채우기·높이·보호, 조각과 소유자 변형을 거절했다. 세 쪽의 기존 지문은 유지했다. 공식 253 r3 소스의 네이티브 복원 검사 10건을 통과했다. 원본과 변형을 포함한 합성 12파일을 다시 열어 준비를 확인했고 이 범위의 실제 Chrome 복원 확인은 승인 대기다.
- **구현** [N016](<13-state-and-preferences.md#n016>) **미주·나머지 특수 영역 선택 복원** — HWP·HWPX의 본문·최상위 셀·중첩 병합 셀에서 이모지를 포함한 누름틀 부분 선택을 저장한다. Chrome 재실행 뒤 정·역방향 12건에서 선택과 저장 바이트를 대조했고, 원래 필드 값이 바뀐 선택은 거절했다. 셀 안 미주를 실제 표 경로로 조판하고 구역 끝과 문서 끝에 배치한다. HWP·HWPX의 독립 표와 중첩 형제에서 서로 다른 미주 좌표와 저장 바이트를 확인했다. 엔진은 그려진 미주 본문의 클릭 좌표와 원본 셀의 전체 경로를 대조하고 해당 미주 문단과 소유 정보를 조회한다. 공식 엔진의 HWP·HWPX 셀 미주 삽입·삭제 4건과 보호 셀 거절 2건을 통과했다. Chrome에서 셀 미주 본문을 클릭해도 기존 본문 커서와 선택이 보존됐다. 두 구역 문서에서 본문 미주 편집 직후 구역 끝·문서 끝 화면과 재열기 결과가 일치했다. HWP·HWPX의 구역 끝·문서 끝에서 중첩 표 셀 미주의 정·역방향 선택을 만들고 새로고침과 탭 전환 뒤 역방향 선택을 복원했다. 형제 미주의 앵커를 분리했고, 선택을 벗어난 뒤 도착한 조합 입력으로부터 본문을 보호했다. 미주의 포커스와 앵커를 표시하고 검증된 한 줄 범위를 강조한다. 미주 선택 중에는 AI에 본문의 현재 구역을 넘기지 않는다. HWPX의 구역 끝·문서 끝에서 Studio 입력, 한 글자 삭제와 되돌리기·다시 실행, 저장·재열기를 검증했다. HWP의 간격 값 다섯 가지에서 단일 표 뒤 문단의 편집 직후와 재열기 배치가 일치했다. 중첩 표 HWP에서도 미주 편집, 실행 취소·다시 실행과 저장·재열기를 검증했다. 세 열 표에서 저장 배치 보존에 실패한 편집은 원본·커서·실행 이력에 영향을 주기 전에 거절했다. 마우스 드래그로 같은 미주 안에서 범위를 선택하고 형제 셀의 범위는 건드리지 않는다. 조합 중 문서를 수정하지 않고, 시작한 미주의 위치와 내용이 일치할 때 확정한 문자열을 한 번 적용한다. Chrome의 조합 이벤트와 신뢰된 확정 이벤트 모델링을 별도로 검사했다. 같은 미주의 검증된 여러 줄을 최대 두 쪽까지 강조한다. 세 쪽에 걸치거나 끝점이 종이 밖으로 벗어나면 범위 채우기를 생략하고 보이는 끝점만 표시한다. 공식 234 빌드의 HWP·HWPX에서 정·역방향 선택, 형제 미주 분리와 바깥 끝점의 숨김을 확인했다. HWP에서 변환한 HWPX의 저장 줄 정보가 없는 일반 본문을 편집한 뒤에도 미주 좌표가 재열기와 일치했다. 두 쪽 범위는 렌더 트리를 재사용하고 공식 234와 동일한 좌표를 유지했다. 실제 Windows 한글 조합 확정과 독립 한글 비교가 남았다. 238 HWP·HWPX Chrome 여섯 건에서 같은 미주의 연속 세 쪽 범위를 정·역방향으로 표시했다. 네 쪽과 잘린 끝점은 표시를 거절했고 이웃 셀로 이동할 때 선택이 초기화됐다. 실제 Chrome 재실행 검증 여덟 건에서 HWP·HWPX의 정·역방향과 세 쪽 표시를 복원했다. 네 쪽과 잘린 끝점은 실제 화면에서도 범위색을 표시하지 않았다. 같은 쪽에 있는 두 인접 본문 미주의 소유자를 대조해 커서와 문단 간 선택을 복원한다. 격리 엔진에서 HWP·HWPX의 네이티브 12건과 Chrome 재기동 4건을 확인했다. 이웃의 원문·서식 변경이나 다른 쪽에 놓인 범위의 복원은 거절했다. 공식 247 엔진에서도 네이티브 12건과 Chrome 재시작 4건을 재확인했다. HWP·HWPX 재열기 뒤 일반·중첩 표 또는 바깥 표가 잠겼으면 전체 누름틀 선택을 복원하지 않는다. 네 대조에서 커서와 원본 바이트를 유지하고 잠금 없는 기존 북마크도 확인했다.

## 기능별 작업표

관련된 상위 기능과 실행 작업을 함께 묶었다. 각 표는 최대 8개 항목이며, 완료된 항목도 같은 표에 유지한다. ID를 누르면 아래의 완료조건·근거로 이동한다. **범위** 행은 상위 점검, **작업** 행은 실행 작업으로 중복 집계하지 않는다.

- [상태 저장 · 상위 기능 점검 (1)](<#work-1>)
- [상태 저장 · 상위 기능 점검 (2)](<#work-2>)
- [상태 저장 · 상위 기능 점검 (3)](<#work-3>)
- [상태 저장 · 상위 기능 점검 (4)](<#work-4>)
- [사용자 대표 글꼴 세트](<#work-5>)
- [최근 글꼴 표시 여부/개수](<#work-6>)
- [스타일 작업 창 열림](<#work-7>)
- [본문/표/개체 선택과 모드](<#work-8>)
- [일반 undo/redo](<#work-9>)
- [상태 저장 · 독립 실행 작업 (1)](<#work-10>)
- [상태 저장 · 독립 실행 작업 (2)](<#work-11>)

<a id="work-1"></a>

### 상태 저장 · 상위 기능 점검 (1)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [S001](<13-state-and-preferences.md#s001>) · 범위 | 본문/글자·문단/스타일/목록 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S002](<13-state-and-preferences.md#s002>) · 범위 | 용지/여백/구역/머리말/다단 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S003](<13-state-and-preferences.md#s003>) · 범위 | 표/개체/필드/자산 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S004](<13-state-and-preferences.md#s004>) · 범위 | 문서 속성/보호/양식 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S005](<13-state-and-preferences.md#s005>) · 범위 | 새 문서 편집용지/스타일/개요 기본값 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [S008](<13-state-and-preferences.md#s008>) · 범위 | IME/자동교정/사전 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S009](<13-state-and-preferences.md#s009>) · 범위 | 테마/스킨 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S010](<13-state-and-preferences.md#s010>) · 범위 | 기본/서식 도구 상자 | ? 재점검 | ◐ 부분 | — 해당 없음 |

<a id="work-2"></a>

### 상태 저장 · 상위 기능 점검 (2)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [S012](<13-state-and-preferences.md#s012>) · 범위 | 문단/조판 부호/짤림 보기 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S013](<13-state-and-preferences.md#s013>) · 범위 | 격자/안내선/보기색 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S014](<13-state-and-preferences.md#s014>) · 범위 | 쪽/폭 맞춤 모드 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [S015](<13-state-and-preferences.md#s015>) · 범위 | 숫자 확대율 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [S016](<13-state-and-preferences.md#s016>) · 범위 | 쪽 배열/이동 방향 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S017](<13-state-and-preferences.md#s017>) · 범위 | 커서/현재 쪽/스크롤 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [S019](<13-state-and-preferences.md#s019>) · 범위 | 사용자 단축키 프로필 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S020](<13-state-and-preferences.md#s020>) · 범위 | 그림 비율 유지/PDF 안내 | ? 재점검 | ◐ 부분 | — 해당 없음 |

<a id="work-3"></a>

### 상태 저장 · 상위 기능 점검 (3)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [S021](<13-state-and-preferences.md#s021>) · 범위 | 대화상자 나머지 탭/값/단위 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S022](<13-state-and-preferences.md#s022>) · 범위 | 최근 문서/폴더/형식 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S023](<13-state-and-preferences.md#s023>) · 범위 | 열린 탭 순서/활성 문서 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S024](<13-state-and-preferences.md#s024>) · 범위 | 창 위치/최대화/DPI | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S025](<13-state-and-preferences.md#s025>) · 범위 | 업무 패널 분할 크기 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S026](<13-state-and-preferences.md#s026>) · 범위 | 복구 enabled/interval/idle 설정 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S027](<13-state-and-preferences.md#s027>) · 범위 | 복구 bytes/dirty/updatedAt | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S028](<13-state-and-preferences.md#s028>) · 범위 | 원본 handle/hash/revision | ? 재점검 | ◐ 부분 | — 해당 없음 |

<a id="work-4"></a>

### 상태 저장 · 상위 기능 점검 (4)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [S030](<13-state-and-preferences.md#s030>) · 범위 | AI 요청 receipt | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S031](<13-state-and-preferences.md#s031>) · 범위 | 인쇄/PDF 옵션/장치 | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [S032](<13-state-and-preferences.md#s032>) · 범위 | workspace/chat/folders/models/runs/macros/agent options | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [S033](<13-state-and-preferences.md#s033>) · 범위 | 날짜/시간 마지막 성공 형식 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-5"></a>

### 사용자 대표 글꼴 세트

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [S006](<13-state-and-preferences.md#s006>) · 범위 | 사용자 대표 글꼴 세트 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [G116](<13-state-and-preferences.md#g116>) · 작업 | 대표 글꼴 설정 실패·동시 변경 보존 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-6"></a>

### 최근 글꼴 표시 여부/개수

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [S007](<13-state-and-preferences.md#s007>) · 범위 | 최근 글꼴 표시 여부/개수 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [G112](<13-state-and-preferences.md#g112>) · 작업 | 최근 글꼴 목록과 표시 옵션 저장 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-7"></a>

### 스타일 작업 창 열림

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [S011](<13-state-and-preferences.md#s011>) · 범위 | 스타일 작업 창 열림 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [G111](<13-state-and-preferences.md#g111>) · 작업 | 리본·스타일 창 환경과 중첩 보기 복원 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-8"></a>

### 본문/표/개체 선택과 모드

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [S018](<13-state-and-preferences.md#s018>) · 범위 | 본문/표/개체 선택과 모드 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [N014](<13-state-and-preferences.md#n014>) · 작업 | 글상자 내부 커서·선택 복원 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [N015](<13-state-and-preferences.md#n015>) · 작업 | 다중 개체·그룹 선택 복원 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [N016](<13-state-and-preferences.md#n016>) · 작업 | 미주·나머지 특수 영역 선택 복원 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [G091](<13-state-and-preferences.md#g091>) · 작업 | Rectangle 글상자 커서·선택·미저장 재시작 복원 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G099](<13-state-and-preferences.md#g099>) · 작업 | 머리말·본문 각주의 소유·서식 지문과 재시작 복원 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-9"></a>

### 일반 undo/redo

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [S029](<13-state-and-preferences.md#s029>) · 범위 | 일반 undo/redo | ? 재점검 | ◐ 부분 | — 해당 없음 |
| [N018](<13-state-and-preferences.md#n018>) · 작업 | undo/redo 이력의 재실행 지속 정책 | ◐ 부분 | ◐ 부분 | — 해당 없음 |

<a id="work-10"></a>

### 상태 저장 · 독립 실행 작업 (1)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G025](<13-state-and-preferences.md#g025>) · 작업 | 숫자 배율·쪽/폭 맞춤 복원 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G026](<13-state-and-preferences.md#g026>) · 작업 | 활성 문서 스크롤 복원 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G027](<13-state-and-preferences.md#g027>) · 작업 | 본문 커서·역방향 선택 복원 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G028](<13-state-and-preferences.md#g028>) · 작업 | 표 셀 커서·F5 셀 블록 복원 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G029](<13-state-and-preferences.md#g029>) · 작업 | 중첩 셀 경로의 선택 복원 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G030](<13-state-and-preferences.md#g030>) · 작업 | 본문 그림 선택 복원 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G031](<13-state-and-preferences.md#g031>) · 작업 | 머리말/꼬리말 선택·본문 복귀 위치 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G032](<13-state-and-preferences.md#g032>) · 작업 | 본문 각주 선택 복원 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-11"></a>

### 상태 저장 · 독립 실행 작업 (2)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G033](<13-state-and-preferences.md#g033>) · 작업 | 용지·글꼴 기본값은 새 문서에만 적용 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G034](<13-state-and-preferences.md#g034>) · 작업 | 환경 백업 JSON과 버전/손상 보호 | ☑ 완료 | ◐ 부분 | — 해당 없음 |
| [G035](<13-state-and-preferences.md#g035>) · 작업 | 문서 bytes·dirty의 미저장 workspace 복원 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [N017](<13-state-and-preferences.md#n017>) · 작업 | 전체 환경의 한글 기본값·저장 수명 실측 | ◐ 부분 | ◐ 부분 | — 해당 없음 |

## 항목별 완료조건·근거

각 항목은 펼쳐서 읽는다. 상태와 근거는 CSV에서 관리한다.

<details id="s001">
<summary>S001 · 본문/글자·문단/스타일/목록</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: document; 소유: WASM; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 실제 한글 두 형식 재열기로 보존 확인 필요
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S01;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s002">
<summary>S002 · 용지/여백/구역/머리말/다단</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: document/section; 소유: WASM; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: REF-NEWPAPER;현재 문서와 새 문서 기본값 구분
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S02;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s003">
<summary>S003 · 표/개체/필드/자산</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: document; 소유: WASM; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 참조·anchor·이미지 보존은 독립 재열기 필요
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S03;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s004">
<summary>S004 · 문서 속성/보호/양식</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: document/user 구분 필요; 소유: WASM/host; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 읽기전용·암호 문서 원본 보존 추가 실사
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S04;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s005">
<summary>S005 · 새 문서 편집용지/스타일/개요 기본값</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user template;기존 문서 제외; 소유: document-defaults/new document generator; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 용지/여백/글꼴/크기 구현;스타일/개요 템플릿 및 한글 실측은 후속
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S05;PARTIAL_IMPLEMENTED_TESTED;BLOCKED_REFERENCE`

</details>

<details id="s006">
<summary>S006 · 사용자 대표 글꼴 세트</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile; 소유: UserSettingsService; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 대표 글꼴 설정의 오류·재시도·충돌·재시작 및 문서 적용 자동 검사 완료. 한글 기본값·전체 수명 비교 남음.
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [139-basic-editor-parallel-plan.md](<../139-basic-editor-parallel-plan.md>)
- 원래 기록: `S06;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s007">
<summary>S007 · 최근 글꼴 표시 여부/개수</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile; 소유: UserSettingsService; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 최근 사용 글꼴 목록·표시 개수·교차 문서·재시작·실패 보존 자동 검사 완료. 한글 기본값과 전체 문맥 비교 남음.
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [139-basic-editor-parallel-plan.md](<../139-basic-editor-parallel-plan.md>)
- 원래 기록: `S06;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s008">
<summary>S008 · IME/자동교정/사전</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: OS/user/document 구분 필요; 소유: OS/Studio; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: OS 입력기와 엔진 자동교정 분리 후 실사
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S07;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s009">
<summary>S009 · 테마/스킨</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile; 소유: UserSettingsService/boot; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: REF-OPTIONS;S-001;S-002
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S08;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s010">
<summary>S010 · 기본/서식 도구 상자</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile 가정;기준 관찰 필요; 소유: UserSettingsService; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: S-001;설정값 존재와 화면 적용 구분
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S08;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s011">
<summary>S011 · 스타일 작업 창 열림</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile 가정;기준 관찰 필요; 소유: chrome-2024; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 패널·리본·교차 탭 동기화·설정 교환 자동 검사 완료. 한글 전체 작업 창 수명 비교 남음.
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [139-basic-editor-parallel-plan.md](<../139-basic-editor-parallel-plan.md>)
- 원래 기록: `S08;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s012">
<summary>S012 · 문단/조판 부호/짤림 보기</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile 가정;기준 관찰 필요; 소유: UserSettingsService/WASM view; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: S-001;S-002
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S09;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s013">
<summary>S013 · 격자/안내선/보기색</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: REFERENCE_PENDING; 소유: Studio; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 범위 미확정
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S09;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s014">
<summary>S014 · 쪽/폭 맞춤 모드</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: recovered document session;참조 동작은 관찰 대기; 소유: document-view/viewport; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 실제 한글의 문서별/사용자별 배율 수명 대조
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S10;IMPLEMENTED_TESTED;BLOCKED_REFERENCE`

</details>

<details id="s015">
<summary>S015 · 숫자 확대율</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: recovered document session;참조 동작은 관찰 대기; 소유: document-view/viewport; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 실제 한글의 문서별/사용자별 배율 수명 대조
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S10;IMPLEMENTED_TESTED;BLOCKED_REFERENCE`

</details>

<details id="s016">
<summary>S016 · 쪽 배열/이동 방향</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile 현재 구현;기준 관찰 필요; 소유: UserSettingsService; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: S-001;S-002
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S10;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s017">
<summary>S017 · 커서/현재 쪽/스크롤</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: 문서 세션;수명 기준 관찰 필요; 소유: preferences document-view/session-cursor/journal facade;rhwp adapter; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 본문/평면·중첩 셀/블록/표·그림 개체/머리말·꼬리말/본문 각주 선택과 viewport 재실행 검수. 단일 구역 일반 본문 HWPX 파일 캐럿 읽기/쓰기와 안전 저장도 검증(60번 문서). 다중 구역·중첩 목록의 파일 캐럿·글상자·다중/그룹 개체·일부 특수 영역과 한글 상태 수명 비교는 남음.
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S11;PARTIAL_IMPLEMENTED_TESTED;REFERENCE_PENDING`

</details>

<details id="s018">
<summary>S018 · 본문/표/개체 선택과 모드</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: 문서 세션;수명 기준 관찰 필요; 소유: preferences facade / rhwp session-cursor adapter; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 본문/평면·중첩 셀/블록/표·그림 개체/머리말·꼬리말/본문 각주 선택과 viewport 재실행 검수. 글상자·다중/그룹 개체·일부 특수 영역과 한글 상태 수명 비교는 남음.; 이번 좁은 하위 범위만 구현, 전체 옵션/한글 검증은 미완료.
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [104-parallel-editor-integration.md](<../104-parallel-editor-integration.md>)
- 원래 기록: `S12;PARTIAL_IMPLEMENTED_TESTED;REFERENCE_PENDING`

</details>

<details id="s019">
<summary>S019 · 사용자 단축키 프로필</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile; 소유: shortcut installer; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 정의 존재와 사용자 프로필 기능 구분
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S13;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s020">
<summary>S020 · 그림 비율 유지/PDF 안내</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile 현재 구현;명령별 관찰 필요; 소유: UserSettingsService; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: S-001;S-002
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S14;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s021">
<summary>S021 · 대화상자 나머지 탭/값/단위</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: 명령마다 관찰 필요; 소유: 각 dialog; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 미검증 항목을 임의로 영구보존하지 않음
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S14;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s022">
<summary>S022 · 최근 문서/폴더/형식</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user/document 구분 필요; 소유: history/host/shell; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 복원 파일 handle 없음;S-005
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S15;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s023">
<summary>S023 · 열린 탭 순서/활성 문서</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: workspace 추가상태+Hancom 기준 관찰; 소유: shell/WorkspaceStore; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: S-006;getAll key 순서이며 생성/정렬 순서 필드 없음
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S16;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s024">
<summary>S024 · 창 위치/최대화/DPI</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: desktop profile; 소유: launcher/browser host; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 브라우저 및 OS 보존 여부 실제 런처 검사 필요
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S17;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s025">
<summary>S025 · 업무 패널 분할 크기</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: workspace/app 추가상태; 소유: shell/pane-layout; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 한글 대응 아닌 Jueony 추가 상태
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S17;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s026">
<summary>S026 · 복구 enabled/interval/idle 설정</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile; 소유: UserSettingsService/autosaveManager; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: shell의 1.4초 workspace snapshot은 이 설정과 별도;S-007
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S18;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s027">
<summary>S027 · 복구 bytes/dirty/updatedAt</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: workspace/document; 소유: shell/WorkspaceStore; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: S-008;S-009;S-010
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S19;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s028">
<summary>S028 · 원본 handle/hash/revision</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: document session; 소유: save-guard/editor bridge; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: S-005;재실행 후 재연결 미지원
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S19;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s029">
<summary>S029 · 일반 undo/redo</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: engine document session;수명 관찰 필요; 소유: WASM; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: Chrome에서 프로세스 재시작 시 문서를 복구하고 live undo 이력을 비웠다. 한 화면에서 HWP·HWPX의 검증된 저장과 AI 요청 한 건의 되돌리기·다시 실행을 확인했다. 일반 명령 전체의 한글 비교가 남았다.
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-save-table-frames.mjs](<../../apps/editor/scripts/verify-save-table-frames.mjs>)
- 원래 기록: `S20;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s030">
<summary>S030 · AI 요청 receipt</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: workspace/chat 기록+현재 session; 소유: shell/agent; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 기록 보존과 실행 가능성 분리
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S20;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s031">
<summary>S031 · 인쇄/PDF 옵션/장치</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ? 재점검 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: document/user/driver; 소유: browser print/Studio; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 프린터 설치/한글 비교 필요한 외부 의존
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S21;STATIC_AUDIT;BLOCKED_REFERENCE`

</details>

<details id="s032">
<summary>S032 · workspace/chat/folders/models/runs/macros/agent options</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 저장 범위: Jueony app profile; 소유: WorkspaceStore; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 검색/검토 단계 및 workspace별 반복 작업 복원 검사 통과;일반 도구 journal crash 복원은 후속
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S22;IMPLEMENTED_TESTED;JUEONY_SPECIFIC`

</details>

<details id="s033">
<summary>S033 · 날짜/시간 마지막 성공 형식</summary>

- 종류: 상태 수명 상위 항목 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 저장 범위: user profile / app origin; 소유: browser calendar-format-preference adapter; 한글과 같은 기본값/저장·복원/초기화 정책까지 확인.
- 다음 작업: 한글의 저장 시점/형식 종류/재실행 정책을 대조
- 근거: [editor-state-contract.csv](<../editor-state-contract.csv>) · [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `S23;IMPLEMENTED_TESTED_REFERENCE_PENDING`

</details>

<details id="g025">
<summary>G025 · 숫자 배율·쪽/폭 맞춤 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 문서별 보기 상태; 실제 한글 수명 비교 남음
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [28-continuation-implementation.md](<../28-continuation-implementation.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g026">
<summary>G026 · 활성 문서 스크롤 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 최종 화면 높이 확정 뒤 복원
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g027">
<summary>G027 · 본문 커서·역방향 선택 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 문맥·문서 버전 검사와 오래된 선택 거절
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [38-paragraph-selection-state-result.md](<../38-paragraph-selection-state-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g028">
<summary>G028 · 표 셀 커서·F5 셀 블록 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 지원 셀 주소·범위·구조 확인
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [38-paragraph-selection-state-result.md](<../38-paragraph-selection-state-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g029">
<summary>G029 · 중첩 셀 경로의 선택 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 검증된 중첩 경로; 모든 중첩 원본 제외
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g030">
<summary>G030 · 본문 그림 선택 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 자산 hash·문맥 검사; 다중/그룹 선택 제외
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g031">
<summary>G031 · 머리말/꼬리말 선택·본문 복귀 위치</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 지원 story 선택과 포커스 복원
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g032">
<summary>G032 · 본문 각주 선택 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 검증된 각주 문맥; 모든 특수 영역 제외
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g033">
<summary>G033 · 용지·글꼴 기본값은 새 문서에만 적용</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 기존 파일·복구 문서·dirty 유지
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [28-continuation-implementation.md](<../28-continuation-implementation.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g034">
<summary>G034 · 환경 백업 JSON과 버전/손상 보호</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NA**.
- 완료 범위: 기록된 설정 교환·부분 저장 실패 복원 범위
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [47-remaining-editor-implementation.md](<../47-remaining-editor-implementation.md>) · [basic-text-browser.json](<../evidence/remaining-editor-2026-10-13/basic-text-browser.json>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g035">
<summary>G035 · 문서 bytes·dirty의 미저장 workspace 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 실제 병합 결과·재시작 복원; 이력 영구 저장 제외
- 다음 작업: 정의한 범위 회귀 유지; 한글 비교 대기
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="n014">
<summary>N014 · 글상자 내부 커서·선택 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 단일 root Rectangle의 logical textbox story·다문단 정방향/역방향 선택·빈 문단 caret와 top-level group의 커서·선택을 exact owner/type/properties/geometry 및 공개 HWP/HWPX document graph fingerprint로 적용 전후 감사하고 restore readback과 cursor rollback을 확인한다.
- 다음 작업: HWP·HWPX의 회전 글상자와 캡션이 달린 최상위 사각형 글상자 본문에서 Unicode 커서와 역방향 선택을 복원했다. 실제 Chrome에서 재실행·탭 전환·한글 조합 입력을 포함한 12건을 통과했다. 일반 표의 비보호·비병합 셀 안 사각형 글상자에서도 HWP·HWPX 재실행과 탭 전환 뒤 커서와 정·역방향 선택을 복원했다. 같은 내용의 형제 셀은 거절했다. 한 행 표에서 두 칸을 가로 병합한 일반 셀의 사각형 글상자도 복원한다. HWP·HWPX에서 실제 역방향 드래그와 Chrome 재실행 후 문단·앵커·좌표·저장본을 대조했다. 같은 쪽 안에서 두 행을 세로 병합한 일반 셀 글상자도 복원한다. HWP·HWPX의 한 열과 두 열 사례에서 역방향 선택, 탭 왕복과 Chrome 재실행 뒤 같은 경계와 원본·복구 바이트를 확인했다. 세 행 이상 병합, 셀 글상자 캡션, 더 깊은 표·특수 그룹과 독립 한글 비교가 남았다. 평면 2열 표에서 반대 열의 세 셀과 두 행 경계가 독립 확인되면 세 행 병합 글상자 선택도 복원한다. 신규 HWP·HWPX 네 건과 기존 양성 여섯 건의 탭·Chrome 재실행을 검증했다. 누락·잘림·보호·중첩·한 열 전체 병합은 거절했다. 243 기본 Chrome으로 네 행을 세로 병합한 셀의 글상자 선택을 HWP·HWPX의 좌우 배치 네 건에서 복원했다. 독립 열의 네 셀과 세 경계를 대조했다. 독립 열이나 셀이 빠진 경우, 보호·다쪽·중첩·전경 가림 열두 건을 거절했다. 최초 저장 뒤 탭 전환과 새 프로세스의 연결 파일 바이트는 유지됐다. 일반 사각 글상자의 자동 줄바꿈 다음 줄 첫 캐럿을 같은 줄로 복원한다. 253 HWP·HWPX에서 역방향 선택과 복원 도중 검사 실패 뒤 기존 시각 위치·원본 보존 및 재시도를 확인했다.
- 상위 항목: [S018](<13-state-and-preferences.md#s018>) 본문/표/개체 선택과 모드
- 근거: [103-textbox-state-and-storage.md](<../103-textbox-state-and-storage.md>) · [verification-summary.json](<../evidence/parallel-editor-2026-10-15/verification-summary.json>) · [105-file-storage-preservation.md](<../105-file-storage-preservation.md>) · [verification-summary.json](<../evidence/state-storage-2026-10-16/verification-summary.json>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [session-textbox.ts](<../../apps/editor/src/adapters/rhwp/session-textbox.ts>) · [session-textbox.test.ts](<../../apps/editor/tests/session-textbox.test.ts>) · [session-textbox-owner-capability-n014.ts](<../../apps/editor/src/adapters/rhwp/session-textbox-owner-capability-n014.ts>) · [session-textbox-owner-capability-n014.test.ts](<../../apps/editor/tests/session-textbox-owner-capability-n014.test.ts>) · [session-textbox-studio-restore-n014.ts](<../../apps/editor/src/adapters/rhwp/session-textbox-studio-restore-n014.ts>) · [session-textbox-studio-restore-n014.test.ts](<../../apps/editor/tests/session-textbox-studio-restore-n014.test.ts>) · [textbox-selection-restore-n014-root-story.ts](<../../apps/editor/src/adapters/rhwp/textbox-selection-restore-n014-root-story.ts>) · [textbox-selection-restore-n014-root-story.test.ts](<../../apps/editor/tests/textbox-selection-restore-n014-root-story.test.ts>) · [verify-session-textbox.mjs](<../../apps/editor/scripts/verify-session-textbox.mjs>) · [captioned-textbox-restart.json](<../evidence/parallel-implementation-2026-11-22/captioned-textbox-restart.json>) · [captioned-textbox-native.json](<../evidence/parallel-implementation-2026-11-22/captioned-textbox-native.json>) · [table-textbox-coordinates.json](<../evidence/parallel-implementation-2026-11-22/table-textbox-coordinates.json>) · [cell-textbox-session-restart.json](<../evidence/parallel-implementation-2026-11-22/cell-textbox-session-restart.json>) · [horizontal-merged-cell-textbox-restart.json](<../evidence/parallel-implementation-2026-11-22/horizontal-merged-cell-textbox-restart.json>) · [two-row-vertical-merged-cell-textbox-236.json](<../evidence/parallel-implementation-2026-11-22/two-row-vertical-merged-cell-textbox-236.json>) · [three-row-vertical-merged-cell-textbox-236.json](<../evidence/parallel-implementation-2026-11-22/three-row-vertical-merged-cell-textbox-236.json>) · [four-row-vertical-cell-textbox-243.json](<../evidence/parallel-implementation-2026-11-22/four-row-vertical-cell-textbox-243.json>) · [root-textbox-wrap-position-253.json](<../evidence/parallel-implementation-2026-11-22/root-textbox-wrap-position-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;ROTATED_RECTANGLE_STATE_2026_11_08;FLIPPED_TEXTBOX_STATE_2026_11_09;TEXTBOX_OWNER_CAPABILITY_2026_11_09;TEXTBOX_STUDIO_RESTORE_2026_11_09;TOP_LEVEL_GROUP_RESTORE_2026_11_09;ROOT_TEXTBOX_RANGE_RESTORE_2026_11_09;SCOPED_CHECKLIST_COMPLETION_2026_11_21;GOAL_RESUMED_2026_11_22;HORIZONTAL_MERGED_CELL_TEXTBOX_RESTART_2026_11_23;BOUNDED_TWO_ROW_VERTICAL_MERGE_TEXTBOX_2026_11_23;THREE_ROW_VERTICAL_CELL_TEXTBOX_REOPEN_236_2026_11_23;FOUR_ROW_VERTICAL_CELL_TEXTBOX_243_2026_11_23;ROOT_TEXTBOX_WRAPPED_LINE_START_AFFINITY_253_2026_11_23`

</details>

<details id="n015">
<summary>N015 · 다중 개체·그룹 선택 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: top-level root vector shape 2~32개·중첩 group·embedded 이미지 2개 이상과 root 수식 단일 또는 2개 이상의 ordered selection에 더해 root 수식+embedded 이미지 혼합 2~32개 ordered selection·활성 개체·owner/root 주소·타입별 속성·payload SHA·host/document private SHA 지문·canonical 문서 지문을 검증해 복원한다.
- 다음 작업: HWP·HWPX에서 본문 도형 또는 그룹과 수식·그림을 함께 선택한 순서와 활성 개체가 실제 Chrome 재실행 후 복원됐다. 그룹 하위 내용이나 문서가 바뀌면 거절한다. 한 쪽의 단일 일반 표 개체는 문서 저장 구조와 셀 속성, 화면 경계를 대조해 복원한다. HWP·HWPX에서 셀 채우기나 뒤 본문이 바뀌면 이전 선택을 거절했다. 이 범위의 구형 표 선택 지문은 문자만 대조했으므로 복원하지 않는다. 다쪽 문서와 두 표의 기존 복원도 두 형식에서 확인했다. 중첩 영역의 혼합·OLE 선택과 다른 표 유형의 강화된 대조는 남았다. 한 구역에서 두 쪽에 걸쳐 12행×2열 일반 표가 행 단위로 나뉘는 HWP·HWPX를 검증했다. Chrome을 다시 시작해 두 쪽의 선택 표시를 복원했다. 첫 쪽이 같아도 둘째 쪽 셀의 채우기·텍스트·보호나 이전 지문이 달라지면 선택을 거절했다. 기존 캐럿과 리비전, 원본·복구본을 대조했다. 244 Chrome에서 일반 14행×2열 표가 세 쪽에 나뉜 HWP·HWPX의 선택 표식과 파일 바이트를 새 프로세스에서 확인했다. 앞 두 쪽이 같아도 마지막 쪽의 값·채우기·보호가 바뀌거나 이전 지문이면 기존 선택을 거절했다. 거절한 여덟 건의 포커스와 파일을 대조했다. 공식 253 엔진을 사용한 격리 검사에서 네 쪽 평면 표의 조각과 논리 셀을 검증했다. 저장·재열기에서 같은 표의 선택 지문을 복원하고 마지막 쪽의 값·채우기·높이·보호, 조각과 소유자 변형을 거절했다. 세 쪽의 기존 지문은 유지했다. 공식 253 r3 소스의 네이티브 복원 검사 10건을 통과했다. 원본과 변형을 포함한 합성 12파일을 다시 열어 준비를 확인했고 이 범위의 실제 Chrome 복원 확인은 승인 대기다.
- 상위 항목: [S018](<13-state-and-preferences.md#s018>) 본문/표/개체 선택과 모드
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [session-object-selection.ts](<../../apps/editor/src/adapters/rhwp/session-object-selection.ts>) · [object-selection-n015-single-equation.ts](<../../apps/editor/src/adapters/rhwp/object-selection-n015-single-equation.ts>) · [object-selection-n015-mixed-root.ts](<../../apps/editor/src/adapters/rhwp/object-selection-n015-mixed-root.ts>) · [object-selection-n015-single-equation.test.ts](<../../apps/editor/tests/object-selection-n015-single-equation.test.ts>) · [object-selection-n015-mixed-root.test.ts](<../../apps/editor/tests/object-selection-n015-mixed-root.test.ts>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-session-expansion.mjs](<../../apps/editor/scripts/verify-session-expansion.mjs>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [mixed-object-restart.json](<../evidence/parallel-implementation-2026-11-22/mixed-object-restart.json>) · [root-table-selection-fingerprint-236.json](<../evidence/parallel-implementation-2026-11-22/root-table-selection-fingerprint-236.json>) · [row-split-table-selection-241.json](<../evidence/parallel-implementation-2026-11-22/row-split-table-selection-241.json>) · [three-page-row-split-table-selection-244.json](<../evidence/parallel-implementation-2026-11-22/three-page-row-split-table-selection-244.json>) · [four-page-row-split-table-selection-253.json](<../evidence/parallel-implementation-2026-11-22/four-page-row-split-table-selection-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;DETACHED_GROUP_SELECTION_2026_11_08;GROUP_SELECTION_SESSION_WIRE_2026_11_09;EMBEDDED_MULTI_IMAGE_SELECTION_2026_11_09;ROOT_EQUATION_MULTI_SELECTION_2026_11_09;SINGLE_ROOT_EQUATION_SELECTION_2026_11_09;MIXED_ROOT_EQUATION_IMAGE_SELECTION_2026_11_09;PARALLEL_REVIEW_2026_11_22;SINGLE_ROOT_TABLE_SELECTION_DOCUMENT_AND_LAYOUT_2026_11_23;TWO_PAGE_ROW_SPLIT_TABLE_SELECTION_2026_11_23;THREE_PAGE_ROW_SPLIT_TABLE_SELECTION_244_2026_11_23;FOUR_PAGE_ROW_SPLIT_TABLE_SELECTION_CANDIDATE_253_2026_11_23;FOUR_PAGE_ROW_SPLIT_TABLE_NATIVE_253_R3_2026_11_23`

</details>

<details id="n016">
<summary>N016 · 미주·나머지 특수 영역 선택 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 본문 미주의 복원 계약과 셀 안 미주의 소유 경로·저장 바이트 불변 증거를 유지한다. 본문과 깊이 1~8의 표 셀에서 값이 있는 단일 누름틀의 전체·부분 선택을 정확한 위치와 방향으로 복원한다. 빈 값·겹친 필드·캡션 내부·지원하지 않는 개체는 거절한다.
- 다음 작업: HWP·HWPX의 본문·최상위 셀·중첩 병합 셀에서 이모지를 포함한 누름틀 부분 선택을 저장한다. Chrome 재실행 뒤 정·역방향 12건에서 선택과 저장 바이트를 대조했고, 원래 필드 값이 바뀐 선택은 거절했다. 셀 안 미주를 실제 표 경로로 조판하고 구역 끝과 문서 끝에 배치한다. HWP·HWPX의 독립 표와 중첩 형제에서 서로 다른 미주 좌표와 저장 바이트를 확인했다. 엔진은 그려진 미주 본문의 클릭 좌표와 원본 셀의 전체 경로를 대조하고 해당 미주 문단과 소유 정보를 조회한다. 공식 엔진의 HWP·HWPX 셀 미주 삽입·삭제 4건과 보호 셀 거절 2건을 통과했다. Chrome에서 셀 미주 본문을 클릭해도 기존 본문 커서와 선택이 보존됐다. 두 구역 문서에서 본문 미주 편집 직후 구역 끝·문서 끝 화면과 재열기 결과가 일치했다. HWP·HWPX의 구역 끝·문서 끝에서 중첩 표 셀 미주의 정·역방향 선택을 만들고 새로고침과 탭 전환 뒤 역방향 선택을 복원했다. 형제 미주의 앵커를 분리했고, 선택을 벗어난 뒤 도착한 조합 입력으로부터 본문을 보호했다. 미주의 포커스와 앵커를 표시하고 검증된 한 줄 범위를 강조한다. 미주 선택 중에는 AI에 본문의 현재 구역을 넘기지 않는다. HWPX의 구역 끝·문서 끝에서 Studio 입력, 한 글자 삭제와 되돌리기·다시 실행, 저장·재열기를 검증했다. HWP의 간격 값 다섯 가지에서 단일 표 뒤 문단의 편집 직후와 재열기 배치가 일치했다. 중첩 표 HWP에서도 미주 편집, 실행 취소·다시 실행과 저장·재열기를 검증했다. 세 열 표에서 저장 배치 보존에 실패한 편집은 원본·커서·실행 이력에 영향을 주기 전에 거절했다. 마우스 드래그로 같은 미주 안에서 범위를 선택하고 형제 셀의 범위는 건드리지 않는다. 조합 중 문서를 수정하지 않고, 시작한 미주의 위치와 내용이 일치할 때 확정한 문자열을 한 번 적용한다. Chrome의 조합 이벤트와 신뢰된 확정 이벤트 모델링을 별도로 검사했다. 같은 미주의 검증된 여러 줄을 최대 두 쪽까지 강조한다. 세 쪽에 걸치거나 끝점이 종이 밖으로 벗어나면 범위 채우기를 생략하고 보이는 끝점만 표시한다. 공식 234 빌드의 HWP·HWPX에서 정·역방향 선택, 형제 미주 분리와 바깥 끝점의 숨김을 확인했다. HWP에서 변환한 HWPX의 저장 줄 정보가 없는 일반 본문을 편집한 뒤에도 미주 좌표가 재열기와 일치했다. 두 쪽 범위는 렌더 트리를 재사용하고 공식 234와 동일한 좌표를 유지했다. 실제 Windows 한글 조합 확정과 독립 한글 비교가 남았다. 238 HWP·HWPX Chrome 여섯 건에서 같은 미주의 연속 세 쪽 범위를 정·역방향으로 표시했다. 네 쪽과 잘린 끝점은 표시를 거절했고 이웃 셀로 이동할 때 선택이 초기화됐다. 실제 Chrome 재실행 검증 여덟 건에서 HWP·HWPX의 정·역방향과 세 쪽 표시를 복원했다. 네 쪽과 잘린 끝점은 실제 화면에서도 범위색을 표시하지 않았다. 같은 쪽에 있는 두 인접 본문 미주의 소유자를 대조해 커서와 문단 간 선택을 복원한다. 격리 엔진에서 HWP·HWPX의 네이티브 12건과 Chrome 재기동 4건을 확인했다. 이웃의 원문·서식 변경이나 다른 쪽에 놓인 범위의 복원은 거절했다. 공식 247 엔진에서도 네이티브 12건과 Chrome 재시작 4건을 재확인했다. HWP·HWPX 재열기 뒤 일반·중첩 표 또는 바깥 표가 잠겼으면 전체 누름틀 선택을 복원하지 않는다. 네 대조에서 커서와 원본 바이트를 유지하고 잠금 없는 기존 북마크도 확인했다.
- 상위 항목: [S018](<13-state-and-preferences.md#s018>) 본문/표/개체 선택과 모드
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [session-endnote-owner-capability-n016.ts](<../../apps/editor/src/adapters/rhwp/session-endnote-owner-capability-n016.ts>) · [special-selection-n016-clickhere-partial.ts](<../../apps/editor/src/adapters/rhwp/special-selection-n016-clickhere-partial.ts>) · [special-selection-n016-cell-partial.ts](<../../apps/editor/src/adapters/rhwp/special-selection-n016-cell-partial.ts>) · [special-selection-n016-clickhere-partial.test.ts](<../../apps/editor/tests/special-selection-n016-clickhere-partial.test.ts>) · [special-selection-n016-cell-partial.test.ts](<../../apps/editor/tests/special-selection-n016-cell-partial.test.ts>) · [verify-session-expansion.mjs](<../../apps/editor/scripts/verify-session-expansion.mjs>) · [verify-session-story.mjs](<../../apps/editor/scripts/verify-session-story.mjs>) · [endnote-restart.json](<../evidence/parallel-implementation-2026-11-22/endnote-restart.json>) · [partial-clickhere-restart.json](<../evidence/parallel-implementation-2026-11-22/partial-clickhere-restart.json>) · [nested-partial-clickhere-native.tap](<../evidence/parallel-implementation-2026-11-22/nested-partial-clickhere-native.tap>) · [nested-partial-clickhere-restart.json](<../evidence/parallel-implementation-2026-11-22/nested-partial-clickhere-restart.json>) · [table-cell-endnote-layout.tap](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-layout.tap>) · [table-cell-endnote-open.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-open.json>) · [table-cell-endnote-story-and-hit.tap](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-story-and-hit.tap>) · [table-cell-endnote-story-and-hit.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-story-and-hit.json>) · [root-endnote-live-reflow.tap](<../evidence/parallel-implementation-2026-11-22/root-endnote-live-reflow.tap>) · [table-cell-endnote-edit-isolated.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-edit-isolated.json>) · [table-cell-endnote-edit-isolated.tap](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-edit-isolated.tap>) · [table-cell-endnote-click-browser.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-click-browser.json>) · [table-cell-endnote-edit-native.tap](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-edit-native.tap>) · [table-cell-endnote-selection-restart.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-selection-restart.json>) · [table-cell-endnote-selection.tap](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-selection.tap>) · [table-cell-endnote-selection-overlay.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-selection-overlay.json>) · [continued-work-232-regression-summary.json](<../evidence/parallel-implementation-2026-11-22/continued-work-232-regression-summary.json>) · [table-cell-endnote-binary-edit-and-drag.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-binary-edit-and-drag.json>) · [table-cell-endnote-binary-edit-rejected.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-binary-edit-rejected.json>) · [table-cell-endnote-binary-layout.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-binary-layout.json>) · [continued-work-233-regression-summary.json](<../evidence/parallel-implementation-2026-11-22/continued-work-233-regression-summary.json>) · [table-cell-endnote-ime-verification.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-ime-verification.json>) · [table-cell-endnote-range-page-boundary.json](<../evidence/parallel-implementation-2026-11-22/table-cell-endnote-range-page-boundary.json>) · [continued-work-234-regression-summary.json](<../evidence/parallel-implementation-2026-11-22/continued-work-234-regression-summary.json>) · [continued-work-236-regression-summary.json](<../evidence/parallel-implementation-2026-11-22/continued-work-236-regression-summary.json>) · [three-page-cell-endnote-range-238.json](<../evidence/parallel-implementation-2026-11-22/three-page-cell-endnote-range-238.json>) · [adjacent-root-endnote-selection-247.json](<../evidence/parallel-implementation-2026-11-22/adjacent-root-endnote-selection-247.json>) · [repeated-title-style-gallery-field-lock-253.json](<../evidence/parallel-implementation-2026-11-22/repeated-title-style-gallery-field-lock-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;DETACHED_ENDNOTE_SELECTION_2026_11_08;ENDNOTE_SELECTION_SESSION_WIRE_2026_11_09;TABLE_CELL_ENDNOTE_CAPABILITY_2026_11_09;CLICKHERE_FULL_SELECTION_2026_11_09;TOP_LEVEL_CELL_CLICKHERE_2026_11_09;NESTED_CELL_CLICKHERE_2026_11_09;TOP_LEVEL_CLICKHERE_PARTIAL_2026_11_09;TOP_LEVEL_CELL_CLICKHERE_PARTIAL_2026_11_09;SCOPED_CHECKLIST_COMPLETION_2026_11_21;PARALLEL_REVIEW_2026_11_22;GOAL_RESUMED_2026_11_22;TABLE_CELL_ENDNOTE_SELECTION_RESTORED_2026_11_22;TABLE_CELL_ENDNOTE_VISIBLE_SELECTION_2026_11_22;CELL_ENDNOTE_HWPX_STUDIO_EDIT_2026_11_22;CELL_ENDNOTE_HWP_PRESERVED_EDIT_AND_DRAG_2026_11_22;CELL_ENDNOTE_PRESERVED_EDIT_OFFICIAL_233_2026_11_23;CELL_ENDNOTE_IME_MODELED_COMMIT_2026_11_23;CELL_ENDNOTE_MULTI_PAGE_SELECTION_OFFICIAL_234_2026_11_23;CELL_ENDNOTE_RANGE_AND_HWPX_BODY_OFFICIAL_236_2026_11_23;CELL_ENDNOTE_THREE_CONSECUTIVE_PAGES_238_2026_11_23;THREE_PAGE_CELL_ENDNOTE_DURABLE_REOPEN_238_2026_11_23;ADJACENT_ROOT_ENDNOTE_SELECTION_247_2026_11_23;DEFAULT_247_INTEGRATED_2026_11_23;FULL_CLICKHERE_RESTORE_REJECTS_LOCKED_TABLE_OWNER_253_2026_11_23`

</details>

<details id="n017">
<summary>N017 · 전체 환경의 한글 기본값·저장 수명 실측</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: stable 8개 설정 키를 exact origin/profile read-only Port에서 한 번만 snapshot한 뒤 diagnostic→typed startup gate→memory-only activation→read-only facade로 연결하고 blocked/unknown/scope mismatch는 fail-closed
- 다음 작업: Chrome에서 새 용지와 기존 문서, 보기 설정 8건, 언어별 글꼴 설정 9건을 확인했다. 환경 가져오기·분리된 창·실패 복구·재실행과 글꼴 HWP/HWPX 재열기를 확인했다. 같은 프로필의 두 업무에 있던 기존 HWP·HWPX의 용지 크기·배율·바이트는 환경을 가져오고 Chrome을 재실행한 뒤에도 유지됐다. 가져온 223mm 용지와 폭 맞춤은 두 업무의 새 문서에 적용됐다. 지원하지 않는 환경 버전은 거절했고 별도 Chrome 프로필의 A4 기본값은 유지됐다. 그 외 설정과 독립 한글 기본값 실측이 남았다. 같은 프로필에서 다른 편집기가 저장한 글꼴 설정은 환경 가져오기가 실패해도 유지하고, 이번 가져오기의 용지 기본값은 복원했다. 집중 검사 110건이 통과했다.
- 상위 항목: [B151](<12-ui-and-shortcuts.md#b151>) 환경 설정
- 근거: [25-hangul-parity-and-state-plan.md](<../25-hangul-parity-and-state-plan.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [preference-memory-activation-n017.ts](<../../apps/editor/src/adapters/browser/preference-memory-activation-n017.ts>) · [preference-runtime-n017.ts](<../../apps/editor/src/composition/preference-runtime-n017.ts>) · [preference-bootstrap-n017.ts](<../../apps/editor/src/composition/preference-bootstrap-n017.ts>) · [preference-bootstrap-n017.test.ts](<../../apps/editor/tests/preference-bootstrap-n017.test.ts>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-basic-view-preferences.mjs](<../../apps/editor/scripts/verify-basic-view-preferences.mjs>) · [verify-font-set-preferences.mjs](<../../apps/editor/scripts/verify-font-set-preferences.mjs>) · [preference-import-workspace-restart-236.json](<../evidence/parallel-implementation-2026-11-22/preference-import-workspace-restart-236.json>) · [preference-rollback-and-protected-spacing-253.json](<../evidence/parallel-implementation-2026-11-22/preference-rollback-and-protected-spacing-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;PREFERENCE_LIFETIME_AUDIT_2026_11_08;PREFERENCE_STARTUP_DIAGNOSTIC_2026_11_09;PREFERENCE_STARTUP_GATE_2026_11_09;PREFERENCE_MEMORY_ACTIVATION_2026_11_09;READ_ONLY_PREFERENCE_RUNTIME_2026_11_09;SCOPED_BOOTSTRAP_SEAM_2026_11_09;ACTUAL_BOOT_CONSUMER_BLOCKED_2026_11_09;WORKSPACE_ENVIRONMENT_IMPORT_RESTART_2026_11_23;SETTINGS_IMPORT_PEER_WRITE_ROLLBACK_2026_11_23`

</details>

<details id="n018">
<summary>N018 · undo/redo 이력의 재실행 지속 정책</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 실제 upstream EventBus callback을 continuity 정책과 capability gate에 연결하되 exact top recipe producer·원자 state read/apply·동일 token event payload·verified save transition 포트가 없으면 retain/rebase/reset 성공을 주장하지 않고 state-uncertain으로 차단
- 다음 작업: 같은 화면에서 직전 AI 명령과 저장용 표 높이 보정을 묶는다. Chrome HWP·HWPX에서 취소한 저장의 요청별 되돌리기는 거절하고, 다시 읽어 확인한 저장 뒤 한 번에 되돌리고 다시 실행했다. 프로세스 재시작 시 문서를 복구하며 이전 이력은 비운다. HWP·HWPX의 수동 표 셀 한 글자 편집은 다른 이름으로 저장의 취소와 성공 뒤 같은 세션에서 Undo/Redo를 유지했다. Chrome 프로세스 재시작 네 건에서 문서 바이트와 저장 상태를 복원하고 Undo/Redo를 비웠다. 일반 명령 전체와 독립 한글 비교가 남았다. 245 r2 Chrome의 HWP·HWPX에서 본문 선택 붙여넣기 뒤 다른 이름 저장을 취소하거나 완료하면 같은 세션의 실행 취소·다시 실행을 유지했다. 새 이름으로 저장한 직후 다시 열면 같은 탭의 새 파일 연결과 바이트를 복원하고 이력을 비운다. 지연된 저장 확인, 탭 전환, 취소와 쓰기 실패가 기존 편집을 건드리지 않는 것도 확인했다. 저장 준비에서 표 높이 변경 후 화면 갱신이 실패해도 같은 다시 실행 명령을 보존했다. 공식 253 r19 생성본에서 HWP·HWPX 바이트 복구와 이전 문서의 늦은 응답을 대조했다. r20 생성본에서 복구 화면 갱신 도중 문서를 바꾸면 이전 콜백이 새 문서 캐럿을 움직이지 않는다. 호스트의 손상 플래그와 실패 분류 경합은 별도 확인한다. r21의 저장 준비·AI 변경 실패가 늦게 도착해도 교체된 문서를 읽거나 손상 상태로 표시하지 않는다. HWP·HWPX에서 같은 문서 복구 성공과 실패를 포함해 12건을 대조했다.
- 상위 항목: [S029](<13-state-and-preferences.md#s029>) 일반 undo/redo
- 근거: [44-editor-stages-result.md](<../44-editor-stages-result.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [undo-history-port-n018.ts](<../../apps/editor/src/adapters/rhwp/undo-history-port-n018.ts>) · [undo-history-port-n018.test.ts](<../../apps/editor/tests/undo-history-port-n018.test.ts>) · [input-handler-undo-callback-n018.ts](<../../apps/editor/src/adapters/rhwp/input-handler-undo-callback-n018.ts>) · [input-handler-undo-callback-n018.test.ts](<../../apps/editor/tests/input-handler-undo-callback-n018.test.ts>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-recovery-integrity.mjs](<../../apps/editor/scripts/verify-recovery-integrity.mjs>) · [verify-ieum-first-slice.mjs](<../../apps/editor/scripts/verify-ieum-first-slice.mjs>) · [verify-save-table-frames.mjs](<../../apps/editor/scripts/verify-save-table-frames.mjs>) · [manual-cell-save-as-history-236.json](<../evidence/parallel-implementation-2026-11-22/manual-cell-save-as-history-236.json>) · [save-as-restart-checkpoint-245.json](<../evidence/parallel-implementation-2026-11-22/save-as-restart-checkpoint-245.json>) · [strict-render-redo-repeated-title-draft-253.json](<../evidence/parallel-implementation-2026-11-22/strict-render-redo-repeated-title-draft-253.json>) · [recovery-owner-and-nested-cell-citation-253.json](<../evidence/parallel-implementation-2026-11-22/recovery-owner-and-nested-cell-citation-253.json>) · [host-owner-window-edge-native-readback-253.json](<../evidence/parallel-implementation-2026-11-22/host-owner-window-edge-native-readback-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;UNDO_LIFETIME_POLICY_2026_11_08;UNDO_LIFECYCLE_COORDINATOR_2026_11_09;ATOMIC_UNDO_HISTORY_PORT_2026_11_09;UPSTREAM_UNDO_CALLBACK_2026_11_09;INPUT_HANDLER_PORT_BLOCKED_2026_11_09;SCOPED_CHECKLIST_COMPLETION_2026_11_21;MANUAL_CELL_SAVE_AS_HISTORY_236_2026_11_23;SAVE_AS_CHECKPOINT_AFTER_IMMEDIATE_RESTART_245_2026_11_23;STRICT_RENDER_ROLLBACK_PRESERVES_REDO_253_R19_2026_11_23;ROLLBACK_RENDER_REPLACEMENT_CARET_253_R20_2026_11_23;STRICT_RENDER_HOST_DOCUMENT_OWNER_253_R21_2026_11_23`

</details>

<details id="g091">
<summary>G091 · Rectangle 글상자 커서·선택·미저장 재시작 복원</summary>

- 종류: 실행 작업 · 우선순위: P0.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 단일 root Rectangle의 정체성/전체 story 텍스트·서식·문맥/Unicode 선택·0~359° 정수 회전·실제 cursor rect; 탭/workspace/dirty 복원·채팅 focus 유지
- 다음 작업: HWP/HWPX 자체 예제 검증 완료. 그룹/중첩/캡션/뒤집기/비-Rectangle과 최종 한글 2024 비교는 별도 작업.
- 상위 항목: [N014](<13-state-and-preferences.md#n014>) 글상자 내부 커서·선택 복원
- 근거: [103-textbox-state-and-storage.md](<../103-textbox-state-and-storage.md>) · [verification-summary.json](<../evidence/parallel-editor-2026-10-15/verification-summary.json>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>)
- 원래 기록: `SCOPED_PARALLEL_EDITOR_STATE_STORAGE;ROTATED_RECTANGLE_STATE_2026_11_08`

</details>

<details id="g099">
<summary>G099 · 머리말·본문 각주의 소유·서식 지문과 재시작 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 일반 H/F 및 root body 각주의 Unicode/다문단/혼합 서식 커서·역방향 선택·실제 재시작·포커스·bytes/dirty/geometry 불변. 논리 문맥과 실제 owner ID는 검증하고 재생성 문단 ID는 typed provenance로 분리한다.
- 다음 작업: 한글 직접 비교. 미주 UI locator·표/개체/필드/불명 payload·예약 비트·활성 목록은 readonly. N014 전체 상태는 부분 유지.
- 상위 항목: [N014](<13-state-and-preferences.md#n014>) 글상자 내부 커서·선택 복원
- 근거: [105-file-storage-preservation.md](<../105-file-storage-preservation.md>) · [verification-summary.json](<../evidence/state-storage-2026-10-16/verification-summary.json>)
- 원래 기록: `SCOPED_IMPLEMENTED;ENGINE_BROWSER_VERIFIED_2026_10_16`

</details>

<details id="g111">
<summary>G111 · 리본·스타일 창 환경과 중첩 보기 복원</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 지원 리본 탭·스타일 창 표시, 버전 검사·교차 탭·설정 백업/복원 및 겹친 보기 복원. 문서별 모든 상태 수명 제외
- 다음 작업: 한글 2024 직접 비교 보류. 세부 범위의 구현·자동 검사만 완료이며 상위 기능 전체 완료는 아님.
- 상위 항목: [S011](<13-state-and-preferences.md#s011>) 스타일 작업 창 열림
- 근거: [139-basic-editor-parallel-plan.md](<../139-basic-editor-parallel-plan.md>) · [manifest.json](<../evidence/basic-editor-2026-10-24/second/manifest.json>)
- 원래 기록: `SCOPED_BASIC_EDITOR_IMPLEMENTED_AUTOMATED_2026_10_24`

</details>

<details id="g112">
<summary>G112 · 최근 글꼴 목록과 표시 옵션 저장</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 최근 실제 선택 글꼴 5개와 표시 여부·개수, 재실행·교차 문서·쓰기 실패·미래 버전 보호
- 다음 작업: 한글 2024 직접 비교 보류. 세부 범위의 구현·자동 검사만 완료이며 상위 기능 전체 완료는 아님.
- 상위 항목: [S007](<13-state-and-preferences.md#s007>) 최근 글꼴 표시 여부/개수
- 근거: [139-basic-editor-parallel-plan.md](<../139-basic-editor-parallel-plan.md>) · [manifest.json](<../evidence/basic-editor-2026-10-24/second/manifest.json>)
- 원래 기록: `SCOPED_BASIC_EDITOR_IMPLEMENTED_AUTOMATED_2026_10_24`

</details>

<details id="g116">
<summary>G116 · 대표 글꼴 설정 실패·동시 변경 보존</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 7개 언어 글꼴 세트의 입력 검사·quota 실패·재시도·이름 충돌·오래된 선택·교차 창 변경 및 HWP/HWPX 적용·되돌리기·저장 재열기
- 다음 작업: 기록된 세부 구현과 자동 검사만 완료. 한글 직접 비교와 상위 기능 전체 범위는 남음.
- 상위 항목: [S006](<13-state-and-preferences.md#s006>) 사용자 대표 글꼴 세트
- 근거: [139-basic-editor-parallel-plan.md](<../139-basic-editor-parallel-plan.md>) · [manifest.json](<../evidence/basic-editor-2026-10-24/third/manifest.json>)
- 원래 기록: `SCOPED_BASIC_EDITOR_IMPLEMENTED_AUTOMATED_2026_10_24`

</details>

## 함께 보는 기능

- [파일·저장·복구·형식 보존](<05-files-storage-recovery.md>)
- [화면·메뉴·작업 창·단축키](<12-ui-and-shortcuts.md>)
- [머리말·각주·필드·책갈피](<10-headers-notes-fields.md>)

이 파일은 자동 생성한다. 상태는 [CSV](<../jueony-work-checklist.csv>)에서, 기능 배치는 [분류 원본](<../checklist-features.json>)에서 수정한다.
