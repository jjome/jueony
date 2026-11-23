# 머리말·각주·필드·책갈피

[← 종합 진행 현황](<../jueony-progress.md>) · [전체 검색](<../jueony-work-checklist.html>) · [완료 규칙](<../97-master-work-checklist.md>)

머리말·꼬리말, 각주·미주, 필드·날짜·상호 참조·책갈피·링크.

## 진행 요약

실행 작업 **9개**, 상위 범위 **11개**. CSV의 기록을 기능별로 표시한 문서다.

| 구분 | 실행 작업 | 상위 범위 |
| :--- | :---: | :---: |
| 구현 | 완료 🟢 **9/9** · 부분 0 | 완료 0/11 · 부분 10 · 미구현 1 |
| 검증 | 완료 0/9 · 부분 9 | 완료 0/11 · 부분 6 · 미검증 5 |
| Agent 연결 | 연결 🟢 **8/8** · 부분 0 · 해당 없음 1 | 연결 0/11 · 부분 2 · 미연결 9 |

☑ 완료/연결 · ◐ 부분 · ☐ 대기 · ? 재점검 · — 해당 없음. 검증 완료에는 필요한 한글 직접 비교도 포함한다. 구현 완료만으로 세 축 완료가 되지 않는다.

상위 범위는 세 축 완료 **0/11개**다. 세부 작업 완료 수와 분리해서 읽는다.

## 먼저 할 일

