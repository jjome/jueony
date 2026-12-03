# 모듈·실행 기반·배포·최종 검수

[← 종합 진행 현황](<../jueony-progress.md>) · [전체 검색](<../jueony-work-checklist.html>) · [완료 규칙](<../97-master-work-checklist.md>)

레이어·facade·계약·엔진·고지·실행 묶음과 최종 한글·OS·오프라인 검수.

## 진행 요약

실행 작업 **26개**, 상위 범위 **0개**. CSV의 기록을 기능별로 표시한 문서다.

| 구분 | 실행 작업 | 상위 범위 |
| :--- | :---: | :---: |
| 구현 | 완료 13/26 · 부분 12 · 미구현 1 | — 상위 범위 없음 |
| 검증 | 완료 13/26 · 부분 12 · 미검증 1 | — 상위 범위 없음 |
| Agent 연결 | 해당 없음 26 | — 상위 범위 없음 |

☑ 완료/연결 · ◐ 부분 · ☐ 대기 · ? 재점검 · — 해당 없음. 검증 완료에는 필요한 한글 직접 비교도 포함한다. 구현 완료만으로 세 축 완료가 되지 않는다.

## 먼저 할 일

- **구현** [N041](<16-architecture-and-validation.md#n041>) **독립 한글에서 복합 코퍼스 일괄 검수** — 두 쪽에 본문·누름틀·표·그림이 함께 들어 있는 합성 원본을 추가했다. 공식 236 엔진에서 6종×HWP/HWPX 12/12, manifest 계약 3/3을 통과했다. 복합 원본의 기본 요소·배치와 원본 SHA가 유지됐다. 공개 기관 문서 두 개와 공개 예제 네 개를 같은 엔진에서 열어 HWP·HWPX 두 형식으로 저장하고 재열었다. 12개 사본의 본문·표와 원본 해시를 확인했다. Chrome에서는 원본 여섯 개가 열렸고, 네 개에서 셀 편집·되돌리기, 한 개에서 쪽 수 보존 검사에 따른 거절과 원본 유지가 확인됐다. 법무부 원본 한 개는 내려받지 못했다. 공개 HWP의 폭 10.8px 셀에서 세 줄을 입력하면 편집 직후 전체 16쪽과 저장·재열기 후 15쪽으로 달라지는 조건을 확인했다. 한 글자 동일 폭 교체는 Chrome에서 쓰기와 되돌리기, 네이티브 HWP·HWPX 보존을 통과했다. 239 기반 격리 엔진에서 공개 HWP 두 입력과 합성 HWP 두 입력의 글줄 증가·저장·재열기·감소를 검증했다. 표의 쪽과 높이 및 인접 문단이 저장 전후 같았고, 범위 밖 대조 다섯 건의 저장 바이트와 배치가 기존과 일치했다. 공식 240 엔진과 기본 Windows Chrome에서도 공개 HWP를 실제 저장·재열기했다. 글을 추가하면 전체 16쪽과 표 4쪽이 유지됐고, 추가한 글을 지우면 전체 15쪽 및 표 3쪽의 원래 높이로 돌아왔다. 독립 한글 비교가 남았다.
- **구현** [N042](<16-architecture-and-validation.md#n042>) **한글·Jueony 인쇄/PDF 조판 비교** — A4 가로 PDF 두 장에 합성 문서 5쪽을 모아찍고 용지 크기와 원본 바이트를 확인했다. Jueony의 HWP/HWPX 조판 기준 2건 통과. 넓은 창의 미리보기 여백을 용지 너비에 맞게 수정했다. HWP Letter 세로 홀수 역순과 HWPX A4 가로 짝수 모아찍기를 Chrome의 넓고 좁은 창에서 검증했다. PDF 3장의 크기, 쪽 순서와 렌더링, 원본 보존을 대조했다. 독립 한글 PDF·폰트·실물 출력 비교가 남았다. 242 일반 인쇄의 Chrome PDF에서 HWP·HWPX 구역별 A4 세로, A4 가로, 180.3×241.7mm 사용자 용지를 한 쪽씩 출력했다. 오른쪽·하단과 한글·영문 표식, PDF 쪽 크기 및 원본을 대조했고 두 형식의 출력 세 쪽이 픽셀 단위로 일치했다.
- **구현** [N043](<16-architecture-and-validation.md#n043>) **실제 Windows 파일 picker·권한·외부 수정** — Windows 파일의 권한·잠금·외부 수정·HWP/HWPX/HWT 사본 보존 11건을 검증했다. 개발판의 실제 파일 선택창에서 합성 HWP·HWPX를 열고 사본의 바이트 또는 XML 본문을 확인했다. Chrome과 변경된 Windows 개발판에서 외부 수정 원인과 다른 이름 저장·재열기 안내를 확인했다. Windows 저장 선택창으로 편집 내용을 별도 HWPX에 저장했고 디스크 원본과 사본의 본문이 각각 보존됐다. 외부 프로그램이 바꾼 원본 경로를 다른 이름으로 저장에서 다시 골라도 저장을 거절한다. Windows 디스크의 HWP·HWPX에서 기존 원본과 사용자 편집을 보존하고, 다른 폴더의 동명 사본은 저장·재열기했다. 일반 저장과 기존 저장·복구 29건도 통과했다. 최신 검사는 Chrome 저장 선택 반환값을 제어했고 Windows Rust 경로 처리도 별도로 확인했다. 기관 ACL과 서명 설치본은 별도다. 같은 바이트의 별개 파일이 열린 원본 경로를 차지하면 Windows 파일 ID로 구분한다. 기본 241 Chrome과 실제 Windows 저장 코드를 연결한 HWP·HWPX 시험에서 일반 저장과 같은 경로의 다른 이름 저장이 모두 거절됐다. 옮긴 원본과 교체 파일이 유지됐고, 별도 폴더의 동명 사본은 정상 저장·재열기했다. 이 검수는 선택 결과를 테스트 브리지가 제공했다. 242 실제 Windows 앱의 열기와 다른 이름으로 저장 창에서도 HWP·HWPX를 대조했다. 내용은 같고 파일 ID가 다른 대체물에 OS 교체 확인을 한 뒤에도 앱 저장은 거절됐다. 별도 폴더의 같은 이름은 새 연결로 저장하고 원래 형식으로 다시 열었다. Windows 파일 열기에서 같은 Win32 파일 ID의 하드링크로 HWP·HWPX를 선택하면 미저장 탭을 다시 활성화한다. 공식 245 r2와 수정 후보를 실제 WebView2로 대조했다. 바이트가 같고 파일 ID가 다른 복제본은 별도 탭으로 열렸고 파일 쓰기는 없었다. 공식 246을 임베드한 Windows WebView2에서도 실제 파일 열기 창에서 HWP·HWPX 하드링크의 기존 탭 재사용과 별도 파일 ID의 독립 탭을 확인했다. 공식 246의 Windows에서 하드링크로 미저장 탭을 다시 선택한 뒤 원본 경로를 같은 바이트의 새 파일 ID로 교체했다. 두 형식 모두 일반 저장과 같은 경로의 다른 이름 저장을 거절했다. 공식 246 Windows에서 미저장 문서의 상위 폴더를 옮긴 뒤 무관한 같은 이름의 문서와 이동한 원본을 별도 탭에 열었다. 옛 폴더 자리에 일반 파일이 있어도 새 문서를 열 수 있었고, 사라진 경로로 저장을 시도하면 기존 미저장 편집을 유지했다. 공식 247의 실제 Windows에서 HWPX의 상위 폴더 이동 뒤 정상 열기와 기존 미저장 탭 유지, 사라진 원본 경로의 저장 거절을 재확인했다. 공식 247의 두 실제 Windows 창에서 같은 원본을 열고 각자 편집했다. 먼저 저장한 파일이 유지됐고, 두 번째 저장 요청은 화면과 네이티브 저장 브로커의 별도 검증에서 차단됐다. HWP·HWPX의 두 번째 창은 미저장 편집과 파일 연결을 유지했다. 공식 247의 두 실제 Windows 창에서 같은 원본을 가리키는 네이티브 쓰기 요청을 응답 전에 함께 보냈다. HWP·HWPX 각각 한 요청만 저장됐고 다른 요청은 원본 변경을 감지해 거절됐다. 저장한 파일을 다시 열어 원문과 해시를 대조했고 두 창의 편집 내용은 보존됐다. 공식 247 Windows에서 HWP·HWPX의 편집 도중 원본을 읽기 전용으로 바꿨다. 일반 저장은 거절됐고 원본과 미저장 편집은 유지됐다. 쓰기 가능한 다른 경로의 사본은 저장·재열기에 성공했다. 합성 HWP·HWPX에서 Windows 쓰기 응답 뒤 재읽기가 실패하면 저장 확인 불가를 알린다. 열린 편집과 기존 원본 연결을 유지했고, 원본이 바뀐 상태의 재시도는 쓰기 전에 거절했다. Windows 호스트가 파일 교체 뒤 재읽기 실패를 저장 결과 확인 불가로 전달한다. 실제 Windows 저장 검사 13건과 모의 IPC에서 이전 지문과 열린 편집을 유지하고 반복 덮어쓰기를 차단했다. 이전 컴파일 시도는 MSVC 링커 부재와 GNU Tauri 빌드 스크립트 문제로 중단됐다. 모의 IPC의 HWP·HWPX에서 파일 쓰기 응답이 사라져도 저장 결과 확인 불가로 표시했다. 이전 지문과 미저장 편집을 유지하고 두 번째 기록을 차단했다. Windows에서 LLVM과 로컬 GNU 런타임으로 전체 Tauri cargo check가 성공했다. 저장 재확인 IPC를 포함한 호스트 컴파일을 확인했고 사용되지 않는 메서드 경고 1건이 있었다. 같은 환경의 cargo build도 성공해 공식 253 r30을 포함한 Windows x86-64 개발용 실행 파일과 WebView2 로더를 생성했다. 실행 파일의 PE 정보와 SHA-256을 확인했다. Windows 호스트 단위 검사 35건에서 문서 창, 파일 연결, 최근 문서, 저장과 재읽기를 확인했다. 이 실행 파일의 앱 시작과 서명 설치본 검증은 남았다. r31 실제 Windows의 최근 문서 HWP·HWPX에서 같은 바이트·다른 파일 ID 교체의 사전 거절과 원래 ID를 되돌린 뒤 같은 연결 저장을 확인했다. 사라지거나 바뀐 원본을 원본 충돌로 분류하는 r34 검수판 빌드를 완료했다. 수정한 WebView2 안내의 실사용 검증은 남았다.

## 기능별 작업표

관련된 상위 기능과 실행 작업을 함께 묶었다. 각 표는 최대 8개 항목이며, 완료된 항목도 같은 표에 유지한다. ID를 누르면 아래의 완료조건·근거로 이동한다. **범위** 행은 상위 점검, **작업** 행은 실행 작업으로 중복 집계하지 않는다.

- [기반·모듈 · 독립 실행 작업 (1)](<#work-1>)
- [기반·모듈 · 독립 실행 작업 (2)](<#work-2>)
- [기반·모듈 · 독립 실행 작업 (3)](<#work-3>)
- [저장·호환성 · 독립 실행 작업](<#work-4>)

<a id="work-1"></a>

### 기반·모듈 · 독립 실행 작업 (1)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [R00](<16-architecture-and-validation.md#r00>) · 작업 | 현재 동작과 데이터 기준 고정 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [R01](<16-architecture-and-validation.md#r01>) · 작업 | 모듈별 공개 계약과 상태 소유권 고정 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [R02](<16-architecture-and-validation.md#r02>) · 작업 | 모듈 경계와 계약 검사 기반 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [R03](<16-architecture-and-validation.md#r03>) · 작업 | Composition Root와 호환 진입점 준비 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [R04](<16-architecture-and-validation.md#r04>) · 작업 | Document facade와 rhwp adapter 분리 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [R05](<16-architecture-and-validation.md#r05>) · 작업 | 파일 저장과 복구 유스케이스 분리 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [R06](<16-architecture-and-validation.md#r06>) · 작업 | 업무와 채팅 모델 및 저장 Port 분리 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [R07](<16-architecture-and-validation.md#r07>) · 작업 | 자료와 검색 경계 분리 | ☑ 완료 | ☑ 완료 | — 해당 없음 |

<a id="work-2"></a>

### 기반·모듈 · 독립 실행 작업 (2)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [R08](<16-architecture-and-validation.md#r08>) · 작업 | 환경과 보기 상태 모듈 분리 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [R09](<16-architecture-and-validation.md#r09>) · 작업 | 모델 연결과 제공자 adapter 경계 분리 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [R10](<16-architecture-and-validation.md#r10>) · 작업 | Agent 실행과 context 조립 분리 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [R11](<16-architecture-and-validation.md#r11>) · 작업 | 매크로와 업무 템플릿 경계 분리 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [R12](<16-architecture-and-validation.md#r12>) · 작업 | Session과 UI controller로 shell 해체 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [R13](<16-architecture-and-validation.md#r13>) · 작업 | iframe와 빌드 패치 의존을 adapter로 격리 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [R14](<16-architecture-and-validation.md#r14>) · 작업 | 기존 상태와 자격증명 호환 최종 검수 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [R15](<16-architecture-and-validation.md#r15>) · 작업 | 통합 회귀와 모듈별 변경 영향 검증 | ◐ 부분 | ◐ 부분 | — 해당 없음 |

<a id="work-3"></a>

### 기반·모듈 · 독립 실행 작업 (3)

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [G001](<16-architecture-and-validation.md#g001>) · 작업 | rhwp 고정 소스·Rust/WASM 검수 빌드 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G002](<16-architecture-and-validation.md#g002>) · 작업 | 제3자 고지와 실행 묶음 고지 포함 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G003](<16-architecture-and-validation.md#g003>) · 작업 | Windows 독립 검수 실행기·포트 분리 | ☑ 완료 | ☑ 완료 | — 해당 없음 |
| [G004](<16-architecture-and-validation.md#g004>) · 작업 | 앱/엔진 소스와 검수 자산 해시 대조 | ☑ 완료 | ☑ 완료 | — 해당 없음 |

<a id="work-4"></a>

### 저장·호환성 · 독립 실행 작업

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [N041](<16-architecture-and-validation.md#n041>) · 작업 | 독립 한글에서 복합 코퍼스 일괄 검수 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [N042](<16-architecture-and-validation.md#n042>) · 작업 | 한글·Jueony 인쇄/PDF 조판 비교 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [N043](<16-architecture-and-validation.md#n043>) · 작업 | 실제 Windows 파일 picker·권한·외부 수정 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [N044](<16-architecture-and-validation.md#n044>) · 작업 | 비정상 종료·저장 실패·복구 통합 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [N045](<16-architecture-and-validation.md#n045>) · 작업 | 기관 배포용 완전 오프라인 자산/허용 서버 정책 | ◐ 부분 | ◐ 부분 | — 해당 없음 |
| [N047](<16-architecture-and-validation.md#n047>) · 작업 | 제품 라이선스·제3자 고지 열람 | ☐ 미구현 | ☐ 미검증 | — 해당 없음 |

## 항목별 완료조건·근거

각 항목은 펼쳐서 읽는다. 상태와 근거는 CSV에서 관리한다.

<details id="r00">
<summary>R00 · 현재 동작과 데이터 기준 고정</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 원본 프로필 변경 없이 열기/편집/저장/되돌리기/복원/Agent 기준을 기록하고 기존 결함과 새 회귀를 구분
- 다음 작업: 유지·회귀 검사
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>)
- 원래 기록: `DONE`

</details>

<details id="r01">
<summary>R01 · 모듈별 공개 계약과 상태 소유권 고정</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NA**.
- 완료 범위: Document 계약이 Agent/매크로/provider 구현을 참조하지 않고 scope/epoch/revision/단위/결과 의미가 명시됨
- 다음 작업: 9개 모듈 DTO/facade 및 canonical schema 적용; epoch/lifecycle/save receipt 확장 남음 공식 253 r4는 다른 편집 프레임에서 만든 계획을 문서 내용과 파일명이 같아도 사전검사·적용 전에 거절한다. 같은 프레임의 정상 편집·되돌리기·다시 실행 및 저장·재열기를 공식 HWP·HWPX 엔진의 Node 검사로 대조했다. 같은 프레임에서 다시 연 문서도 이전 계획을 거절했고 관련 회귀 77건을 통과했다.
- 선행 작업: [R00](<16-architecture-and-validation.md#r00>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [document-facade-revision-scope-253.json](<../evidence/parallel-implementation-2026-11-22/document-facade-revision-scope-253.json>)
- 원래 기록: `PARTIAL;DOCUMENT_FACADE_REVISIONS_SCOPED_253_R4_2026_11_23`

</details>

<details id="r02">
<summary>R02 · 모듈 경계와 계약 검사 기반</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 테스트용 경계 위반을 탐지하고 기존 예외마다 소유자/제거 단계가 있으며 새 위반을 허용하지 않음
- 다음 작업: 유지·회귀 검사
- 선행 작업: [R01](<16-architecture-and-validation.md#r01>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>)
- 원래 기록: `DONE`

</details>

<details id="r03">
<summary>R03 · Composition Root와 호환 진입점 준비</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NA**.
- 완료 범위: 기존 경로만 한 번 실행;이중 저장/이중 명령 없음;현재 동작과 persisted v1을 유지
- 다음 작업: host/model/agent 조립과 legacy 재수출 적용; Studio bootstrap 완전 이관 남음 공식 248 r2의 독립 창에서 복구 뒤 준비 완료가 거절되면 창을 닫을 때까지 쓰기를 독점한다. 격리 Chrome의 실제 저장소와 잠금으로 미저장 HWPX·원본 연결을 보존했고 초기 저장소 열기 실패는 다른 창에서 재시도했다. 네이티브 응답은 주입했다. 같은 Windows 세션의 같은 포트에서 서버 상태 확인과 기동을 한 요청씩 처리한다. PowerShell 5.1·7에서 각각 여섯 경우를 검사해 중복 기동, 실패 후 재시도와 기존 서버 보존을 확인했다.
- 선행 작업: [R01](<16-architecture-and-validation.md#r01>) · [R02](<16-architecture-and-validation.md#r02>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [workbench-window-startup-ownership-248.json](<../evidence/parallel-implementation-2026-11-22/workbench-window-startup-ownership-248.json>) · [launcher-start-and-caption-removal-replay-253.json](<../evidence/parallel-implementation-2026-11-22/launcher-start-and-caption-removal-replay-253.json>)
- 원래 기록: `PARTIAL;INDEPENDENT_WINDOW_STARTUP_OWNERSHIP_248_R2_2026_11_23;WINDOWS_LAUNCHER_START_RACE_253_2026_11_23`

</details>

<details id="r04">
<summary>R04 · Document facade와 rhwp adapter 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NA**.
- 완료 범위: 현재 AI 46종 명령과 기존 수동 history/revision 유지;engine/Studio/any 노출 제거;target/충돌/부분 실패 적합성 통과
- 다음 작업: query/edit/interaction와 engine adapter 적용; lifecycle 전체 및 기능별 handler 세분화 남음 253 HWP·HWPX에서 공개 쪽 배치 조회가 저장 중에는 수동 검사처럼 조판과 엔진 조회를 막고, 저장이 끝나면 원본과 수정 상태를 유지한 채 정상 검사했다.
- 선행 작업: [R03](<16-architecture-and-validation.md#r03>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [layout-query-and-review-archive-race-253.json](<../evidence/parallel-implementation-2026-11-22/layout-query-and-review-archive-race-253.json>)
- 원래 기록: `PARTIAL;PUBLIC_LAYOUT_QUERY_RESPECTS_ACTIVE_SAVE_253_2026_11_23`

</details>

<details id="r05">
<summary>R05 · 파일 저장과 복구 유스케이스 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 저장 성공 revision만 확인;외부 변경/취소/download 확인/암호 평문 복구 차단/기존 복구본 보존 회귀 통과
- 다음 작업: 열기·저장·닫기와 복구본 쓰기 순서를 문서 파일 모듈로 옮겼다. 동시 열기·중복 저장·손상 파일과 복구 삭제 실패를 검사했다. Chrome에서 암호를 걸어 저장한 뒤 복구 설정이 꺼져 있어도 기존 평문 복구본을 지웠고 실제 암호 파일을 다시 열었다.
- 선행 작업: [R04](<16-architecture-and-validation.md#r04>) · [R08](<16-architecture-and-validation.md#r08>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [file-open-close-recovery.json](<../evidence/parallel-implementation-2026-11-22/file-open-close-recovery.json>)
- 원래 기록: `PARTIAL;PARALLEL_REVIEW_2026_11_22`

</details>

<details id="r06">
<summary>R06 · 업무와 채팅 모델 및 저장 Port 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 다른 업무 차단;업무/채팅 기록 유지;단일 writer와 부분 갱신으로 다른 영역을 덮어쓰지 않음
- 다음 작업: 업무·채팅 저장 계약을 실제 편집기에 연결했다. 같은 IndexedDB의 별도 클라이언트와 동시에 채팅·폴더·업무 이름을 저장하고 다시 열었다. 독립 변경을 보존하고 같은 이름의 충돌은 변경 없이 거절했다.
- 선행 작업: [R03](<16-architecture-and-validation.md#r03>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [workspace-slices.json](<../evidence/parallel-implementation-2026-11-22/workspace-slices.json>)
- 원래 기록: `PARTIAL;PARALLEL_REVIEW_2026_11_22`

</details>

<details id="r07">
<summary>R07 · 자료와 검색 경계 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 현재 HWP/HWPX/TXT/MD와 선택 범위/한도/임시 수명 유지;열린 미저장 자료 우선;다른 업무 자료 차단
- 다음 작업: 등록 자료·파서·추출 캐시를 자료 모듈의 공통 읽기 경로에 연결했다. Windows 폴더 이동·권한 철회·SQLite 재시작과 Chrome 미저장 HWPX 우선 읽기를 검증했다.
- 선행 작업: [R04](<16-architecture-and-validation.md#r04>) · [R06](<16-architecture-and-validation.md#r06>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [workspace-reference-reader.ts](<../../apps/editor/src/composition/workspace-reference-reader.ts>) · [workspace-reference-reader.test.ts](<../../apps/editor/tests/workspace-reference-reader.test.ts>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [reference-windows.json](<../evidence/parallel-implementation-2026-11-22/reference-windows.json>)
- 원래 기록: `PARTIAL;PARALLEL_REVIEW_2026_11_22`

</details>

<details id="r08">
<summary>R08 · 환경과 보기 상태 모듈 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 현재 key와 기본값/설정 보존;손상/미래 버전 자료 자동 덮어쓰기 금지;탭 간 변경 병합 유지
- 다음 작업: 기존 v1 키를 유지하며 업무 창의 패널 너비·분할·집중 모드를 설정 전용 계약으로 저장한다. Chrome에서 크기 조절 취소, 동시 저장, 재실행, 손상·상위 버전 덮어쓰기 차단을 확인했다.
- 선행 작업: [R03](<16-architecture-and-validation.md#r03>) · [R06](<16-architecture-and-validation.md#r06>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [workspace-slices.json](<../evidence/parallel-implementation-2026-11-22/workspace-slices.json>)
- 원래 기록: `PARTIAL;PARALLEL_REVIEW_2026_11_22`

</details>

<details id="r09">
<summary>R09 · 모델 연결과 제공자 adapter 경계 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 4개 제공자+호환 adapter 계약 유지;키 재등록 없이 복원;canonical schema 투영;인증/origin/Host 정책 유지
- 다음 작업: 유지·회귀 검사
- 선행 작업: [R03](<16-architecture-and-validation.md#r03>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>)
- 원래 기록: `DONE`

</details>

<details id="r10">
<summary>R10 · Agent 실행과 context 조립 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: single/bounded 동작 유지;최종 한 번 적용;취소/문서 변경/새 문서/부분 실패/실행 기록 검증;DOM/provider 직접 의존 없음
- 다음 작업: AI 요청의 문맥 준비, 단일·반복·조회 실행, 결과 및 복구 실패 기록을 화면에서 분리했다. 편집·되돌림·재실행 기록과 채팅 격리, 취소 중 부분 적용을 검증했다.
- 선행 작업: [R04](<16-architecture-and-validation.md#r04>) · [R06](<16-architecture-and-validation.md#r06>) · [R07](<16-architecture-and-validation.md#r07>) · [R09](<16-architecture-and-validation.md#r09>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [agent-context.ts](<../../apps/editor/src/composition/agent-context.ts>) · [workspace-run-repository.ts](<../../apps/editor/src/adapters/storage/workspace-run-repository.ts>) · [agent-context.test.ts](<../../apps/editor/tests/agent-context.test.ts>) · [workspace-run-repository.test.ts](<../../apps/editor/tests/workspace-run-repository.test.ts>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [run-history-restart.json](<../evidence/parallel-implementation-2026-11-22/run-history-restart.json>)
- 원래 기록: `PARTIAL;PARALLEL_REVIEW_2026_11_22`

</details>

<details id="r11">
<summary>R11 · 매크로와 업무 템플릿 경계 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 현행 7명령/대상 유일성/한 요청 undo 유지;독자 엔진 실행 없음;기존 macro v1 자료 유지
- 다음 작업: 명령과 수동 기록의 업무별 저장 경계 및 변수·대상 화면을 분리했다. Chrome에서 AI 편집으로 반복 작업을 생성하고 대상에 재생했다. 이름 변경과 삭제를 다시 열어 확인했고 다른 업무에 나타나지 않았다. 기존 형식의 본문 반복 작업도 재생했다. 저장 실패 뒤 이전 기록과 다음 저장을 보존한다.
- 선행 작업: [R04](<16-architecture-and-validation.md#r04>) · [R06](<16-architecture-and-validation.md#r06>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [workspace-macro-repository.ts](<../../apps/editor/src/adapters/storage/workspace-macro-repository.ts>) · [command-macros.ts](<../../apps/editor/src/ui/command-macros.ts>) · [workspace-macro-repository.test.ts](<../../apps/editor/tests/workspace-macro-repository.test.ts>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>)
- 원래 기록: `SCOPED_MACRO_REPOSITORY_VERIFIED_2026_11_22`

</details>

<details id="r12">
<summary>R12 · Session과 UI controller로 shell 해체</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NA**.
- 완료 범위: shell은 조립/화면 연결만 소유;UI의 DB/LLM/WASM 직접 호출 없음;업무 전환/닫기/복구/포커스 흐름 유지
- 다음 작업: 업무 전환과 탭 열기·선택·닫기·복구를 셸 밖의 수명 처리로 옮겼다. 앱 종료를 독립 처리로 분리해 종료 호출 직전 여러 복구본 변경을 한 번에 기록한다. Chrome과 데스크톱 IPC 모형에서 종료가 거절되면 이전 복구본과 편집기 포커스가 돌아오며, 취소하면 채팅 입력 포커스가 돌아왔다. 독립 창과 화면 조립의 나머지 분리가 필요하다. 공식 248 r2의 독립 창에서 복구 뒤 준비 완료가 거절되면 창을 닫을 때까지 쓰기를 독점한다. 격리 Chrome의 실제 저장소와 잠금으로 미저장 HWPX·원본 연결을 보존했고 초기 저장소 열기 실패는 다른 창에서 재시도했다. 네이티브 응답은 주입했다. 키보드로 파일 메뉴의 끝을 실행한 뒤 종료를 취소하면 메뉴로 포커스가 돌아온다. 모의 DOM·IPC의 19건에서 마우스·창 닫기 취소와 원래 포커스·리비전·복구본도 대조했다. 공식 253 r7 Chrome에서 모의 네이티브 메시지를 사용해 키보드 취소 뒤 파일 메뉴, 마우스 취소 뒤 채팅 입력 포커스를 확인했다. 문서와 복구본이 유지됐고 파일 쓰기나 창 닫기 요청은 없었다. 숨은 탭에서 원래 파일 저장이 실패하면 그 탭으로 돌아가 오류 알림을 닫을 수 있다. 253 r24의 실제 Chrome HWP·HWPX에서 현재 탭의 채팅 초점과 초안, 두 원본을 보존하고 실패한 파일을 다시 저장했다.
- 선행 작업: [R05](<16-architecture-and-validation.md#r05>) · [R06](<16-architecture-and-validation.md#r06>) · [R07](<16-architecture-and-validation.md#r07>) · [R08](<16-architecture-and-validation.md#r08>) · [R10](<16-architecture-and-validation.md#r10>) · [R11](<16-architecture-and-validation.md#r11>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [alignment-macros.ts](<../../apps/editor/src/ui/alignment-macros.ts>) · [reference-index-refresh.ts](<../../apps/editor/src/composition/reference-index-refresh.ts>) · [reference-panel.ts](<../../apps/editor/src/ui/reference-panel.ts>) · [chat-messages.ts](<../../apps/editor/src/ui/chat-messages.ts>) · [native-exit-dialog.ts](<../../apps/editor/src/ui/native-exit-dialog.ts>) · [workspace-recovery.ts](<../../apps/editor/src/composition/workspace-recovery.ts>) · [document-file-actions.ts](<../../apps/editor/src/composition/document-file-actions.ts>) · [reference-citations.ts](<../../apps/editor/src/composition/reference-citations.ts>) · [reference-citation-dialog.ts](<../../apps/editor/src/ui/reference-citation-dialog.ts>) · [document-file-actions.test.ts](<../../apps/editor/tests/document-file-actions.test.ts>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [file-open-close-recovery.json](<../evidence/parallel-implementation-2026-11-22/file-open-close-recovery.json>) · [workbench-lifecycle.json](<../evidence/parallel-implementation-2026-11-22/workbench-lifecycle.json>) · [workbench-tab-cycle.json](<../evidence/parallel-implementation-2026-11-22/workbench-tab-cycle.json>) · [workbench-close.json](<../evidence/parallel-implementation-2026-11-22/workbench-close.json>) · [workbench-exit-transaction.json](<../evidence/parallel-implementation-2026-11-22/workbench-exit-transaction.json>) · [workbench-window-startup-ownership-248.json](<../evidence/parallel-implementation-2026-11-22/workbench-window-startup-ownership-248.json>) · [keyboard-exit-cancel-focus-253.json](<../evidence/parallel-implementation-2026-11-22/keyboard-exit-cancel-focus-253.json>) · [reference-budget-style-history-and-view-journal-253.json](<../evidence/parallel-implementation-2026-11-22/reference-budget-style-history-and-view-journal-253.json>)
- 원래 기록: `PARTIAL;PARALLEL_REVIEW_2026_11_22;GOAL_RESUMED_2026_11_22;INDEPENDENT_WINDOW_STARTUP_OWNERSHIP_248_R2_2026_11_23;KEYBOARD_EXIT_CANCELLATION_RESTORES_FILE_MENU_FOCUS_253_2026_11_23;CHROME_KEYBOARD_EXIT_CANCELLATION_253_R7_2026_11_23;253-r24-hidden-tab-save-notification`

</details>

<details id="r13">
<summary>R13 · iframe와 빌드 패치 의존을 adapter로 격리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PARTIAL** / 한글 **NA**.
- 완료 범위: UI/application에서 contentWindow/global/Studio private import 제거;패치 대상/횟수/hash 불일치 시 빌드 실패;생성물 직접 수정 없음
- 다음 작업: 편집기 연결의 준비 시한과 초기화 실패 전달을 적용했다. Chrome에서 응답이 멈춘 새 문서 탭을 닫아 직전 문서로 돌아가면서 편집 리비전과 복구본 내용·보기를 유지했다. 나머지 Studio 패치 의존과 전송 계층 이관이 남았다. 빌드 매니페스트의 소스 해시와 부트 코드를 실제 배포에 사용한 스테이지 사본에서 가져온다. 복사 직후 원본이 바뀌는 격리 빌드에서 스테이지 해시 및 배포 파일 일치를 확인했다. Windows 독립 실행 묶음의 미주 공용 계약 누락을 복사 단계에서 수정했다. 동봉된 Node에서 공용 계약 6개와 실행기 로드를 확인했고, 루프백의 준비·세션·빈 모델 목록이 응답했다. 미등록 모델 요청은 전송 전에 거절했다. 초기화에 실패한 미저장 새 탭이 탭 한도를 차지하지 않도록 취소 정리를 적용했다. 격리 검사에서 30회 실패 뒤 정상 탭을 열고 앞 문서의 포커스·리비전·복구본을 유지했다. 사용자가 이미 닫은 탭의 늦은 응답과 저장 복구 실패 행도 대조했다. 공식 253 r4 소스의 초기화·탭 수명 Node 검사 24건을 재확인했다. 별도 Chrome 오류 주입은 실행되지 않았다.
- 선행 작업: [R12](<16-architecture-and-validation.md#r12>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [frame-connection-lifecycle.tap](<../evidence/parallel-implementation-2026-11-22/frame-connection-lifecycle.tap>) · [provisional-tab-cancel.json](<../evidence/parallel-implementation-2026-11-22/provisional-tab-cancel.json>) · [editor-staged-source-hash-239.json](<../evidence/parallel-implementation-2026-11-22/editor-staged-source-hash-239.json>) · [windows-standalone-canonical-contracts-253-r3.json](<../evidence/parallel-implementation-2026-11-22/windows-standalone-canonical-contracts-253-r3.json>) · [failed-studio-frame-tab-cleanup.json](<../evidence/parallel-implementation-2026-11-22/failed-studio-frame-tab-cleanup.json>)
- 원래 기록: `PARTIAL;GOAL_RESUMED_2026_11_22;EDITOR_BUILD_STAGED_SOURCE_EVIDENCE_239_2026_11_23;WINDOWS_STANDALONE_CANONICAL_CONTRACTS_253_R3_2026_11_23;FAILED_FRESH_STUDIO_FRAME_CLEANUP_253_CANDIDATE_2026_11_23;FAILED_FRESH_STUDIO_FRAME_CLEANUP_NODE_253_R4_2026_11_23`

</details>

<details id="r14">
<summary>R14 · 기존 상태와 자격증명 호환 최종 검수</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 업무/채팅/탭/설정/매크로/키를 초기화 없이 유지;모듈 간 영역 보존;미지원 새 버전 거부;평문 fallback 없음
- 다음 작업: 구형 v1 업무, 채팅, 중단된 실행, 문서 탭 순서, 폴더, 패널, 저장 매크로를 실제 Chrome에서 함께 복원했다. 구형 복구본의 기존 정보를 유지하며 본문·보기 갱신과 종료 되돌림을 확인했고, Windows DPAPI 테스트 키의 복원·교체·삭제도 확인했다. 나머지 이관 뒤 통합 검증이 남았다. 같은 가져온 스타일을 두 번호키에 지정한 v1 설정을 기존 바이트 그대로 읽도록 수정했다. 합성 HWP·HWPX에서 두 키를 복원하고 한 키만 재할당해 한 번 저장했다. 중복 키·손상·상위 버전 및 대기 중 변경 거절을 포함한 검사 25건을 통과했다. 공식 253 r4의 Chrome 재시작 뒤 두 번호키를 실제로 눌러 같은 가져온 스타일을 적용했다. 서식 메뉴에서 한 키만 한 번 저장하고 Chrome을 다시 실행해 두 키와 원본 보존을 확인했다. v1 보기 기록을 업무·탭·저장 시점으로 구분한다. 오래된 창이 늦게 닫혀도 HWP·HWPX의 최신 스크롤과 커서, 문서 바이트와 복구 토큰, 업무와 채팅을 보존했다. 실제 작업대 종료 콜백과 합성 저장소를 사용했다. 같은 저장 시각을 가진 복구본을 체크포인트 UUID로 구분한다. HWP·HWPX 복구 바이트와 올바른 스크롤·커서를 복원했고, 기존 v1 보기와 UUID 불일치 때의 IDB 보기를 확인했다. 공식 r30 Chrome에서 같은 시각 복구·보기 합성 기록을 넣고 정상 창을 열었다. HWP·HWPX에 최신 UUID의 바이트, 스크롤 300px, 확대 150%, 커서 오프셋 3이 복원됐다. 같은 프로필의 두 번째 기본 창은 제품 잠금이 차단했다. 공식 r31을 담은 격리 Windows 검수판이 실제 WebView2에서 시작했다. 빈 독립 문서 창을 열고 닫은 뒤 같은 ID와 저장 범위로 다시 열었고 별도 폴더의 네이티브 창 기록을 확인했다. 같은 검수판에서 합성 HWP·HWPX 두 건의 닫기 취소와 저장 후 종료를 검증했다. 자동 복구를 끈 상태에서 같은 독립 창을 다시 열었고 미저장 편집과 복구 바이트, 합성 원본이 유지됐다. 검수 호스트를 종료하고 새로 시작해도 두 형식은 같은 창과 탭에서 미저장 상태로 복원됐다. 이전 복구본과 새 IndexedDB·편집기 바이트가 일치했다. 파일 연결 없이 연 합성 문서이며 시스템 선택창과 서명 설치본은 별도다.
- 선행 작업: [R12](<16-architecture-and-validation.md#r12>) · [R13](<16-architecture-and-validation.md#r13>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [connection-store.test.mjs](<../../apps/launcher/tests/connection-store.test.mjs>) · [connection-persistence.test.mjs](<../../apps/launcher/tests/connection-persistence.test.mjs>) · [workspace-state.test.ts](<../../apps/editor/tests/workspace-state.test.ts>) · [legacy-recovery-metadata.json](<../evidence/parallel-implementation-2026-11-22/legacy-recovery-metadata.json>) · [legacy-workspace-exit-metadata.json](<../evidence/parallel-implementation-2026-11-22/legacy-workspace-exit-metadata.json>) · [legacy-dpapi-restart.tap](<../evidence/parallel-implementation-2026-11-22/legacy-dpapi-restart.tap>) · [style-shortcut-v1-shared-package-style-253.json](<../evidence/parallel-implementation-2026-11-22/style-shortcut-v1-shared-package-style-253.json>) · [reference-budget-style-history-and-view-journal-253.json](<../evidence/parallel-implementation-2026-11-22/reference-budget-style-history-and-view-journal-253.json>) · [view-journal-checkpoint-token-253.json](<../evidence/parallel-implementation-2026-11-22/view-journal-checkpoint-token-253.json>) · [windows-tauri-r31-isolated-window-lifecycle-253.json](<../evidence/parallel-implementation-2026-11-22/windows-tauri-r31-isolated-window-lifecycle-253.json>)
- 원래 기록: `VERIFIED_BASE;SCOPED_CHECKLIST_COMPLETION_2026_11_21;GOAL_RESUMED_2026_11_22;STYLE_SHORTCUT_V1_SHARED_STYLE_ID_RESTORE_253_2026_11_23;STYLE_SHORTCUT_V1_SHARED_STYLE_ID_OFFICIAL_253_R4_2026_11_23;253-r24-view-journal-checkpoint;VIEW_JOURNAL_CHECKPOINT_UUID_253_R30;OFFICIAL_R30_SAME_TIMESTAMP_RECOVERY;ISOLATED_WINDOWS_WINDOW_LIFECYCLE_253_R31;ISOLATED_WINDOWS_DIRTY_RECOVERY_253_R31;ISOLATED_WINDOWS_HOST_RESTART_RECOVERY_253_R31`

</details>

<details id="r15">
<summary>R15 · 통합 회귀와 모듈별 변경 영향 검증</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 경계 위반 신규 0;기존 검증 동작 회귀 없음;문서·데이터 보존;가짜와 실제 adapter 계약 일치;미검증 한글 항목 별도 공개
- 다음 작업: 편집기와 실행기·파일 저장 검증 및 11개 모듈 경계를 재검사했다. 독립 한글과 미이관 모듈의 최종 통합은 남았다. 239 기본 배포의 편집기 회귀 검사 2,272건, 실행기 120건, 작업표 검증 12건을 통과했다. 타입 검사와 모듈 경계 진단은 0건이었다. 241 기본 배포의 편집기 2,280건과 실행기 126건을 통과했다. 타입 검사와 모듈 경계 진단은 0건이었다. 242 기본 배포의 편집기 2,284건과 실행기 128건, 작업표 12건을 통과했다. 타입 검사와 모듈 경계 진단은 0건이었다. 패치 없는 엔진 전용 한 건은 제외됐다. 242 r3 기본 배포의 편집기 2,287건, 실행기 128건, 작업표 12건을 통과했다. 타입 검사와 모듈 경계 진단은 0건이었다. 패치 없는 엔진 전용 한 건은 제외됐다. 243 r2 기본 앱의 편집기 2,292건과 실행기 132건을 통과했다. 타입과 640개 파일의 모듈 경계에 진단이 없었다. 캡션 경계를 패치 없는 엔진에서 확인하는 편집기 검사 한 건은 제외했다. 244 r2 기본 앱의 편집기 2,298건과 실행기 132건을 통과했다. 타입과 640개 파일의 모듈 경계에 진단이 없었다. 패치 없는 엔진 전용 캡션 검사 한 건은 제외했다. 245 r2 기본 앱은 편집기 2,300건과 실행기 133건을 통과했다. 타입과 640개 파일의 모듈 경계 진단은 0건이었다. 패치 없는 엔진 전용 캡션 검사 한 건을 제외했다. 공식 246의 편집기 2,302건, 실행기 134건을 통과했다. 타입 진단과 모듈 경계 위반은 0건이었다. 공식 246 r3 편집기의 2,305건과 동일 엔진·실행기의 134건을 통과했다. 타입 오류와 모듈 경계 위반은 0건이었다. 공식 247 편집기 2,306건과 실행기 135건을 통과했고 타입 진단과 모듈 경계 위반은 0건이었다. 완성된 247 r2의 편집기 2,308건과 동일 실행기 135건을 통과했다. 타입 진단 및 모듈 경계 위반은 0건이었다. 공식 248의 편집기 2,311건, 실행기 136건, 타입과 모듈 경계를 검사했다. 패치 없는 엔진에서만 검증하는 편집기 검사 한 건을 제외했다. 공식 248 r2의 편집기 2,311건과 실행기 136건을 통과했다. 타입과 모듈 경계 진단은 0건이었다. 공식 249의 편집기 2,313건과 실행기 137건을 통과했다. 타입과 모듈 경계 진단은 0건이었다. 공식 249 r2의 편집기 2,321건과 실행기 138건을 통과했다. 타입과 모듈 경계 진단은 0건이었다. 공식 251 r3 편집기 2,355건과 실행기 143건을 통과했다. 타입과 모듈 경계 진단은 0건이었다. 공식 252 편집기 2,359건과 실행기 145건을 통과했다. 타입과 모듈 경계 진단은 0건이었다. 공식 253 편집기 2,372건과 실행기 146건을 통과했다. 타입과 모듈 경계 진단은 0건이었다. 공식 253 r3 편집기 2,380건과 실행기 149건을 통과했다. 타입과 모듈 경계 진단은 0건이었다. 공식 253 r4 편집기 2,384건과 실행기 149건을 통과했다. 타입과 모듈 경계 진단은 0건이었다. 공식 253 r5에서 Chrome 편집기 2,396건과 실행기 149건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r6에서 Chrome 편집기 2,401건과 실행기 149건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r8에서 Chrome 편집기 2,407건과 실행기 149건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r10에서 Chrome 편집기 2,420건과 실행기 150건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r11에서 Chrome 편집기 2,423건과 실행기 150건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r13에서 Chrome 편집기 2,426건과 실행기 150건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r15에서 Chrome 편집기 2,428건과 실행기 150건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r16에서 Chrome 편집기 2,429건과 실행기 150건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r17에서 Chrome 편집기 2,431건, 실행기 150건과 작업표 검사 12건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r18에서 Chrome 편집기 2,437건, 실행기 150건과 작업표 검사 12건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r19에서 Chrome 편집기 2,439건, 실행기 150건과 작업표 검사 12건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r20에서 Chrome 편집기 2,440건, 실행기 150건과 작업표 검사 12건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r21에서 Chrome 편집기 2,449건, 실행기 150건과 작업표 검사 12건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r22에서 Chrome 편집기 2,452건, 실행기 150건과 작업표 검사 12건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 공식 253 r23에서 Chrome 편집기 2,453건, 실행기 150건과 작업표 검사 12건이 통과했다. 타입과 모듈 경계 진단은 0건이다. 253 r24에서 Chrome 편집기 2,460건, 실행기 150건, 작업표 12건이 통과했다. 타입과 모듈 경계 오류는 0건이고 패치 없는 엔진 전용 한 건은 건너뛰었다. 253 r25에서 Chrome 편집기 2,464건, 실행기 153건, 작업표 12건을 통과했다. 타입과 모듈 경계 진단은 0건이고 패치 없는 엔진 전용 한 건은 건너뛰었다. 253 r26에서 Chrome 편집기 2,466건, 실행기 156건, 작업표 12건을 통과했다. 타입과 모듈 경계 진단은 0건이고 패치 없는 엔진 전용 한 건은 건너뛰었다. 253 r27에서 Chrome 편집기 2,470건, 실행기 157건, 작업표 12건이 통과했다. 타입과 모듈 경계 진단은 0건이고 패치 없는 엔진 전용 한 건은 건너뛰었다. 253 r29에서 Chrome 편집기 2,472건, 실행기 157건, 작업표 12건이 통과했다. 타입 및 656개 파일의 모듈 진단은 0건이고 패치 없는 엔진 전용 한 건은 건너뛰었다. 253 r30에서 Chrome 편집기 2,475건, 실행기 158건, 작업표 12건이 통과했다. 타입과 모듈 경계 진단은 0건이고 패치 없는 엔진 전용 한 건은 건너뛰었다. Windows에서 LLVM과 로컬 GNU 런타임으로 전체 Tauri cargo check가 성공했다. 저장 재확인 IPC를 포함한 호스트 컴파일을 확인했고 사용되지 않는 메서드 경고 1건이 있었다. 같은 환경의 cargo build도 성공해 공식 253 r30을 포함한 Windows x86-64 개발용 실행 파일과 WebView2 로더를 생성했다. 실행 파일의 PE 정보와 SHA-256을 확인했다. Windows 호스트 단위 검사 35건에서 문서 창, 파일 연결, 최근 문서, 저장과 재읽기를 확인했다. 이 실행 파일의 앱 시작과 서명 설치본 검증은 남았다. 253 r31에서 Chrome 편집기 2,475건, 실행기 158건, 작업표 12건이 통과했다. 타입과 656개 파일의 모듈 경계 진단은 0건이고 패치 없는 엔진 전용 한 건을 건너뛰었다. 공식 r31을 담은 격리 Windows 검수판이 실제 WebView2에서 시작했다. 빈 독립 문서 창을 열고 닫은 뒤 같은 ID와 저장 범위로 다시 열었고 별도 폴더의 네이티브 창 기록을 확인했다. 같은 검수판에서 합성 HWP·HWPX 두 건의 닫기 취소와 저장 후 종료를 검증했다. 자동 복구를 끈 상태에서 같은 독립 창을 다시 열었고 미저장 편집과 복구 바이트, 합성 원본이 유지됐다. 검수 호스트를 종료하고 새로 시작해도 두 형식은 같은 창과 탭에서 미저장 상태로 복원됐다. 이전 복구본과 새 IndexedDB·편집기 바이트가 일치했다. 파일 연결 없이 연 합성 문서이며 시스템 선택창과 서명 설치본은 별도다. 253 r32에서 Chrome 편집기 2,479건, 실행기 159건, 작업표 12건을 통과했다. 타입과 656개 파일의 모듈 경계 진단은 0건이었고 패치 없는 엔진 전용 한 건을 건너뛰었다. r33 독립 실행 묶음에 별첨 조회와 반복 제목 행의 실행기 계약을 포함했다. 동봉 Node의 모듈 구동과 로컬 서버 상태 응답·프런트 해시·종료를 검증했다. 253 r33에서 Chrome 편집기 2,483건, 실행기 159건, 작업표 12건을 통과했다. 타입과 658개 파일의 모듈 경계 진단은 0건이었고 패치 없는 엔진 전용 한 건을 건너뛰었다. 공식 r34는 Chrome 편집기 2,497건, 실행기 159건과 작업표 검사 12건을 통과했다. 타입과 659개 파일의 모듈 경계 진단은 0건이었고 패치 없는 엔진 전용 한 건을 건너뛰었다. 같은 프런트를 담은 별도 Windows 검수판 빌드도 완료했다.
- 선행 작업: [R14](<16-architecture-and-validation.md#r14>)
- 근거: [refactor-work-plan.csv](<../refactor-work-plan.csv>) · [32-modular-refactor-result.md](<../32-modular-refactor-result.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [default-build-239-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-239-regression.json>) · [default-build-241-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-241-regression.json>) · [default-build-242-r2-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-242-r2-regression.json>) · [default-build-242-r3-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-242-r3-regression.json>) · [default-build-243-r2-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-243-r2-regression.json>) · [default-build-244-r2-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-244-r2-regression.json>) · [default-build-245-r2-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-245-r2-regression.json>) · [default-build-246-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-246-regression.json>) · [default-build-246-r3-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-246-r3-regression.json>) · [default-build-247-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-247-regression.json>) · [default-build-247-r2-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-247-r2-regression.json>) · [default-build-248-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-248-regression.json>) · [default-build-248-r2-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-248-r2-regression.json>) · [default-build-249-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-249-regression.json>) · [default-build-249-r2-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-249-r2-regression.json>) · [default-build-251-r3-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-251-r3-regression.json>) · [default-build-252-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-252-regression.json>) · [default-build-253-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-regression.json>) · [default-build-253-r3-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r3-regression.json>) · [default-build-253-r4-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r4-regression.json>) · [default-build-253-r5-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r5-regression.json>) · [default-build-253-r6-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r6-regression.json>) · [default-build-253-r8-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r8-regression.json>) · [default-build-253-r10-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r10-regression.json>) · [default-build-253-r11-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r11-regression.json>) · [default-build-253-r13-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r13-regression.json>) · [default-build-253-r15-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r15-regression.json>) · [default-build-253-r16-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r16-regression.json>) · [default-build-253-r17-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r17-regression.json>) · [default-build-253-r18-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r18-regression.json>) · [default-build-253-r19-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r19-regression.json>) · [default-build-253-r20-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r20-regression.json>) · [default-build-253-r21-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r21-regression.json>) · [default-build-253-r22-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r22-regression.json>) · [default-build-253-r23-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r23-regression.json>) · [default-build-253-r24-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r24-regression.json>) · [default-build-253-r25-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r25-regression.json>) · [default-build-253-r26-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r26-regression.json>) · [default-build-253-r27-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r27-regression.json>) · [default-build-253-r29-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r29-regression.json>) · [default-build-253-r30-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r30-regression.json>) · [windows-tauri-llvm-check-253.json](<../evidence/parallel-implementation-2026-11-22/windows-tauri-llvm-check-253.json>) · [default-build-253-r31-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r31-regression.json>) · [windows-tauri-r31-isolated-window-lifecycle-253.json](<../evidence/parallel-implementation-2026-11-22/windows-tauri-r31-isolated-window-lifecycle-253.json>) · [default-build-253-r32-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r32-regression.json>) · [standalone-launcher-contracts-253-r33.json](<../evidence/parallel-implementation-2026-11-22/standalone-launcher-contracts-253-r33.json>) · [default-build-253-r33-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r33-regression.json>) · [default-build-253-r34-regression.json](<../evidence/parallel-implementation-2026-11-22/default-build-253-r34-regression.json>)
- 원래 기록: `VERIFIED_BASE;SCOPED_CHECKLIST_COMPLETION_2026_11_21;DEFAULT_BUILD_REGRESSION_239_2026_11_23;DEFAULT_BUILD_REGRESSION_241_2026_11_23;DEFAULT_BUILD_REGRESSION_242_R2_2026_11_23;DEFAULT_BUILD_REGRESSION_242_R3_2026_11_23;DEFAULT_BUILD_REGRESSION_243_R2_2026_11_23;DEFAULT_BUILD_REGRESSION_244_R2_2026_11_23;DEFAULT_BUILD_REGRESSION_245_R2_2026_11_23;DEFAULT_246_INTEGRATED_2026_11_23;DEFAULT_246_R3_INTEGRATED_2026_11_23;DEFAULT_247_INTEGRATED_2026_11_23;DEFAULT_247_R2_INTEGRATED_2026_11_23;DEFAULT_248_INTEGRATED_REGRESSION_2026_11_23;DEFAULT_248_R2_INTEGRATED_REGRESSION_2026_11_23;DEFAULT_249_INTEGRATED_REGRESSION_2026_11_23;DEFAULT_249_R2_INTEGRATED_REGRESSION_2026_11_23;DEFAULT_251_R3_INTEGRATED_REGRESSION_2026_11_23;DEFAULT_252_INTEGRATED_REGRESSION_2026_11_23;DEFAULT_253_INTEGRATED_REGRESSION_2026_11_23;DEFAULT_253_R3_INTEGRATED_REGRESSION_2026_11_23;DEFAULT_253_R4_INTEGRATED_REGRESSION_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R5_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R6_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R8_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R10_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R11_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R13_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R15_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R16_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R17_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R18_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R19_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R20_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R21_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R22_2026_11_23;FULL_EDITOR_LAUNCHER_REGRESSION_253_R23_2026_11_23;253-r24-integrated-regression;DEFAULT_253_R25_INTEGRATED_REGRESSION;DEFAULT_253_R26_INTEGRATED_REGRESSION;DEFAULT_253_R27_INTEGRATED_REGRESSION;DEFAULT_253_R29_INTEGRATED_REGRESSION;DEFAULT_253_R30_INTEGRATED_REGRESSION;WINDOWS_TAURI_LLVM_CARGO_CHECK;WINDOWS_TAURI_LLVM_CARGO_BUILD;WINDOWS_TAURI_LLVM_CARGO_TEST_35;DEFAULT_253_R31_INTEGRATED_REGRESSION;ISOLATED_WINDOWS_WINDOW_LIFECYCLE_253_R31;DEFAULT_253_R32_INTEGRATED_REGRESSION;ISOLATED_WINDOWS_DIRTY_RECOVERY_253_R31;ISOLATED_WINDOWS_HOST_RESTART_RECOVERY_253_R31;STANDALONE_LAUNCHER_CONTRACTS_253_R33;DEFAULT_253_R33_INTEGRATED_REGRESSION;DEFAULT_253_R34_INTEGRATED_REGRESSION`

</details>

<details id="g001">
<summary>G001 · rhwp 고정 소스·Rust/WASM 검수 빌드</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 고정 SHA와 추적 패치·실제 WASM 자산 기록
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [93-storage-table-and-memo-ownership.md](<../93-storage-table-and-memo-ownership.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g002">
<summary>G002 · 제3자 고지와 실행 묶음 고지 포함</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 현재 실행 구성의 고지 보존; 최종 배포 전체 법무 완료 아님
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [09-licensing.md](<../09-licensing.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g003">
<summary>G003 · Windows 독립 검수 실행기·포트 분리</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 기존 서버/사용자 문서를 유지하는 새 검수본
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="g004">
<summary>G004 · 앱/엔진 소스와 검수 자산 해시 대조</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ☑ 완료 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: Git LF 정규화·엔진 raw SHA·배포 자산 일치
- 다음 작업: 기록된 범위 유지·관련 변경 시 회귀 검사
- 근거: [96-agent-table-merge.md](<../96-agent-table-merge.md>)
- 원래 기록: `DOCUMENTED_SCOPED_IMPLEMENTATION`

</details>

<details id="n041">
<summary>N041 · 독립 한글에서 복합 코퍼스 일괄 검수</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 합성 본문·쪽 경계·표·그림·필드·명시 글꼴의 HWP/HWPX open→같은 형식 save→reopen·production preservation evidence·published layout·기능 최소조건·입력 SHA 불변
- 다음 작업: 두 쪽에 본문·누름틀·표·그림이 함께 들어 있는 합성 원본을 추가했다. 공식 236 엔진에서 6종×HWP/HWPX 12/12, manifest 계약 3/3을 통과했다. 복합 원본의 기본 요소·배치와 원본 SHA가 유지됐다. 공개 기관 문서 두 개와 공개 예제 네 개를 같은 엔진에서 열어 HWP·HWPX 두 형식으로 저장하고 재열었다. 12개 사본의 본문·표와 원본 해시를 확인했다. Chrome에서는 원본 여섯 개가 열렸고, 네 개에서 셀 편집·되돌리기, 한 개에서 쪽 수 보존 검사에 따른 거절과 원본 유지가 확인됐다. 법무부 원본 한 개는 내려받지 못했다. 공개 HWP의 폭 10.8px 셀에서 세 줄을 입력하면 편집 직후 전체 16쪽과 저장·재열기 후 15쪽으로 달라지는 조건을 확인했다. 한 글자 동일 폭 교체는 Chrome에서 쓰기와 되돌리기, 네이티브 HWP·HWPX 보존을 통과했다. 239 기반 격리 엔진에서 공개 HWP 두 입력과 합성 HWP 두 입력의 글줄 증가·저장·재열기·감소를 검증했다. 표의 쪽과 높이 및 인접 문단이 저장 전후 같았고, 범위 밖 대조 다섯 건의 저장 바이트와 배치가 기존과 일치했다. 공식 240 엔진과 기본 Windows Chrome에서도 공개 HWP를 실제 저장·재열기했다. 글을 추가하면 전체 16쪽과 표 4쪽이 유지됐고, 추가한 글을 지우면 전체 15쪽 및 표 3쪽의 원래 높이로 돌아왔다. 독립 한글 비교가 남았다.
- 근거: [04-compatibility-validation.md](<../04-compatibility-validation.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [combined-engine-corpus-236.json](<../evidence/parallel-implementation-2026-11-22/combined-engine-corpus-236.json>) · [public-corpus-roundtrip-browser-236.json](<../evidence/parallel-implementation-2026-11-22/public-corpus-roundtrip-browser-236.json>) · [public-hwp-table-pagination-diagnostic-236.json](<../evidence/parallel-implementation-2026-11-22/public-hwp-table-pagination-diagnostic-236.json>) · [n041-inline-native-stored-band-candidate.json](<../evidence/parallel-implementation-2026-11-22/n041-inline-native-stored-band-candidate.json>) · [n041-inline-native-stored-band-240.json](<../evidence/parallel-implementation-2026-11-22/n041-inline-native-stored-band-240.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;SYNTHETIC_ENGINE_CORPUS_RUNNER_2026_11_09;COMBINED_HWP_HWPX_ENGINE_CORPUS_2026_11_23;PUBLIC_DOCUMENTS_SAME_ENGINE_CHROME_2026_11_23;PUBLIC_HWP_TABLE_PAGINATION_ROOT_CAUSE_2026_11_23;INLINE_HWP_STORED_BAND_NATIVE_CANDIDATE_2026_11_23;INLINE_HWP_STORED_BAND_NATIVE_AND_CHROME_240_2026_11_23`

</details>

<details id="n042">
<summary>N042 · 한글·Jueony 인쇄/PDF 조판 비교</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 같은 글꼴·DPI·용지와 실제 page definition을 봉인한 Jueony published layout baseline·쪽 수/텍스트 재조판/개체 위치 결함 분류·교차 생산자와 글꼴 지문 fail-closed
- 다음 작업: A4 가로 PDF 두 장에 합성 문서 5쪽을 모아찍고 용지 크기와 원본 바이트를 확인했다. Jueony의 HWP/HWPX 조판 기준 2건 통과. 넓은 창의 미리보기 여백을 용지 너비에 맞게 수정했다. HWP Letter 세로 홀수 역순과 HWPX A4 가로 짝수 모아찍기를 Chrome의 넓고 좁은 창에서 검증했다. PDF 3장의 크기, 쪽 순서와 렌더링, 원본 보존을 대조했다. 독립 한글 PDF·폰트·실물 출력 비교가 남았다. 242 일반 인쇄의 Chrome PDF에서 HWP·HWPX 구역별 A4 세로, A4 가로, 180.3×241.7mm 사용자 용지를 한 쪽씩 출력했다. 오른쪽·하단과 한글·영문 표식, PDF 쪽 크기 및 원본을 대조했고 두 형식의 출력 세 쪽이 픽셀 단위로 일치했다.
- 상위 항목: [B019](<15-output-and-tools.md#b019>) 인쇄 미리 보기
- 근거: [04-compatibility-validation.md](<../04-compatibility-validation.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [print-imposition-preview-padding-236.json](<../evidence/parallel-implementation-2026-11-22/print-imposition-preview-padding-236.json>) · [chrome-mixed-paper-sizes-print-242.json](<../evidence/parallel-implementation-2026-11-22/chrome-mixed-paper-sizes-print-242.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;JUEONY_PRINT_LAYOUT_BASELINE_2026_11_09;IMPOSITION_PREVIEW_PAPER_MARGIN_2026_11_23;CHROME_PRINT_MIXED_SECTION_PAPER_SIZES_242_2026_11_23`

</details>

<details id="n043">
<summary>N043 · 실제 Windows 파일 picker·권한·외부 수정</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: picker 취소 no-op와 봉인 증거 preflight 뒤 temp write/flush·final probe/revalidate·atomic compare-replace/readback을 순서화하고 race에는 replace 0회·실패에는 cleanup을 요구하며 committed 뒤 readback 문제는 save-state-uncertain과 reopen으로 분류해 원본 불변을 주장하지 않음
- 다음 작업: Windows 파일의 권한·잠금·외부 수정·HWP/HWPX/HWT 사본 보존 11건을 검증했다. 개발판의 실제 파일 선택창에서 합성 HWP·HWPX를 열고 사본의 바이트 또는 XML 본문을 확인했다. Chrome과 변경된 Windows 개발판에서 외부 수정 원인과 다른 이름 저장·재열기 안내를 확인했다. Windows 저장 선택창으로 편집 내용을 별도 HWPX에 저장했고 디스크 원본과 사본의 본문이 각각 보존됐다. 외부 프로그램이 바꾼 원본 경로를 다른 이름으로 저장에서 다시 골라도 저장을 거절한다. Windows 디스크의 HWP·HWPX에서 기존 원본과 사용자 편집을 보존하고, 다른 폴더의 동명 사본은 저장·재열기했다. 일반 저장과 기존 저장·복구 29건도 통과했다. 최신 검사는 Chrome 저장 선택 반환값을 제어했고 Windows Rust 경로 처리도 별도로 확인했다. 기관 ACL과 서명 설치본은 별도다. 같은 바이트의 별개 파일이 열린 원본 경로를 차지하면 Windows 파일 ID로 구분한다. 기본 241 Chrome과 실제 Windows 저장 코드를 연결한 HWP·HWPX 시험에서 일반 저장과 같은 경로의 다른 이름 저장이 모두 거절됐다. 옮긴 원본과 교체 파일이 유지됐고, 별도 폴더의 동명 사본은 정상 저장·재열기했다. 이 검수는 선택 결과를 테스트 브리지가 제공했다. 242 실제 Windows 앱의 열기와 다른 이름으로 저장 창에서도 HWP·HWPX를 대조했다. 내용은 같고 파일 ID가 다른 대체물에 OS 교체 확인을 한 뒤에도 앱 저장은 거절됐다. 별도 폴더의 같은 이름은 새 연결로 저장하고 원래 형식으로 다시 열었다. Windows 파일 열기에서 같은 Win32 파일 ID의 하드링크로 HWP·HWPX를 선택하면 미저장 탭을 다시 활성화한다. 공식 245 r2와 수정 후보를 실제 WebView2로 대조했다. 바이트가 같고 파일 ID가 다른 복제본은 별도 탭으로 열렸고 파일 쓰기는 없었다. 공식 246을 임베드한 Windows WebView2에서도 실제 파일 열기 창에서 HWP·HWPX 하드링크의 기존 탭 재사용과 별도 파일 ID의 독립 탭을 확인했다. 공식 246의 Windows에서 하드링크로 미저장 탭을 다시 선택한 뒤 원본 경로를 같은 바이트의 새 파일 ID로 교체했다. 두 형식 모두 일반 저장과 같은 경로의 다른 이름 저장을 거절했다. 공식 246 Windows에서 미저장 문서의 상위 폴더를 옮긴 뒤 무관한 같은 이름의 문서와 이동한 원본을 별도 탭에 열었다. 옛 폴더 자리에 일반 파일이 있어도 새 문서를 열 수 있었고, 사라진 경로로 저장을 시도하면 기존 미저장 편집을 유지했다. 공식 247의 실제 Windows에서 HWPX의 상위 폴더 이동 뒤 정상 열기와 기존 미저장 탭 유지, 사라진 원본 경로의 저장 거절을 재확인했다. 공식 247의 두 실제 Windows 창에서 같은 원본을 열고 각자 편집했다. 먼저 저장한 파일이 유지됐고, 두 번째 저장 요청은 화면과 네이티브 저장 브로커의 별도 검증에서 차단됐다. HWP·HWPX의 두 번째 창은 미저장 편집과 파일 연결을 유지했다. 공식 247의 두 실제 Windows 창에서 같은 원본을 가리키는 네이티브 쓰기 요청을 응답 전에 함께 보냈다. HWP·HWPX 각각 한 요청만 저장됐고 다른 요청은 원본 변경을 감지해 거절됐다. 저장한 파일을 다시 열어 원문과 해시를 대조했고 두 창의 편집 내용은 보존됐다. 공식 247 Windows에서 HWP·HWPX의 편집 도중 원본을 읽기 전용으로 바꿨다. 일반 저장은 거절됐고 원본과 미저장 편집은 유지됐다. 쓰기 가능한 다른 경로의 사본은 저장·재열기에 성공했다. 합성 HWP·HWPX에서 Windows 쓰기 응답 뒤 재읽기가 실패하면 저장 확인 불가를 알린다. 열린 편집과 기존 원본 연결을 유지했고, 원본이 바뀐 상태의 재시도는 쓰기 전에 거절했다. Windows 호스트가 파일 교체 뒤 재읽기 실패를 저장 결과 확인 불가로 전달한다. 실제 Windows 저장 검사 13건과 모의 IPC에서 이전 지문과 열린 편집을 유지하고 반복 덮어쓰기를 차단했다. 이전 컴파일 시도는 MSVC 링커 부재와 GNU Tauri 빌드 스크립트 문제로 중단됐다. 모의 IPC의 HWP·HWPX에서 파일 쓰기 응답이 사라져도 저장 결과 확인 불가로 표시했다. 이전 지문과 미저장 편집을 유지하고 두 번째 기록을 차단했다. Windows에서 LLVM과 로컬 GNU 런타임으로 전체 Tauri cargo check가 성공했다. 저장 재확인 IPC를 포함한 호스트 컴파일을 확인했고 사용되지 않는 메서드 경고 1건이 있었다. 같은 환경의 cargo build도 성공해 공식 253 r30을 포함한 Windows x86-64 개발용 실행 파일과 WebView2 로더를 생성했다. 실행 파일의 PE 정보와 SHA-256을 확인했다. Windows 호스트 단위 검사 35건에서 문서 창, 파일 연결, 최근 문서, 저장과 재읽기를 확인했다. 이 실행 파일의 앱 시작과 서명 설치본 검증은 남았다. r31 실제 Windows의 최근 문서 HWP·HWPX에서 같은 바이트·다른 파일 ID 교체의 사전 거절과 원래 ID를 되돌린 뒤 같은 연결 저장을 확인했다. 사라지거나 바뀐 원본을 원본 충돌로 분류하는 r34 검수판 빌드를 완료했다. 수정한 WebView2 안내의 실사용 검증은 남았다.
- 상위 항목: [B010](<05-files-storage-recovery.md#b010>) 저장
- 근거: [12-mvp-implementation.md](<../12-mvp-implementation.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [verify-native-file-storage.mjs](<../../apps/editor/scripts/verify-native-file-storage.mjs>) · [verify-agent-files.mjs](<../../apps/editor/scripts/verify-agent-files.mjs>) · [windows-same-path-save-as-conflict-236.json](<../evidence/parallel-implementation-2026-11-22/windows-same-path-save-as-conflict-236.json>) · [windows-moved-file-identity-241.json](<../evidence/parallel-implementation-2026-11-22/windows-moved-file-identity-241.json>) · [windows-native-picker-moved-file-242.json](<../evidence/parallel-implementation-2026-11-22/windows-native-picker-moved-file-242.json>) · [windows-native-open-hardlink-245-r2.json](<../evidence/parallel-implementation-2026-11-22/windows-native-open-hardlink-245-r2.json>) · [windows-native-open-hardlink-246.json](<../evidence/parallel-implementation-2026-11-22/windows-native-open-hardlink-246.json>) · [windows-native-hardlink-replacement-save-246.json](<../evidence/parallel-implementation-2026-11-22/windows-native-hardlink-replacement-save-246.json>) · [windows-native-open-stale-parent-246.json](<../evidence/parallel-implementation-2026-11-22/windows-native-open-stale-parent-246.json>) · [windows-native-open-stale-parent-247.json](<../evidence/parallel-implementation-2026-11-22/windows-native-open-stale-parent-247.json>) · [windows-native-two-window-save-conflict-247.json](<../evidence/parallel-implementation-2026-11-22/windows-native-two-window-save-conflict-247.json>) · [windows-native-overlapping-write-cas-247.json](<../evidence/parallel-implementation-2026-11-22/windows-native-overlapping-write-cas-247.json>) · [windows-native-readonly-attribute-save-247.json](<../evidence/parallel-implementation-2026-11-22/windows-native-readonly-attribute-save-247.json>) · [committed-save-readback-state-253.json](<../evidence/parallel-implementation-2026-11-22/committed-save-readback-state-253.json>) · [host-owner-window-edge-native-readback-253.json](<../evidence/parallel-implementation-2026-11-22/host-owner-window-edge-native-readback-253.json>) · [revoked-reference-access-and-lost-save-response-253.json](<../evidence/parallel-implementation-2026-11-22/revoked-reference-access-and-lost-save-response-253.json>) · [windows-tauri-llvm-check-253.json](<../evidence/parallel-implementation-2026-11-22/windows-tauri-llvm-check-253.json>) · [native-recent-bound-source-conflict-253.json](<../evidence/parallel-implementation-2026-11-22/native-recent-bound-source-conflict-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;WINDOWS_FILE_PREFLIGHT_POLICY_2026_11_09;WINDOWS_ATOMIC_SAVE_COORDINATOR_2026_11_09;SCOPED_CHECKLIST_COMPLETION_2026_11_21;SAME_PATH_SAVE_AS_EXTERNAL_REPLACEMENT_GUARD_2026_11_23;WINDOWS_MOVED_FILE_IDENTITY_SAME_PATH_SAVE_241_2026_11_23;ACTUAL_WINDOWS_PICKERS_EQUIVALENT_REPLACEMENT_242_2026_11_23;NATIVE_WINDOWS_HARDLINK_OPEN_245_2026_11_23;DEFAULT_246_INTEGRATED_2026_11_23;WINDOWS_HARDLINK_REPLACEMENT_SAVE_246_2026_11_23;WINDOWS_NATIVE_STALE_PARENT_OPEN_246_2026_11_23;DEFAULT_247_INTEGRATED_2026_11_23;WINDOWS_TWO_WINDOW_SAVE_CONFLICT_247_2026_11_23;WINDOWS_OVERLAPPING_NATIVE_WRITE_247_2026_11_23;WINDOWS_NATIVE_READONLY_SOURCE_SAVE_AS_247_2026_11_23;COMMITTED_SAVE_READBACK_UNCERTAIN_RESULT_253_2026_11_23;WINDOWS_COMMITTED_NATIVE_READBACK_STATUS_253_R21_2026_11_23;LOST_NATIVE_CLOSE_RESPONSE_253_R22_2026_11_23;WINDOWS_TAURI_LLVM_CARGO_CHECK;WINDOWS_TAURI_LLVM_CARGO_BUILD;WINDOWS_TAURI_LLVM_CARGO_TEST_35;NATIVE_RECENT_BOUND_SOURCE_CONFLICT_253_R34`

</details>

<details id="n044">
<summary>N044 · 비정상 종료·저장 실패·복구 통합</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 별도 v1 checkpoint·IndexedDB CAS와 document lifecycle을 실제 설치 Edge 157의 격리 IndexedDB에서 commit·strict transaction complete·CAS conflict·blocked/versionchange fail-closed 분류까지 검증 실제 앱 업무 저장소의 복구본 쓰기·삭제와 창 종료도 최신 기록 대조 및 엄격한 트랜잭션 완료에 연결.
- 다음 작업: 실제 Chrome 프로세스를 강제 종료한 뒤 HWP·HWPX 미저장 편집을 복구하고 원본을 확인했다. 구형 복구본의 기존 정보와 새 체크포인트를 보존하며 다른 창의 오래된 쓰기·닫기를 차단했다. 암호 저장 후 평문 복구본 제거와 저장 실패 복구 기록을 유지한다. 같은 업무의 HWP 복구본 쓰기만 실패하고 HWPX 체크포인트가 저장된 상태에서 Chrome을 강제 종료했다. 두 형식의 이름·탭 순서·원래 연결과 커서를 복원했다. HWP는 직전 복구본으로, HWPX는 새 체크포인트로 돌아왔고 일반 파일 저장 여부에 따라 수정 상태가 구분됐다. OS 전체 장애·저장 장치 장애 검증이 남았다. 실제 Windows의 공유 잠금에서 원본을 읽을 수 있어도 교체가 거절되는 HWP·HWPX를 검증했다. 같은 탭에서 새 편집의 체크포인트를 쓴 뒤 잠금을 해제하고 기존 연결에 저장·재열기했다. Windows 앱에 운영체제 오류를 표시하고 Chrome의 기존 안내를 대조했다. 실제 Windows 검수 앱 프로세스를 종료하고 재실행해 HWP·HWPX의 탭과 수정 상태, 체크포인트를 대조했다. 검수 도구에서 원본 ID·지문을 확인한 뒤 복구 탭의 Windows 저장 창에서 원본을 선택했다. 새 연결의 후속 일반 저장과 재열기를 확인했다. 242 r2의 실제 Windows WebView2에서 강제 종료 뒤 복원한 HWP·HWPX 탭의 다른 이름으로 저장 창을 취소했다. 탭·미저장 편집·커서와 체크포인트 봉인이 유지됐다. 원본과 다른 폴더로 저장해 새 파일 연결을 얻었고, 같은 탭의 일반 저장과 원래 형식으로 재열기를 확인했다. 원본의 Windows 파일 ID와 바이트도 일치했다. 다른 이름 저장이 끝났다는 확인을 받은 탭에 새 이름과 저장 바이트를 봉인한다. 격리 244 Windows WebView2의 실제 HWP·HWPX는 재실행 뒤 새 이름과 저장 완료 상태를 복원했고, 원본과 저장한 사본의 바이트를 대조했다. Windows 파일 연결은 실행 중인 프로세스에서만 사용했다. 245 r2 Chrome에서도 같은 저장·재실행 경계를 확인했다. 245 r2 임베드의 실제 Windows WebView2에서도 HWP·HWPX를 별도로 저장하고 즉시 재실행해 새 이름과 저장 완료 상태를 확인했다. 같은 탭의 복구 바이트가 디스크 사본과 일치했고 원본이 유지됐다. 하드링크로 다시 연 미저장 탭에서 원본 파일 ID가 바뀌면 같은 원본의 저장을 거절하고 미저장 수정과 원본 연결을 유지한다. 공식 246의 실제 Windows에서 별도 경로의 HWP·HWPX만 저장하고 같은 엔진으로 내용을 재확인했다. 공식 247의 두 실제 Windows 창에서 같은 원본을 열고 각자 편집했다. 먼저 저장한 파일이 유지됐고, 두 번째 저장 요청은 화면과 네이티브 저장 브로커의 별도 검증에서 차단됐다. HWP·HWPX의 두 번째 창은 미저장 편집과 파일 연결을 유지했다. 공식 247의 두 실제 Windows 창에서 같은 원본을 가리키는 네이티브 쓰기 요청을 응답 전에 함께 보냈다. HWP·HWPX 각각 한 요청만 저장됐고 다른 요청은 원본 변경을 감지해 거절됐다. 저장한 파일을 다시 열어 원문과 해시를 대조했고 두 창의 편집 내용은 보존됐다. 공식 247 Windows에서 HWP·HWPX의 편집 도중 원본을 읽기 전용으로 바꿨다. 일반 저장은 거절됐고 원본과 미저장 편집은 유지됐다. 쓰기 가능한 다른 경로의 사본은 저장·재열기에 성공했다. 모의 IndexedDB의 첫 복구 체크포인트 트랜잭션을 중단했다. 업무에 다시 들어왔을 때 탭을 만들기 전에 실패한 문서만 다시 열렸고, 원본 연결·복구 바이트와 기존 탭을 보존했다. 오래된 체크포인트 실패 뒤 새 문서 또는 새 편집이 관측되면 다음 예약을 유지한다. 같은 탭의 실제 포트·모의 IndexedDB에서 HWP↔HWPX 복구본과 다른 창의 최신 복구본 보존을 대조했다. 같은 저장 시각을 가진 복구본을 체크포인트 UUID로 구분한다. HWP·HWPX 복구 바이트와 올바른 스크롤·커서를 복원했고, 기존 v1 보기와 UUID 불일치 때의 IDB 보기를 확인했다. 공식 r30 Chrome에서 같은 시각 복구·보기 합성 기록을 넣고 정상 창을 열었다. HWP·HWPX에 최신 UUID의 바이트, 스크롤 300px, 확대 150%, 커서 오프셋 3이 복원됐다. 같은 프로필의 두 번째 기본 창은 제품 잠금이 차단했다. 공식 r31을 담은 격리 Windows 검수판이 실제 WebView2에서 시작했다. 빈 독립 문서 창을 열고 닫은 뒤 같은 ID와 저장 범위로 다시 열었고 별도 폴더의 네이티브 창 기록을 확인했다. 같은 검수판에서 합성 HWP·HWPX 두 건의 닫기 취소와 저장 후 종료를 검증했다. 자동 복구를 끈 상태에서 같은 독립 창을 다시 열었고 미저장 편집과 복구 바이트, 합성 원본이 유지됐다. 검수 호스트를 종료하고 새로 시작해도 두 형식은 같은 창과 탭에서 미저장 상태로 복원됐다. 이전 복구본과 새 IndexedDB·편집기 바이트가 일치했다. 파일 연결 없이 연 합성 문서이며 시스템 선택창과 서명 설치본은 별도다.
- 상위 항목: [B010](<05-files-storage-recovery.md#b010>) 저장
- 근거: [37-basic-editing-state-result.md](<../37-basic-editing-state-result.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [indexeddb-recovery-checkpoint-n044.ts](<../../apps/editor/src/adapters/storage/indexeddb-recovery-checkpoint-n044.ts>) · [recovery-checkpoint-lifecycle-n044.ts](<../../apps/editor/src/composition/recovery-checkpoint-lifecycle-n044.ts>) · [verify-recovery-checkpoint-browser-n044.mjs](<../../apps/editor/scripts/verify-recovery-checkpoint-browser-n044.mjs>) · [recovery-checkpoint-browser-n044.ts](<../../apps/editor/scripts/fixtures/recovery-checkpoint-browser-n044.ts>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [verify-recovery-integrity.mjs](<../../apps/editor/scripts/verify-recovery-integrity.mjs>) · [verify-close-recovery.mjs](<../../apps/editor/scripts/verify-close-recovery.mjs>) · [indexeddb-workspace.ts](<../../apps/editor/src/adapters/storage/indexeddb-workspace.ts>) · [verify-document-lifecycle.mjs](<../../apps/editor/scripts/verify-document-lifecycle.mjs>) · [verify-workspace-checkpoint-webview.mjs](<../../apps/editor/scripts/verify-workspace-checkpoint-webview.mjs>) · [106-recovery-integrity.md](<../106-recovery-integrity.md>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [file-open-close-recovery.json](<../evidence/parallel-implementation-2026-11-22/file-open-close-recovery.json>) · [legacy-recovery-metadata.json](<../evidence/parallel-implementation-2026-11-22/legacy-recovery-metadata.json>) · [legacy-workspace-exit-metadata.json](<../evidence/parallel-implementation-2026-11-22/legacy-workspace-exit-metadata.json>) · [two-tab-checkpoint-abort-chrome-restart-236.json](<../evidence/parallel-implementation-2026-11-22/two-tab-checkpoint-abort-chrome-restart-236.json>) · [windows-broker-save-lock-recovery-241.json](<../evidence/parallel-implementation-2026-11-22/windows-broker-save-lock-recovery-241.json>) · [windows-native-recovery-after-process-restart-242.json](<../evidence/parallel-implementation-2026-11-22/windows-native-recovery-after-process-restart-242.json>) · [windows-recovered-native-save-as-cancel-242.json](<../evidence/parallel-implementation-2026-11-22/windows-recovered-native-save-as-cancel-242.json>) · [save-as-restart-checkpoint-245.json](<../evidence/parallel-implementation-2026-11-22/save-as-restart-checkpoint-245.json>) · [windows-native-hardlink-replacement-save-246.json](<../evidence/parallel-implementation-2026-11-22/windows-native-hardlink-replacement-save-246.json>) · [windows-native-two-window-save-conflict-247.json](<../evidence/parallel-implementation-2026-11-22/windows-native-two-window-save-conflict-247.json>) · [windows-native-overlapping-write-cas-247.json](<../evidence/parallel-implementation-2026-11-22/windows-native-overlapping-write-cas-247.json>) · [windows-native-readonly-attribute-save-247.json](<../evidence/parallel-implementation-2026-11-22/windows-native-readonly-attribute-save-247.json>) · [workspace-checkpoint-retry-253.json](<../evidence/parallel-implementation-2026-11-22/workspace-checkpoint-retry-253.json>) · [recovery-owner-and-nested-cell-citation-253.json](<../evidence/parallel-implementation-2026-11-22/recovery-owner-and-nested-cell-citation-253.json>) · [view-journal-checkpoint-token-253.json](<../evidence/parallel-implementation-2026-11-22/view-journal-checkpoint-token-253.json>) · [windows-tauri-r31-isolated-window-lifecycle-253.json](<../evidence/parallel-implementation-2026-11-22/windows-tauri-r31-isolated-window-lifecycle-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;RECOVERY_CHECKPOINT_TRANSACTION_2026_11_09;INDEXEDDB_RECOVERY_CHECKPOINT_CAS_2026_11_09;RECOVERY_CHECKPOINT_LIFECYCLE_2026_11_09;EDGE_INDEXEDDB_RECOVERY_VERIFICATION_2026_11_09;SCOPED_CHECKLIST_COMPLETION_2026_11_21;WORKSPACE_STRICT_CHECKPOINT_2026_11_22;PARALLEL_REVIEW_2026_11_22;GOAL_RESUMED_2026_11_22;TWO_TAB_ISOLATED_CHECKPOINT_FAILURE_RESTART_2026_11_23;WINDOWS_OS_LOCK_RECOVERY_AND_INLINE_SAVE_NOTICE_241_2026_11_23;WINDOWS_WEBVIEW_NATIVE_RESTART_WITH_EXPLICIT_ORIGINAL_RESELECTION_242_2026_11_23;WINDOWS_RECOVERED_NATIVE_SAVE_AS_CANCEL_RETRY_242_2026_11_23;SAVE_AS_CHECKPOINT_AFTER_IMMEDIATE_RESTART_245_2026_11_23;OFFICIAL_WINDOWS_SAVE_AS_CHECKPOINT_245_R2_2026_11_23;WINDOWS_HARDLINK_REPLACEMENT_SAVE_246_2026_11_23;WINDOWS_TWO_WINDOW_SAVE_CONFLICT_247_2026_11_23;WINDOWS_OVERLAPPING_NATIVE_WRITE_247_2026_11_23;WINDOWS_NATIVE_READONLY_SOURCE_SAVE_AS_247_2026_11_23;RETRY_UNOPENED_WORKSPACE_CHECKPOINT_253_2026_11_23;DELAYED_CHECKPOINT_NEW_OWNER_SCHEDULE_253_R20_2026_11_23;VIEW_JOURNAL_CHECKPOINT_UUID_253_R30;OFFICIAL_R30_SAME_TIMESTAMP_RECOVERY;ISOLATED_WINDOWS_WINDOW_LIFECYCLE_253_R31;ISOLATED_WINDOWS_DIRTY_RECOVERY_253_R31;ISOLATED_WINDOWS_HOST_RESTART_RECOVERY_253_R31`

</details>

<details id="n045">
<summary>N045 · 기관 배포용 완전 오프라인 자산/허용 서버 정책</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NA**.
- 완료 범위: 로컬 WASM·런타임·폰트·third-party notices·hash와 기관 endpoint allowlist를 fail-closed 검사하고 외부 URL을 분류하는 오프라인 번들 감사 계약
- 다음 작업: 기관 오프라인 빌드의 로컬 파일 305개와 공식 WebView2 고정 런타임·약관·고지를 검증했다. 실제 Windows WebView2 검수 창에서 HWPX와 외부 모델 기본 거절을 확인했다. 수정 사항이 포함된 236 기관 오프라인 빌드도 고정 WebView2로 실행했다. HWPX의 값, 외부 웹 요청 0건, 빈 허용 목록의 외부 모델 및 브라우저 OAuth 차단을 다시 확인했다. 고정 WebView2에서 시험용 HTTPS 허용 경로의 연결·조회 도구는 통과했고 같은 호스트의 다른 경로 및 다른 호스트는 호출 전에 차단됐다. 모델 목록의 예비 요청도 실제 전송 경로를 확인하도록 고쳤으며 허용 경로의 기존 조회를 확인했다. 런처 112건이 통과했다. 기관 서명 설치본과 실제 기관망이 남았다. 241 기관 오프라인 빌드의 Chrome에서 외부 HTTP를 차단한 채 HWP·HWPX 두 쪽을 열었다. 루프백에서 엔진과 D2Coding·고운바탕을 읽고 각 쪽의 글자 배치·굵기·크기·기울임·색상을 대조했다. 외부 요청과 로드 오류는 0건이었다. 248 r2 기관 오프라인 번들의 로컬 파일 304개와 고정 WebView2를 감사했다. 실제 고정 WebView2에서 HWPX를 열고 빈 허용 목록의 외부 모델과 OAuth 차단을 확인했다. 같은 번들의 Chrome에서 HWP·HWPX 각각 두 쪽을 로컬 글꼴로 렌더링했고 외부 웹 요청은 0건이었다. 공식 253의 기관 오프라인 빌드에서 로컬 파일 304개와 WebView2 고정 런타임을 감사했다. 오프라인 계약 검사 7건과 합성 문서의 화면 실행 사전 준비를 확인했다. 실제 고정 WebView2·Chrome 화면은 승인 대기다.
- 근거: [06-license-inventory.md](<../06-license-inventory.md>) · [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [offline-font-source-patches.mjs](<../../apps/editor/scripts/integration/offline-font-source-patches.mjs>) · [offline-font-source-patches.test.ts](<../../apps/editor/tests/offline-font-source-patches.test.ts>) · [n045-offline-contract.mjs](<../../apps/editor/scripts/lib/n045-offline-contract.mjs>) · [n045-offline-contract.test.ts](<../../apps/editor/tests/n045-offline-contract.test.ts>) · [146-ieumoffice-followup.md](<../146-ieumoffice-followup.md>) · [manifest.json](<../evidence/ieum-followup-2026-11-21/manifest.json>) · [147-checklist-completion.md](<../147-checklist-completion.md>) · [manifest.json](<../evidence/checklist-completion-2026-11-21/manifest.json>) · [institution-offline-fixed-webview-236.json](<../evidence/parallel-implementation-2026-11-22/institution-offline-fixed-webview-236.json>) · [institution-https-wire-policy-236.json](<../evidence/parallel-implementation-2026-11-22/institution-https-wire-policy-236.json>) · [institution-offline-assets-chrome-241.json](<../evidence/parallel-implementation-2026-11-22/institution-offline-assets-chrome-241.json>) · [institution-offline-assets-248-r2.json](<../evidence/parallel-implementation-2026-11-22/institution-offline-assets-248-r2.json>) · [institution-offline-assets-253.json](<../evidence/parallel-implementation-2026-11-22/institution-offline-assets-253.json>)
- 원래 기록: `EXPLICIT_REMAINING_OR_AUDIT;OFFLINE_BUNDLE_AUDIT_2026_11_09;CDN_FONT_LITERALS_REMOVED_256;EXTERNAL_ENDPOINTS_REMAINING_5;WEBVIEW2_FIXED_RUNTIME_MANIFEST_2026_11_09;FAIL_OFFLINE_BUNDLE;SCOPED_IEUM_FOLLOWUP_2026_11_21;OFFLINE_PROFILE_FIXED_WEBVIEW_236_2026_11_23;EXACT_MODEL_DISCOVERY_WIRE_ENDPOINT_POLICY_2026_11_23;INSTITUTION_OFFLINE_BUNDLED_FONTS_CHROME_241_2026_11_23;INSTITUTION_FIXED_WEBVIEW2_CHROME_248_R2_2026_11_23;INSTITUTION_OFFLINE_ASSETS_STATIC_253_2026_11_23`

</details>

<details id="n047">
<summary>N047 · 제품 라이선스·제3자 고지 열람</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☐ 미구현 / 검증 ☐ 미검증 / Agent — 해당 없음.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NA**.
- 완료 범위: 제품과 함께 배포하는 Jueony·rhwp·svg2pdf·Rust crate·글꼴의 라이선스 전문과 제3자 고지를 설치본에 넣고 앱 안에서 열람
- 다음 작업: 설치본의 고지 파일 목록을 확정하고 도움말 메뉴에서 라이선스 창을 연다. N045의 third-party notices 범위를 MVP로 옮긴 항목이다.
- 근거: [06-license-inventory.md](<../06-license-inventory.md>) · [Package-NativeEditor.ps1](<../../scripts/Package-NativeEditor.ps1>)
- 원래 기록: `MISSING;NOT_RUN;ADDED_2026_12_04`

</details>

## 함께 보는 기능

- [파일·저장·복구·형식 보존](<05-files-storage-recovery.md>)
- [AI 연결·Agent 실행](<02-agent-and-models.md>)
- [상태 저장·환경·선택 복원](<13-state-and-preferences.md>)

이 파일은 자동 생성한다. 상태는 [CSV](<../jueony-work-checklist.csv>)에서, 기능 배치는 [분류 원본](<../checklist-features.json>)에서 수정한다.