- **검증** [A018](<10-headers-notes-fields.md#a018>) **본문 점 책갈피 추가** — 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- **검증** [A019](<10-headers-notes-fields.md#a019>) **본문 책갈피 이름 변경** — 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- **검증** [A020](<10-headers-notes-fields.md#a020>) **본문 책갈피 삭제** — 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.

## 기능별 작업표

관련된 상위 기능과 실행 작업을 함께 묶었다. 각 표는 최대 8개 항목이며, 완료된 항목도 같은 표에 유지한다. ID를 누르면 아래의 완료조건·근거로 이동한다. **범위** 행은 상위 점검, **작업** 행은 실행 작업으로 중복 집계하지 않는다.

- [입력 · 상위 기능 점검](<#work-1>)
- [각주](<#work-2>)
- [책갈피](<#work-3>)
- [머리말·꼬리말](<#work-4>)

<a id="work-1"></a>

### 입력 · 상위 기능 점검

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B077](<10-headers-notes-fields.md#b077>) · 범위 | 필드 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B078](<10-headers-notes-fields.md#b078>) · 범위 | 양식 개체 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B086](<10-headers-notes-fields.md#b086>) · 범위 | 미주 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [B087](<10-headers-notes-fields.md#b087>) · 범위 | 각주·미주 모양 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B088](<10-headers-notes-fields.md#b088>) · 범위 | 날짜·시간·파일명 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B089](<10-headers-notes-fields.md#b089>) · 범위 | 덧말 | ☐ 미구현 | ◐ 부분 | ☐ 미연결 |
| [B093](<10-headers-notes-fields.md#b093>) · 범위 | 상호 참조 | ◐ 부분 | ◐ 부분 | ☐ 미연결 |
| [B095](<10-headers-notes-fields.md#b095>) · 범위 | 하이퍼링크 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |

<a id="work-2"></a>

### 각주

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B085](<10-headers-notes-fields.md#b085>) · 범위 | 각주 | ◐ 부분 | ☐ 미검증 | ☐ 미연결 |
| [G100](<10-headers-notes-fields.md#g100>) · 작업 | 새 각주의 고정 스타일 인덱스 참조 오류 수정 | ☑ 완료 | ◐ 부분 | — 해당 없음 |

<a id="work-3"></a>

### 책갈피

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B094](<10-headers-notes-fields.md#b094>) · 범위 | 책갈피 | ◐ 부분 | ☐ 미검증 | ◐ 부분 |
| [A018](<10-headers-notes-fields.md#a018>) · 작업 | 본문 점 책갈피 추가 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A019](<10-headers-notes-fields.md#a019>) · 작업 | 본문 책갈피 이름 변경 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A020](<10-headers-notes-fields.md#a020>) · 작업 | 본문 책갈피 삭제 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

<a id="work-4"></a>

### 머리말·꼬리말

| ID | 항목 | 구현 | 검증 | Agent 연결 |
| --- | --- | --- | --- | --- |
| [B115](<10-headers-notes-fields.md#b115>) · 범위 | 머리말·꼬리말 | ◐ 부분 | ◐ 부분 | ◐ 부분 |
| [A021](<10-headers-notes-fields.md#a021>) · 작업 | 단순 머리말/꼬리말 정의 생성 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A022](<10-headers-notes-fields.md#a022>) · 작업 | 단순 머리말/꼬리말 삭제 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A023](<10-headers-notes-fields.md#a023>) · 작업 | 머리말/꼬리말 문단 서식 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A024](<10-headers-notes-fields.md#a024>) · 작업 | 머리말/꼬리말 글자 서식 | ☑ 완료 | ◐ 부분 | ☑ 연결 |
| [A025](<10-headers-notes-fields.md#a025>) · 작업 | 머리말/꼬리말 내용 변경 | ☑ 완료 | ◐ 부분 | ☑ 연결 |

## 항목별 완료조건·근거

각 항목은 펼쳐서 읽는다. 상태와 근거는 CSV에서 관리한다.

<details id="b077">
<summary>B077 · 필드</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 누름틀·양식 종류별 보존 검수
- UI 명령: `insert:field`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b078">
<summary>B078 · 양식 개체</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 실제 upstream HWP의 최상위 본문 CheckBox·RadioButton·ComboBox·Edit 기존 양식 개체 값을 공개 Form API로 읽고 strict CAS 검증 뒤 편집한다. 문서 identity/instance/revision/source format·control name/type/enabled·properties/items SHA-256·원값 지문을 검증하고 form mode·조합 중·암호 문서/story·disabled/read-only/password Edit·PushButton을 변경 전에 차단하며 실패 시 snapshot rollback한다.
- 다음 작업: commit 7acfe5f9 기준 신규 5/5와 strict TypeScript·모듈 경계 검사를 통과했다. 실제 HWP/HWPX 저장·재열기에서 값과 byte-exact undo/redo를 확인했다. 신규 생성·삭제·속성 편집·셀 내부 양식·PushButton 동작·UI·Agent 연결·앱 재시작·한글 직접 비교는 남아 부분이다.
- 근거: [143-non-agent-parallel-2026-11-08.md](<../143-non-agent-parallel-2026-11-08.md>) · [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [form-object-value-b078.ts](<../../apps/editor/src/adapters/rhwp/form-object-value-b078.ts>) · [form-object-value-b078.test.ts](<../../apps/editor/tests/form-object-value-b078.test.ts>)
- 원래 기록: `PARTIAL;NOT_RUN;TOP_LEVEL_FORM_VALUE_EDIT_2026_11_09`

</details>

<details id="b085">
<summary>B085 · 각주</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 내용·번호·쪽 위치 보존
- UI 명령: `insert:footnote`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [105-file-storage-preservation.md](<../105-file-storage-preservation.md>) · [verification-summary.json](<../evidence/state-storage-2026-10-16/verification-summary.json>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b086">
<summary>B086 · 미주</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 각주 변환 및 저장 별도
- UI 명령: `insert:endnote`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b087">
<summary>B087 · 각주·미주 모양</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 미주에 이어 각주 내용 번호 작은 크기의 전용 Rust shape API를 추가하고 section 소유·문서/revision/shape fingerprint·snapshot undo/redo를 보호했다. 새 고정 WASM에서 각주 HWP/HWPX 저장 재열기와 정확한 undo/redo를 검증함. 실제 각주·미주 대화상자 연결과 다른 모양 옵션은 남음.
- UI 명령: `insert:endnote-shape`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [endnote-content-number-size-b087.ts](<../../apps/editor/src/adapters/rhwp/endnote-content-number-size-b087.ts>) · [endnote-content-number-size-b087.test.ts](<../../apps/editor/tests/endnote-content-number-size-b087.test.ts>) · [footnote-content-number-size-b087.ts](<../../apps/editor/src/adapters/rhwp/footnote-content-number-size-b087.ts>) · [footnote-content-number-size-b087.test.ts](<../../apps/editor/tests/footnote-content-number-size-b087.test.ts>) · [zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz-footnote-number-size-api.patch](<../../engine/patches/zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz-footnote-number-size-api.patch>)
- 원래 기록: `PARTIAL;SCOPED_FOOTNOTE_ENDNOTE_WASM_ROUNDTRIP_PASS_2026_11_09`

</details>

<details id="b088">
<summary>B088 · 날짜·시간·파일명</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 일반 날짜 문자열 5형식·마지막 성공 형식 재실행 복원·취소·충돌·undo·저장·실제 한글 재열기 통과. 자동 갱신 코드·사용자 형식·표/특수 영역 미지원. 형식 복원 정책의 실제 한글 비교 남음.
- UI 명령: `ext:jueony-calendar-stamp; page:insert-field-filename`
- 근거: [result.json](<../evidence/navigation-history-2026-10-12/verified/result.json>) · [native-calendar-reopen.json](<../evidence/navigation-history-2026-10-12/native-calendar-reopen.json>) · [result.json](<../evidence/calendar-format-state-2026-10-12/verified/result.json>)
- 원래 기록: `PARTIAL;CALENDAR_STRING_NATIVE_REOPEN_PASS_ONLY`

</details>

<details id="b089">
<summary>B089 · 덧말</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ☐ 미구현 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. Rust 모델과 HWP/HWPX 코덱의 기존 Ruby 보존만 확인됐으며 편집·표시 기능은 구현되지 않았다.
- 다음 작업: commit 812f8c84 기준 공개 WASM에 getRubyContext·insertRubyEx·removeRubyEx가 없고 renderer에 Control::Ruby 배치 경로가 없음을 감사했다. stale·보호·비본문·중첩·혼합·잘못된 범위를 선차단하고 실제 WASM의 snapshot·HWP/HWPX 바이트·재열기 본문 불변 4/4를 확인했다. 보이지 않는 Ruby나 일반 문자열 대체는 만들지 않았으며 API와 renderer가 함께 구현되기 전까지 미구현이다.
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [ruby-capability-b089.ts](<../../apps/editor/src/adapters/rhwp/ruby-capability-b089.ts>) · [ruby-capability-b089.test.ts](<../../apps/editor/tests/ruby-capability-b089.test.ts>)
- 원래 기록: `MISSING;RUBY_MODEL_CODEC_ONLY_AUDIT_PASS_2026_11_09;EDIT_AND_RENDER_APIS_MISSING`

</details>

<details id="b093">
<summary>B093 · 상호 참조</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ☐ 미연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 상호 참조의 대상 종류와 편집 문맥, 대화상자 및 저장 수명. 한 구역 일반 본문의 책갈피 쪽 번호 필드를 삽입하거나 기존 표시값을 변경할 수 있다.
- 다음 작업: 입력 메뉴에서 사용자가 지정한 책갈피가 있는 쪽의 번호를 다른 본문 문단에 상호참조 필드로 삽입한다. 241 기본 Windows Chrome에서 HWP·HWPX의 여러 책갈피 중 대상 선택, 취소, 삽입, 한 번 되돌리기와 다시 실행, 저장·재열기를 확인했다. 기존 필드의 표시 쪽 번호 변경도 두 형식에서 검증했다. 삽입 후 대상 쪽이 달라지는 경우에 기존 Undo와 원본을 복원하는 네이티브 검사도 통과했다. 삽입 뒤 자동 갱신, 다른 종류의 상호 참조, HWP에서 변환한 HWPX의 상호참조 속성 및 독립 한글 비교가 남았다. 긴 이름도 폭이 좁은 창에서 선택하고 쪽 번호를 입력할 수 있다. HWP·HWPX에서 실제 메뉴와 선택한 책갈피의 필드 값을 대조했다. 242에서 한 구역의 서로 다른 본문 문단을 참조하는 기존 필드는 책갈피의 현재 쪽 번호를 가져와 적용할 수 있다. HWP·HWPX에서 저장된 27을 실제 쪽 번호 1로 갱신하고 취소·원복·다시 실행·저장 재열기를 확인했다. 적용하면서 책갈피가 다른 쪽으로 이동하면 원본을 복원하는 네이티브 검사도 통과했다. 두 구역에서 번호를 자연스럽게 이어 쓰는 HWP·HWPX는 대상 책갈피가 있는 전체 1·2·3쪽 번호를 가져온다. 244 Chrome에서 취소, 한 번 되돌리기·다시 실행과 저장·재열기를 확인했다. 명시 시작 번호·홀수 시작·새 번호와 쪽 번호 감추기는 제한했다. 기존 한 구역 갱신과 삽입도 대조했다.
- UI 명령: `ext:jueony-insert-bookmark-page-reference;ext:jueony-update-bookmark-page-reference`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>) · [cross-reference-b093.ts](<../../apps/editor/src/adapters/rhwp/cross-reference-b093.ts>) · [cross-reference-b093.test.ts](<../../apps/editor/tests/cross-reference-b093.test.ts>) · [bookmark-page-cross-reference-update-239.json](<../evidence/parallel-implementation-2026-11-22/bookmark-page-cross-reference-update-239.json>) · [bookmark-page-reference-dialog.ts](<../../apps/editor/src/adapters/browser/bookmark-page-reference-dialog.ts>) · [bookmark-page-reference-insertion-native-candidate.json](<../evidence/parallel-implementation-2026-11-22/bookmark-page-reference-insertion-native-candidate.json>) · [bookmark-page-reference-default-241.json](<../evidence/parallel-implementation-2026-11-22/bookmark-page-reference-default-241.json>) · [bookmark-page-dialog-narrow-241.json](<../evidence/parallel-implementation-2026-11-22/bookmark-page-dialog-narrow-241.json>) · [bookmark-current-page-refresh-242.json](<../evidence/parallel-implementation-2026-11-22/bookmark-current-page-refresh-242.json>) · [bookmark-current-page-two-sections-244.json](<../evidence/parallel-implementation-2026-11-22/bookmark-current-page-two-sections-244.json>)
- 원래 기록: `SAFE_CROSS_REFERENCE_CONTRACT_FAKE_PORT_PASS_2026_11_09;NATIVE_BOOKMARK_PAGE_DISPLAY_UPDATE_239_2026_11_23;WINDOWS_CHROME_BOOKMARK_PAGE_UPDATE_239_2026_11_23;NATIVE_BOOKMARK_PAGE_INSERTION_CANDIDATE_2026_11_23;BOOKMARK_PAGE_REFERENCE_NATIVE_CHROME_241_2026_11_23;BOOKMARK_DIALOG_NARROW_REFLOW_CHROME_241_2026_11_23;EXPLICIT_CURRENT_BOOKMARK_PAGE_CHROME_242_2026_11_23;BOOKMARK_CURRENT_PAGE_TWO_NATURALLY_NUMBERED_SECTIONS_244_2026_11_23`

</details>

<details id="b094">
<summary>B094 · 책갈피</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ◐ 부분.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 이름·위치·숫자 바로키 별도
- UI 명령: `insert:bookmark`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b095">
<summary>B095 · 하이퍼링크</summary>

- 종류: 한글 상위 기능 · 우선순위: P2.
- 상태: 구현 ◐ 부분 / 검증 ☐ 미검증 / Agent ☐ 미연결.
- 검증 구분: 자동 **NOT_RUN** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 외부 URL 정책과 내부 이동 검사
- UI 명령: `insert:hyperlink`
- 근거: [editor-code-audit.md](<../evidence/hangul-comparison-2026-10-11/editor-code-audit.md>) · [engine-code-audit.md](<../evidence/hangul-comparison-2026-10-11/engine-code-audit.md>)
- 원래 기록: `WIRED;NOT_RUN`

</details>

<details id="b115">
<summary>B115 · 머리말·꼬리말</summary>

- 종류: 한글 상위 기능 · 우선순위: P1.
- 상태: 구현 ◐ 부분 / 검증 ◐ 부분 / Agent ◐ 부분.
- 검증 구분: 자동 **PARTIAL** / 한글 **NOT_RUN**.
- 완료 범위: 한글 2024 전체 해당 기능·문맥·대화상자·저장 수명을 포함한 상위 항목. WIRED는 완료가 아님.
- 다음 작업: 통합 창과 양쪽·홀수·짝수 생성·기존 내용 보존·undo 구현. 한글 대화상자 전체와 외관 비교는 남음.
- UI 명령: `page:header-footer-dialog`
- 근거: [parity-result.json](<../evidence/features-2026-10-11/parity-result.json>) · [editor-tests.txt](<../evidence/features-2026-10-11/editor-tests.txt>)
- 원래 기록: `PARTIAL;BROWSER_TESTED_NATIVE_PENDING`

</details>

<details id="a018">
<summary>A018 · 본문 점 책갈피 추가</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B094](<10-headers-notes-fields.md#b094>) 책갈피
- Agent 명령: `add_bookmark`
- 근거: [73-agent-body-bookmarks.md](<../73-agent-body-bookmarks.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a019">
<summary>A019 · 본문 책갈피 이름 변경</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B094](<10-headers-notes-fields.md#b094>) 책갈피
- Agent 명령: `rename_bookmark`
- 근거: [73-agent-body-bookmarks.md](<../73-agent-body-bookmarks.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a020">
<summary>A020 · 본문 책갈피 삭제</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B094](<10-headers-notes-fields.md#b094>) 책갈피
- Agent 명령: `delete_bookmark`
- 근거: [73-agent-body-bookmarks.md](<../73-agent-body-bookmarks.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a021">
<summary>A021 · 단순 머리말/꼬리말 정의 생성</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B115](<10-headers-notes-fields.md#b115>) 머리말·꼬리말
- Agent 명령: `create_header_footer`
- 근거: [72-agent-header-creation.md](<../72-agent-header-creation.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a022">
<summary>A022 · 단순 머리말/꼬리말 삭제</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B115](<10-headers-notes-fields.md#b115>) 머리말·꼬리말
- Agent 명령: `delete_header_footer`
- 근거: [71-agent-header-deletion.md](<../71-agent-header-deletion.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a023">
<summary>A023 · 머리말/꼬리말 문단 서식</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B115](<10-headers-notes-fields.md#b115>) 머리말·꼬리말
- Agent 명령: `format_header_footer_paragraph`
- 근거: [70-agent-header-paragraph.md](<../70-agent-header-paragraph.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a024">
<summary>A024 · 머리말/꼬리말 글자 서식</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B115](<10-headers-notes-fields.md#b115>) 머리말·꼬리말
- Agent 명령: `format_header_footer`
- 근거: [69-agent-header-font-format.md](<../69-agent-header-font-format.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="a025">
<summary>A025 · 머리말/꼬리말 내용 변경</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent ☑ 연결.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 현재 계약이 허용하는 조회·대상·파일형식·보호·크기·묶음 제한 안의 내부 Agent 연결. 모든 원본/한글 기능을 지원한다는 의미 아님.
- 다음 작업: 지원 범위별 한글 비교와 실제 모델 품질 확인; 원본 확장은 별도 작업.
- 상위 항목: [B115](<10-headers-notes-fields.md#b115>) 머리말·꼬리말
- Agent 명령: `set_header_footer_text`
- 근거: [68-agent-header-footer.md](<../68-agent-header-footer.md>) · [wire-schema.mjs](<../../apps/editor/src/modules/document/public/wire-schema.mjs>)
- 원래 기록: `CURRENT_46_KIND_CONTRACT`

</details>

<details id="g100">
<summary>G100 · 새 각주의 고정 스타일 인덱스 참조 오류 수정</summary>

- 종류: 실행 작업 · 우선순위: P1.
- 상태: 구현 ☑ 완료 / 검증 ◐ 부분 / Agent — 해당 없음.
- 검증 구분: 자동 **PASS** / 한글 **NOT_RUN**.
- 완료 범위: 새 각주만 고유한 named Footnote/각주 문단 스타일과 유효 참조를 확인한다. 스타일 순서 이동·재열기, 없음/rename/중복/type/범위 초과/깨진 참조의 삽입 전 bytes 불변을 검증. 기존 원본은 정규화하지 않는다.
- 다음 작업: 한글 직접 비교. 고유한 표준 각주 스타일을 찾을 수 없는 원본은 삽입 거절로 명시한다.
- 상위 항목: [B085](<10-headers-notes-fields.md#b085>) 각주
- UI 명령: `insert:footnote`
- 근거: [105-file-storage-preservation.md](<../105-file-storage-preservation.md>) · [verification-summary.json](<../evidence/state-storage-2026-10-16/verification-summary.json>)
- 원래 기록: `SCOPED_IMPLEMENTED;ENGINE_BROWSER_VERIFIED_2026_10_16`

</details>

## 함께 보는 기능

- [상태 저장·환경·선택 복원](<13-state-and-preferences.md>)
- [쪽·구역·용지·배경](<09-pages-and-sections.md>)
- [파일·저장·복구·형식 보존](<05-files-storage-recovery.md>)

이 파일은 자동 생성한다. 상태는 [CSV](<../jueony-work-checklist.csv>)에서, 기능 배치는 [분류 원본](<../checklist-features.json>)에서 수정한다.
