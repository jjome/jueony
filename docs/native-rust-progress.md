# Jueony 네이티브 체크리스트

[설계](148-native-rust-architecture.md) · [구현 계획과 완료 기준](149-native-rust-work-plan.md) · [기존 편집기 현황](jueony-progress.md)

**기능별 실행 작업 246개** · 구현 10/246 · 부분 60 · 검증 8/246 · 부분 61 · Agent 0/121 · 부분 3

**다음 착수 가능** [NR-04](#nr-04) · [NR-05](#nr-05)

## 단계별 요약

| 단계 | 작업 | 구현 | 검증 | Agent |
| --- | ---: | ---: | ---: | ---: |
| [1단계 · 새 문서 작성에서 출력까지](#1단계--새-문서-작성에서-출력까지) | 9 | 4/9 · 부분 5 | 4/9 · 부분 5 | — |
| [2단계 · 본문·표·문서 수명 확장](#2단계--본문표문서-수명-확장) | 10 | 0/10 · 부분 10 | 0/10 · 부분 10 | — |
| [3단계 · 업무·AI와 배포](#3단계--업무ai와-배포) | 7 | 0/7 · 부분 7 | 0/7 · 부분 7 | 0/6 · 부분 4 |
| **전체 작업** | 26 | 4/26 · 부분 22 | 4/26 · 부분 22 | 0/6 · 부분 4 |

## 기능별 요약

| 기능 | 상위 범위 | 구현 | 검증 | Agent | 첫 미완료 담당 |
| --- | ---: | ---: | ---: | ---: | --- |
| [업무·채팅·폴더 관리](#업무채팅폴더-관리) | 0 | 1/4 · 부분 3 | 1/4 · 부분 3 | — | [NR-18](#nr-18) |
| [AI 연결·Agent 실행](#ai-연결agent-실행) | 0 | 0/21 · 부분 3 | 0/21 · 부분 3 | 0/20 · 부분 2 | [NR-20](#nr-20) |
| [참고 자료·검색·RAG](#참고-자료검색rag) | 0 | 0/11 · 부분 4 | 0/11 · 부분 4 | 0/7 · 부분 1 | [NR-22](#nr-22) |
| [반복 작업·공무원 업무 양식](#반복-작업공무원-업무-양식) | 5 | 0/7 · 부분 1 | 0/7 · 부분 1 | 0/6 | [NR-23](#nr-23) |
| [파일·저장·복구·형식 보존](#파일저장복구형식-보존) | 10 | 0/26 · 부분 6 | 0/26 · 부분 6 | 0/6 | [NR-06](#nr-06) |
| [본문 편집·입력·선택·찾기](#본문-편집입력선택찾기) | 20 | 1/15 · 부분 5 | 0/15 · 부분 6 | 0/4 | [NR-03](#nr-03) |
| [글자·문단·스타일·번호](#글자문단스타일번호) | 18 | 0/25 · 부분 4 | 0/25 · 부분 4 | 0/16 | [NR-11](#nr-11) |
| [표·셀·크기·계산](#표셀크기계산) | 24 | 2/43 · 부분 9 | 1/43 · 부분 10 | 0/35 | [NR-05](#nr-05) |
| [쪽·구역·용지·배경](#쪽구역용지배경) | 18 | 0/23 · 부분 4 | 0/23 · 부분 4 | 0/17 | [NR-05](#nr-05) |
| [머리말·각주·필드·책갈피](#머리말각주필드책갈피) | 11 | 0/9 · 부분 2 | 0/9 · 부분 2 | 0/8 | [NR-14](#nr-14) |
| [그림·도형·글상자·수식·개체](#그림도형글상자수식개체) | 18 | 0/1 | 0/1 | — | [NR-15](#nr-15) |
| [화면·메뉴·작업 창·단축키](#화면메뉴작업-창단축키) | 30 | 1/11 · 부분 3 | 1/11 · 부분 3 | 0/1 | [NR-16](#nr-16) |
| [상태 저장·환경·선택 복원](#상태-저장환경선택-복원) | 33 | 4/21 · 부분 1 | 4/21 · 부분 1 | 0/1 | [NR-17](#nr-17) |
| [보안·개인정보·검토·메모](#보안개인정보검토메모) | 11 | 0/1 | 0/1 | — | [NR-14](#nr-14) |
| [출력·변환·교정·외부 도구](#출력변환교정외부-도구) | 23 | 0/3 · 부분 3 | 0/3 · 부분 3 | — | [NR-19](#nr-19) |
| [모듈·실행 기반·배포·최종 검수](#모듈실행-기반배포최종-검수) | 0 | 1/25 · 부분 12 | 1/25 · 부분 11 | — | [NR-01](#nr-01) |

상위 범위 221개는 기능 범위의 크기를 보여준다. 구현·검증·Agent 분모에는 실행 작업만 포함한다.

## 단계별 체크리스트

### 1단계 · 새 문서 작성에서 출력까지

| 작업 | 선행 | 구현 | 검증 | Agent |
| --- | --- | --- | --- | --- |
| [NR-01](#nr-01) rhwp-wrap과 Windows 빌드 | — | ☑ 완료 | ☑ 완료 | — |
| [NR-02](#nr-02) Win32 창·빈 A4 표시 | — | ☑ 완료 | ☑ 완료 | — |
| [NR-03](#nr-03) 문서 엔진 주입·편집·실행 취소 | [NR-01](#nr-01) | ☑ 완료 | ☑ 완료 | — |
| [NR-04](#nr-04) 한글 IME·선택·클립보드 | [NR-02](#nr-02) · [NR-03](#nr-03) | ◐ 진행 | ◐ 부분 | — |
| [NR-05](#nr-05) 기본 표·셀·쪽 배치 | [NR-02](#nr-02) · [NR-03](#nr-03) | ◐ 진행 | ◐ 부분 | — |
| [NR-06](#nr-06) HWP·HWPX 저장·재열기 | [NR-03](#nr-03) · [NR-05](#nr-05) | ☑ 완료 | ☑ 완료 | — |
| [NR-07](#nr-07) PDF·미리보기·인쇄 | [NR-05](#nr-05) · [NR-06](#nr-06) | ◐ 진행 | ◐ 부분 | — |
| [NR-08](#nr-08) 새 문서 한글 2024 비교 | [NR-04](#nr-04) · [NR-06](#nr-06) · [NR-07](#nr-07) | ◐ 진행 | ◐ 부분 | — |
| [NR-09](#nr-09) 네이티브 성능 실측 | [NR-02](#nr-02) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | — |

#### NR-01

**rhwp-wrap과 Windows 빌드**

고정 입력·공개 계약·첫 HWP/HWPX 작성 시나리오 검증. 정밀 글꼴·쪽 화면 비교는 NR-05.

[Windows 래퍼 7개 검사](evidence/native-rust/nr-01-wrapper-windows.md)

#### NR-02

**Win32 창·빈 A4 표시**

첫 A4·포커스·UIA·창 크기·배율과 실제 HWND에서 모의 대상 손실 뒤 Direct2D 대상·PNG·본문·캐럿 복구 검증. 실제 다중 모니터와 장치 분리는 NR-16.

[Windows 창·A4·UI Automation](evidence/native-rust/nr-02-nr-06-editor-windows.md) · [실제 Windows 렌더 대상 복구](../apps/editor-native/.dosa/render.md)

#### NR-03

**문서 엔진 주입·편집·실행 취소**

공개 파사드에서 서비스 생성자 주입, 오래된 문서·범위와 실패 보존, 한 단계 되돌리기와 이력 분리, 두 형식 재열기 검증. 영역별 선택 복원은 NR-04·NR-10·NR-14.

[Windows 공개 편집·이력 검사](evidence/native-rust/nr-03-edit-history-windows.md) · [Windows 문단·이력 키 검사](evidence/native-rust/nr-04-body-keyboard-windows.md)

#### NR-04

**한글 IME·선택·클립보드**

실제 Korean IME 0x0412 본문·단순 셀 조합 및 다른 셀 클릭 중 보호, 두 번째 셀 확정·HWPX 재열기 검증. `ae5f0b50`으로 기존 클립보드 진입점에 여러 문단 붙여넣기를 통합했다. HWP·HWPX 단일 Undo/Redo, 실패 시 원복 및 한 문단 붙여넣기 호환을 Windows에서 검증했다. 문단 사이의 포인터 범위 선택과 새 통합 기준의 물리 IME 검증 진행 중. 후보 `15c0cbd2`의 비활성 Win32 조합·포커스 3건 및 TextStore 7건 통과. 물리 두벌식 입력은 대기. 후보 `1b1a86dd`의 비활성 Win32 조합 3건을 재검증했다. `b7b1c9c6`에서 여러 문단 삭제와 양형식 찾기 강조가 통과했다. 실제 두벌식은 전용 입력 세션 대기. 후보 `f4544474`에서 실제 Windows 범위 선택·여러 문단 삭제와 TSF 지원을 합쳐 양형식·Undo를 검증했다. 실사용 두벌식 입력은 여전히 대기. 후보 `bad8c094`의 실제 비활성 Win32에서 양형식 여러 문단 선택·삭제·Undo, 기존 검색·조합 콜백을 검증했다. 물리 두벌식은 전용 입력 세션 대기. `db4b869d`로 실제 Windows에서 HWP·HWPX 정·역방향 여러 문단 선택과 Delete 한 번, Undo/Redo와 재열기를 통합했다. 실제 물리 두벌식과 앱 간 클립보드는 검증 대기. 후보 `16488010`에서 양형식 역방향 선택·포커스 및 주입 붙여넣기·Undo를 검증했다. 실제 두 프로세스 클립보드 후보 `676ac858`은 `CreateWindowStationW` 권한 거절로 접근 전 중단됐다.

[TSF 위치](evidence/native-rust/nr-04-tsf-caret-window.md) · [Windows 두벌식 본문·표 셀](evidence/native-rust/nr-04-cell-input-window.md) · [IME·클립보드 회귀](evidence/native-rust/nr-04-ime-focus-retest.md)

#### NR-05

**기본 표·셀·쪽 배치**

기본 폭과 요청 너비 Windows 입력, 첫 셀·TSF·Tab·양형식 재열기 및 한 쪽 경계 롤백. 여러 쪽·복합 표와 한글 조판 비교 진행 중. 후보 `01c47f52`에서 분할 표의 원래 제목행 및 온전한 본문 셀 편집, 다음 쪽의 반복 제목행·잘린 셀 편집 거절을 실제 Win32와 HWP·HWPX로 검증했다. 후보 `3d9350e4`에서 분할 표 첫 쪽의 가로 병합 제목행은 선택하고, 다음 쪽 반복 표시 행은 클릭·분할에서 거절했다. 버전·Undo를 보존했다. 후보 `514e75dd`에서 첫 쪽 원본 중첩 제목행은 선택하고 반복 표시 행은 F5·편집에서 거절했다. 다음 쪽 일반 셀의 수식 미리보기는 작동했고 엔진 적용 실패 뒤 양형식 이력을 보존했다.

[Windows 표 만들기·너비 입력](../apps/editor-native/.dosa/insert_table_dialog.md) · [명시 너비 양형식·Undo](../apps/editor-native/.dosa/native_table_width.md) · [셀 이동과 입력](evidence/native-rust/nr-04-cell-input-window.md) · [Windows 셀 캐럿·적중](evidence/native-rust/nr-05-cell-geometry.md)

#### NR-06

**HWP·HWPX 저장·재열기**

첫 HWP/HWPX 파일 경로에서 모달 선택·취소, 디스크 저장, 외부 변경 거절, 별도 프로세스 재열기 완료. 복구·복합 형식은 NR-17.

[Windows 편집기·저장 검사](evidence/native-rust/nr-02-nr-06-editor-windows.md) · [Windows 파일 선택·재실행 검증](evidence/native-rust/nr-06-file-dialog-windows.md)

#### NR-07

**PDF·미리보기·인쇄**

선택 PDF·미리보기·GDI 1·2·4쪽 인쇄. Poppler에서 A4 세로·Letter 가로 PDF 6개 치수와 한영 텍스트 순서, 원본·대상 보존을 검증. 물리 프린터와 실제 한글 비교 진행 중. `81d2abc5`로 문서 쪽 기준 홀짝 필터와 역순을 순서 지정 인쇄 및 2·4쪽 모아 인쇄에 통합했다. 격리 Win32 모달의 선택·취소, 메모리 GDI의 배치·빈 슬롯이 통과했다. 물리 출력 대기.

[Windows PDF 출력](evidence/native-rust/nr-07-wrapper-pdf-windows.md) · [HWP/HWPX PDF 치수·텍스트 독립 검수](evidence/native-rust/nr-07-cli-pdf-poppler.md) · [Windows 모아 인쇄](../apps/editor-native/.dosa/print_workflow.md)

#### NR-08

**새 문서 한글 2024 비교**

Jueony 새 A4 2쪽·한글 표·두 형식 재열기·PDF 생성 확인. 독립 한글 2024 재편집과 출력 비교 대기.

[두 쪽 새 문서·PDF 비교 입력](evidence/native-rust/nr-08-authoring-case.md)

#### NR-09

**네이티브 성능 실측**

짧은 문서 30회 및 73쪽 HWP/HWPX 실제 창 5회씩. 첫 쪽·후반·입력·휠과 1.5초 유휴 작업 집합/전용 커밋 측정. 한글/레거시 비교와 대형 문서 편집 지연 개선 진행 중. 작업 브랜치 `df12c64b`의 같은 73쪽 합성 두 형식에서 GUI 없이 편집 호출 154~192ms, 쪽 생성 후 같은 캐럿 재조회 0.03~0.12ms를 계측했다. 오류 복구·재조판과 창 렌더의 후속 실측 진행 중. 작업 브랜치 `33a159af`의 같은 73쪽 입력에서 오류 복구 스냅샷 0.57~0.92ms와 엔진 삽입·재조판 181~345ms를 계측했다. 격리 창 14개 생성·정상 종료를 확인했으며 부하 통제와 재빌드는 진행 중. 작업 브랜치 `33cbcc9f`의 73쪽 양형식 표적 계측에서 한 글자 편집의 재페이지네이션 중앙값 67.670~117.953ms를 확인했다. 기존 문단 포맷 재사용 후보의 정확도와 개선 전후 검증은 진행 중. 격리 작업 브랜치 `bb6e602d`의 반복 문구가 많은 73쪽 합성 문서에서 너비 계산 재사용 시 재페이지네이션 중앙값은 HWP 114~120ms에서 81ms, HWPX 65~66ms에서 33ms로 줄었다. 실제 격리 창 입력 28건 및 캐럿·Undo/Redo 12상태가 일치했다. 반응 속도 개선 폭은 후속 일반 문서·부하 통제 검증 대기. 저반복 73쪽 교차검사 `329c34df`에서 너비 캐시 48회 적중 0, 추가 전용 커밋 중앙값 0.41~1.43MiB를 측정했다. 제품 일반 적용은 보류했다. 조기 중단 실험 `1e4a2ebc`에서 반복 문서의 캐시 이득이 사라져 제품 적용을 보류했다. 후반 편집에서 앞 72쪽 투영이 유지된 사례의 배치 범위 축소를 검증 중. `c7e6c43b`의 단일 구역·1단 문서에서 명시 쪽 경계 이후만 다시 배치해 두 형식의 전체 쪽·SVG·캐럿·Undo를 일치시켰다. 경계와 전체 비용을 포함한 성능은 대기. 전체 비용 계측 `53a8d1b6`에서 후반부 배치는 전체 SVG가 필요한 경우 20/20 개선, 현재 쪽 작업은 0/20 개선이었다. 전체 쪽·캐럿·Undo는 일치했다. 현재 쪽 제품 적용은 보류. 격리 `aadc9fd7`에서 첫 캐럿 조회의 같은 쪽 트리 재사용으로 반복 73쪽의 쪽 투영 중앙값이 26.5~42.7ms에서 0.010~0.060ms로 줄었다. 저반복·표를 포함한 정합성은 일치했고 전체 시간·제품 적용은 대기.

[실제 Windows 창·화면 응답](../apps/editor-native/.dosa/window_performance_test.md) · [73쪽 HWP/HWPX·유휴 메모리](../apps/editor-native/.dosa/window_large_document_performance_test.md) · [DirectWrite 형식 캐시](../apps/editor-native/.dosa/render/text_formats.md)

### 2단계 · 본문·표·문서 수명 확장

| 작업 | 선행 | 구현 | 검증 | Agent |
| --- | --- | --- | --- | --- |
| [NR-10](#nr-10) 찾기·바꾸기·본문 편집 확장 | [NR-03](#nr-03) · [NR-04](#nr-04) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | — |
| [NR-11](#nr-11) 글자·문단 서식과 스타일 | [NR-03](#nr-03) · [NR-05](#nr-05) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | — |
| [NR-12](#nr-12) 표 병합·분할·계산·쪽 나눔 | [NR-03](#nr-03) · [NR-05](#nr-05) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | — |
| [NR-13](#nr-13) 구역·다단·용지·바탕쪽 | [NR-05](#nr-05) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | — |
| [NR-14](#nr-14) 머리말·각주·책갈피·필드·메모 | [NR-03](#nr-03) · [NR-05](#nr-05) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | — |
| [NR-15](#nr-15) 그림·도형·글상자·개체 | [NR-03](#nr-03) · [NR-05](#nr-05) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | — |
| [NR-16](#nr-16) 메뉴·문서 탭·단축키·접근성 | [NR-02](#nr-02) · [NR-04](#nr-04) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | — |
| [NR-17](#nr-17) 파일 권한·원본 보호·복구 | [NR-06](#nr-06) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | — |
| [NR-18](#nr-18) 업무·채팅·폴더와 설정 복원 | [NR-16](#nr-16) · [NR-17](#nr-17) | ◐ 진행 | ◐ 부분 | — |
| [NR-19](#nr-19) 모아찍기·문서 검사·CLI·MCP | [NR-07](#nr-07) · [NR-12](#nr-12) · [NR-13](#nr-13) | ◐ 진행 | ◐ 부분 | — |

#### NR-10

**찾기·바꾸기·본문 편집 확장**

Ctrl+F/H 일반 본문 이전·다음·한 건·모두 바꾸기, 다른 쪽 이동과 단일 Undo/Redo. Windows에서 28개 특수 문자 선택창과 유니코드 선택 교체·Undo를 검증. 표·중첩 영역과 여러 줄 시각 선택 진행 중. 작업 브랜치 `7a5b933a`에서 직접 편집 가능한 일반 표 셀 검색·교체와 단일 Undo, 여러 셀 수정 중 오류의 HWP·HWPX 원복을 검증했다. 중첩 셀·창 검색 연결은 진행 중. 작업 브랜치 `43fc601e`에서 문서 버전·전체 셀 경로·UTF-8 경계를 대조하는 중첩 표 검색·교체와 보호 경로 거절, 양형식 재열기와 일괄 실패 원복을 검증했다. 창에서 이동·강조와 실제 IME는 대기. 작업 브랜치 `60b8e8bd`의 실제 Win32 Ctrl+F/H에서 본문·직접 표·중첩 표 범위, 일치 문자 이동·강조, 보호 셀 거절과 단일 Undo/Redo를 검증했다. 최신 기준 통합과 두벌식 입력 검증은 진행 중. 작업 브랜치 `7c0ea407`에서 최신 F5 선택·탭 전환·중첩 표 찾기와 인쇄·TSF·Direct2D를 Windows 회귀 34건으로 검증했다. 실제 두벌식은 활성 입력 데스크톱이 필요하다. `f71f6bae`로 실제 Ctrl+F/H에서 일반 본문·직접 표·중첩 표의 찾기·바꾸기를 통합했다. 이동·강조와 F5 블록, 양형식 저장 및 Undo/Redo가 함께 통과했다. 물리 IME는 검증 대기.

[Windows 문단 명령](evidence/native-rust/nr-10-paragraph-wrapper.md) · [Windows 본문 찾기·교체](evidence/native-rust/nr-10-editable-body.md) · [특수 문자 선택·삽입](../apps/editor-native/.dosa/symbol_dialog.md)

#### NR-11

**글자·문단 서식과 스타일**

일반 본문에서 여섯 정렬과 굵게·기울임·밑줄을 Windows로 검증했다. `f71f6bae`에 문단 탭 설정, `c3b4fa7f`에 글꼴 언어 슬롯·팝업을 통합했다. 양형식 재열기, 취소·숫자 키 선택, Unicode 선택·캐럿 유지와 Undo를 확인했다. 저장 스타일 메뉴는 후보 `76385372`의 통합을 기다린다. 후보 `2ac8b362`의 실제 Win32 일반 본문 첫 줄 10pt 들여쓰기, 양형식 재열기와 한 Undo를 검증했다. `db4b869d`로 저장 문단 스타일의 실제 선택 팝업을 통합했다. 두 형식의 직접 서식·선택 보존, 취소·키 선택·한 Undo/Redo와 재열기를 확인했다. 첫 줄·뒤 간격은 후보 `19a3ee0e`. 작업 브랜치에서 현재 스타일 표시·취소·글꼴과 양형식 이모지 폭을 검증했다. `bd8f2128`의 새 문단 스타일 생성과 사용자 메뉴는 후속 통합 범위.

[Windows 글자 서식](evidence/native-rust/nr-11-underline.md) · [일반 문단 탭](../apps/editor-native/tests/native_paragraph_tabs.rs) · [Windows 글꼴 메뉴](evidence/native-rust/nr-11-body-font-menu.md)

#### NR-12

**표 병합·분할·계산·쪽 나눔**

기본 표 행·열·너비, 한 쪽 표의 셀 병합·분할과 F5 정수·날짜 채우기를 양형식으로 검증했다. `c3b4fa7f`에 소수 두 자리의 수동 표 계산과 승인 창을 통합했다. 선택 변경·취소, 단일 Undo/Redo, 입력 보존과 두 형식 재열기를 확인했다. 계산 자릿수와 쉼표, 수식 메뉴 `baf3fa0b`, 중첩 분할 표는 진행 중. `db4b869d`로 선택 셀의 수식 채우기 메뉴와 미리보기·취소·적용을 통합했다. 단순 지원 범위의 양형식 수식 필드·재열기·단일 Undo를 검증했다. 분할 표의 적용 범위와 계산 자릿수는 진행 중. 후보 `0c2fbd0b`의 두 형식 중첩 분할 표에서 대상 밖 중첩 제목 셀의 역참조 때문에 적용이 거절되는 범위를 재현했다. 미리보기 및 직접 명령에서 변경·이력을 보존했다.

[표 병합·분할](../apps/editor-native/tests/native_table_spans.rs) · [정수 채우기](evidence/native-rust/nr-12-table-integer-menu.md) · [날짜 채우기](evidence/native-rust/nr-12-table-date-menu.md) · [Windows 수동 계산 승인](evidence/native-rust/nr-12-table-calculation-modal.md)

#### NR-13

**구역·다단·용지·바탕쪽**

파일 메뉴 용지 설정과 일반 본문 쪽 나누기·구역 기본 탭 간격에 이어 `c3b4fa7f`에 별도 구역 나누기 명령을 통합했다. 새 구역 첫 문단 캐럿·인접 용지와 조판·양형식 재열기 및 단일 Undo/Redo를 확인했다. 이전 구역 합치기 `aa63f3c1`, 다단·바탕쪽 연결은 진행 중. 후보 `02798d58`의 두 형식 현재 구역 2단·간격 12pt, 같은 설정 시 이력과 인접 조판, Win32 재열기를 검증했다. 문단 스타일과 메뉴 ID 조정 중. `db4b869d`로 이전 구역 합치기를 통합했다. 실제 Windows HWP·HWPX에서 쪽·인접 구역·앞 구역 용지와 Undo/Redo를 확인했다. 동일 너비 2단 후보 `dbd91c57`은 문단 간격 ID 조정 중. 후보 `290c3949`의 실제 1단 복귀는 검증됐다. 2단과 뒤 간격의 기존 메뉴 ID에 맞춰 최신 합류 후보를 조정한다.

[Windows 용지 설정](evidence/native-rust/nr-13-page-setup.md) · [Windows 구역 나누기](evidence/native-rust/nr-13-section-break.md) · [구역 기본 탭](../apps/editor-native/tests/native_section_tabs.rs)

#### NR-14

**머리말·각주·책갈피·필드·메모**

직접 선언 한 줄의 새 머리말·꼬리말 생성과 이전 선언 편집, 현재 구역·쪽·버전 검증. 두 형식 재열기·Undo/Redo 확인. 상속·선택 쪽 생성 UI·각주·필드는 진행 중. 작업 브랜치 `8609225c`까지 각주·미주 텍스트와 본문 복귀 위치, 홀짝 머리말·꼬리말 상속, 점 책갈피·메모 및 단순 입력 누름틀의 편집을 양형식에서 검증했다. 창 연결은 진행 중. 작업 브랜치 `cc2cba0a`에서 본문 글자 앞 각주·미주 추가·삭제·같은 종류 이동·복귀 위치와 다쪽 양형식 재열기 및 실패 원복을 검증했다. 작업 브랜치 `34c5a04a`에서 문단 끝 각주·미주 추가·삭제, 기존 번호와 순서·본문 복귀 위치를 양형식 재열기로 검증했다. 작업 브랜치 `103b7509`의 실제 Win32 머리말 편집 창에서 둘째 쪽이 상속한 첫 구역 선언을 두 형식에서 바꾸고 본문 포커스 복귀를 확인했다. 후보 `33386913`에서 상속 머리말·꼬리말의 실제 Win32 모달이 원래 선언을 편집했고 두 형식 재열기 후 속성·포커스 및 한 Undo를 확인했다. 후보 `7aadc217`에서 실제 Win32 상속 머리말·꼬리말과 표·그림 캡션 편집을 결합해 소유자·두 형식 재열기·포커스·Undo를 검증했다. 후보 `d27f2e5c`의 상속 머리말·꼬리말 및 표·그림 캡션·글상자 모달이 양형식에서 통과했다. 일반 Gemini 프롬프트 검사는 글상자 통합 후 4회 중 2회 실패해 원인 분리 중. 후보 `7e656672`의 머리말·꼬리말/캡션 실제 Win32 모달 3건이 양형식과 포커스·Undo에서 통과했다. 글상자 병합 전후 Gemini 비교는 반복 12회씩 일치했으며, 앞선 간헐 오류는 재현되지 않았다. 후보 `b4aa212d`의 상속 머리말·꼬리말과 표·그림 캡션 모달을 Claude·DOCX 기준에서 격리 검증했다. 양형식 소유자·재열기·Undo, 일반 Gemini 회귀와 최신 통합은 별도. 후보 `fc8cf194`의 실제 각주 첫 문단 모달에서 두 형식 소유자·본문 복귀·취소·한 Undo/Redo와 재열기를 확인했다. 미주와 후속 문단은 진행 중.

[Windows 머리말·꼬리말 생성·편집](evidence/native-rust/nr-14-header-footer.md)

#### NR-15

**그림·도형·글상자·개체**

본문 정적 PNG 삽입·저장과 실제 HWND 픽셀 출력, 렌더 대상 재생성 뒤 그림 복구 확인. 개체 선택·속성·도형·수식 진행 중. 작업 브랜치 `fedebdca`에서 본문 직속 글상자 문자 교체와 양형식 재열기를 표적 2건으로 검증했다. 강제 사후 실패와 창 통합은 진행 중. 작업 브랜치 `638a2ae6`까지 글상자와 본문 직속 표·그림 캡션 편집에 대해 엔진 변경 직후 실패를 주입해 HWP·HWPX 저장 바이트 원복 및 성공 후 재열기를 검증했다. 작업 브랜치 `6c1aec7a`·`cc556844`에서 글상자와 표·그림 캡션을 Editing·Host에 연결하고 정확한 소유자, 문자 범위 및 Undo/Redo를 검증했다. 창 연결 대기. 작업 브랜치 `1f464a37`에서 현재 표 캡션의 소유자·리비전 검사와 Win32 메뉴 연결을 빌드했다. 실제 HWND 승인·취소는 진행 중. 후보 `0245a6f4`의 실제 격리 HWND 표 캡션 모달에서 취소·승인, 두 형식 저장·재열기와 메뉴 Undo를 검증했다. 격리 HANDLE 정리는 전용 시험 프로세스에서 확인했다. 후보 `6a82393e`에서 실제 Windows 인라인 PNG 캡션 모달과 같은 명령의 표 캡션, 양형식 재열기·Undo를 검증했다. 후보 `a3661e68`의 실제 HWND에서 본문 직속 글상자의 평문 편집, 잘못된 표 소유자 거절·취소·Undo와 양형식 재열기를 검증했다. 후보 `80c7ef75`에서 실제 Win32 PNG 크기 속성의 취소·승인·저장 후 재열기 및 이미지 바이트 보존을 검증했다. 배치 변경은 진행 중. 후보 `68cc1fbd`에서 떠 있는 본문 PNG를 원래 이모지 뒤 앵커에 유지한 채 인라인으로 전환하고 두 형식 저장·재열기와 원본 바이트를 검증했다. 후보 `c57130ec`에서 실제 PNG 속성 팝업의 기존 앵커에서 인라인 전환과 취소, 양형식 저장·재열기·Undo를 검증했다. 후보 `dfe27b72`에서 같은 실제 그림 명령의 인라인 전환과 크기 편집 두 모드, 원래 PNG·앵커·본문 보호와 양형식 재열기를 검증했다.

[Windows 인라인 PNG 삽입·표시](evidence/native-rust/nr-15-inline-png.md) · [실제 HWND와 그림 픽셀](../apps/editor-native/.dosa/render.md)

#### NR-16

**메뉴·문서 탭·단축키·접근성**

기본 메뉴·단축키·새 문서·Undo와 현재 쪽 UI Automation에 이어 `ae5f0b50`으로 문서 탭을 통합했다. 격리 Win32에서 세 탭 클릭·양방향 Ctrl+Tab·닫기 취소와 탭별 Undo·저장·복구·UIA·TSF 분리를 검증했다. 통합 기준에서 앱 135건·편집기 라이브러리 94건·래퍼 40건 통과, 조건부 18건 제외. 패널·선택 텍스트 접근성과 별도 데스크톱의 물리 입력은 진행 중.

[Windows 네이티브 메뉴·새 문서](evidence/native-rust/nr-16-window-menu.md) · [Windows UI Automation 현재 쪽](../apps/editor-native/.dosa/accessibility.md) · [Windows 문서 탭](../apps/editor-native/.dosa/document_tabs.md)

#### NR-17

**파일 권한·원본 보호·복구**

`c3b4fa7f`에 원본·복구본 보존과 형식 손실 오류 구분을 통합했다. 격리 Windows에서 HWP·HWPX 저장 잠금, 외부 변경, 강제 종료 후 시작 복구 및 다른 이름 저장을 검증했다. 두 형식의 다쪽 중첩 표·그림 구조 지문, 양방향 변환·복구 사본과 원본 해시를 확인했다. 사용자 오류 안내 `878cb189`, 더 복잡한 겹침 배치와 독립 한글 검수는 진행 중. 후보 `c54d2812`에서 변환 손실의 실제 Windows 안내와 원본·같은/기존 대상 보호, 복구 및 새 파일 저장을 검증했다. 통합 대기. `db4b869d`로 변환 손실 실제 경고와 같은 형식 새 이름 저장을 통합했다. `bd85a0bc`에는 첫 쪽 하단의 겹침 표 두 종류를 추가해 양형식 저장·복구·변환 보존과 손실 거절을 검증했다. `64155b8a`에 페이지에 걸쳐 행이 분할된 표 코퍼스를 통합했다. 양형식 저장·복구·양방향 변환의 행 소유·배치·텍스트 및 원본·기존 대상 해시가 일치했다.

[Windows 파일 보호와 복구](evidence/native-rust/nr-17-file-port-integration.md) · [양형식 변환·복구 회귀](evidence/native-rust/nr-17-storage-recovery-regressions.md)

#### NR-18

**업무·채팅·폴더와 설정 복원**

업무·채팅·폴더·보기 상태와 문서별 배율·스크롤·역방향 본문 선택을 검증했다. `ea16d34`에서 두 단계 중첩 셀·F5 및 문단 끝 이모지 뒤 화면 좌표까지 양형식으로 복원했다. `17fc9f72`에 사용자가 지정한 v1 업무 내보내기 미리 보기·가져오기 CLI를 통합했다. 기존 대상·손상·원본 변경 거절과 SHA-256을 확인했다. 실제 창 가져오기와 WebView 내보내기 지원은 진행 중. `4a65fd0c`로 업무 창의 v1 파일 미리 보기·기본 취소·확인 및 기존 스냅샷 거절을 통합했다. 두 형식 문서의 열기와 독립 업무·프로필 보호를 확인했다. `88489afb`로 실제 Windows 파일 선택기의 v1 JSON 확인·취소 및 가져오기 CLI 도움말 검수를 통합했다. 실제 WebView 내보내기와 그림·주석 선택 복원은 진행 중. 후보 `86f4fc22`에서 인라인 PNG의 정확한 구역·문단·컨트롤·업무·파일/이미지 지문으로 선택 상태를 검증했다. 실제 창의 강조 표시는 진행 중.

[업무·채팅 저장](evidence/native-rust/nr-18-workspace-store.md) · [문서별 보기](evidence/native-rust/nr-18-document-view-state.md) · [중첩 셀 복원](evidence/native-rust/nr-18-cell-view-state.md) · [구형 업무 가져오기](evidence/native-rust/nr-18-legacy-profile-import.md)

#### NR-19

**모아찍기·문서 검사·CLI·MCP**

A4 세로 모아보기와 선택 프린터 영역의 2·4쪽 스풀 경로. 실제 WinRT/GDI 메모리 DC에서 5쪽의 3·2면, 순서·빈 칸·간격·비대칭 DPI 검증. 물리 장치·홀짝/역순·기관 검사·MCP 진행 중. 작업 브랜치 `b35a2b9b`에서 홀짝·역순 선택과 2·4쪽 메모리 DC 배치를 Windows 표적 21건으로 검증했다. 메뉴와 물리 프린터 검증 대기. 작업 브랜치 `efbf66c2`의 실제 Windows CLI에서 HWP·HWPX 변환 사본을 양방향 재열기했다. 기존 대상·같은 경로·손상 원본과 손실 변환을 거절하고 원본과 기존 대상의 SHA-256을 보존했다. 작업 브랜치 `170f5ee7`에서 전체 표 소유 경로, 병합 별칭 및 정확한 Unicode 범위의 읽기 전용 투영을 합성 HWP·HWPX 세 쌍에서 검증했다. 새로운 CLI 검사 연결 대기. 작업 브랜치 `00235572`의 CLI에서 중첩·병합 셀 겹침 및 넘침을 검사했다. 양형식 네 쌍과 기존 JSON·원본 해시를 대조했다. `81d2abc5`의 홀짝·역순 인쇄 창과 별개로 CLI 전체 빌드는 진행 중. 작업 후보 `8270fbc0`을 `81d2abc5`와 함께 오프라인 빌드했다. CLI 6건과 양방향 변환 사본·중첩 표 검사·원본 보존이 통과했다. 후보 `752b4303`에서 `64033d63`의 AI 승인과 CLI 검사·양방향 변환을 함께 오프라인 재빌드했다. 최신 본문과 표 찾기 기준으로 통합 대기. `ea16d34`로 HWP↔HWPX 변환 사본과 중첩·병합 셀 겹침·넘침의 CLI 검사를 통합했다. 실제 CLI에서 재열기·덮어쓰기 거절·원본 SHA-256과 기존 출력 호환을 검증했다. `79ad5304`로 `replace-copy --approve`를 통합했다. 원본 SHA-256·문단의 원래 내용을 재검증하고 HWP·HWPX 새 대상만 생성한다. MCP 연결은 진행 중. `03701a3c`로 로컬 MCP stdio에서 Windows 확인, 허용 폴더·원본 SHA·정확 문단·새 대상 조건을 대조하는 편집 사본을 통합했다. 실제 승인 취소와 경합 대상의 바이트 보존을 확인했다. 외부 클라이언트와 배포는 검증 대기. 설치본 `03701a3c` MCP의 실제 승인·취소·경합 대상 보존과 결과 SHA-256을 확인했다. `99561837`에 Word·PDF 가져오기의 지원·손실 계약을 기록했다. 실제 변환 명령은 진행 중.

[Windows 문서 검사·PDF CLI](evidence/native-rust/nr-19-document-cli.md) · [쪽 배치 검사](../apps/editor-native/.dosa/layout_audit.md) · [Windows 1·2·4쪽 모아보기](../apps/editor-native/.dosa/print_preview.md) · [Windows 2·4쪽 인쇄 작업](../apps/editor-native/.dosa/print_workflow.md)

### 3단계 · 업무·AI와 배포

| 작업 | 선행 | 구현 | 검증 | Agent |
| --- | --- | --- | --- | --- |
| [NR-20](#nr-20) 모델 제공자·인증·실계정 연결 | [NR-03](#nr-03) · [NR-18](#nr-18) | ◐ 진행 | ◐ 부분 | ◐ 부분 |
| [NR-21](#nr-21) Agent 도구 실행·승인·되돌리기 | [NR-03](#nr-03) · [NR-18](#nr-18) · [NR-20](#nr-20) | ◐ 진행 | ◐ 부분 | ◐ 부분 |
| [NR-22](#nr-22) 자료 첨부·검색·인용·RAG | [NR-18](#nr-18) · [NR-20](#nr-20) | ◐ 진행 | ◐ 부분 | ◐ 부분 |
| [NR-23](#nr-23) 반복 작업·매크로·기관 양식 | [NR-18](#nr-18) · [NR-21](#nr-21) · [NR-22](#nr-22) | ◐ 진행 | ◐ 부분 | ☐ 미연결 |
| [NR-24](#nr-24) 보안·권한·검토 | [NR-14](#nr-14) · [NR-17](#nr-17) · [NR-21](#nr-21) · [NR-22](#nr-22) | ◐ 진행 | ◐ 부분 | ◐ 부분 |
| [NR-25](#nr-25) Windows 설치·오프라인 배포 | [NR-09](#nr-09) · [NR-16](#nr-16) · [NR-17](#nr-17) · [NR-24](#nr-24) | ◐ 진행 | ◐ 부분 | — |
| [NR-26](#nr-26) 전체 기능·한글·Agent 출시 검수 | [NR-10](#nr-10) · [NR-11](#nr-11) · [NR-12](#nr-12) · [NR-13](#nr-13) · [NR-14](#nr-14) · [NR-15](#nr-15) · [NR-16](#nr-16) · [NR-17](#nr-17) · [NR-18](#nr-18) · [NR-19](#nr-19) · [NR-20](#nr-20) · [NR-21](#nr-21) · [NR-22](#nr-22) · [NR-23](#nr-23) · [NR-24](#nr-24) · [NR-25](#nr-25) | ◐ 진행 | ◐ 부분 | ☐ 미연결 |

#### NR-20

**모델 제공자·인증·실계정 연결**

네 공급자의 편집기 선택·주소 확인·전송·응답·취소와 분리된 DPAPI, 합성 연결 검증. 실제 계정·폐쇄망·업무 채팅 연동 진행 중. 작업 브랜치 `a6a6c362`의 네 제공자 WinHTTP 루프백 회귀 34건이 통과했다. 실계정과 외부 호출은 검증 대기. 작업 브랜치 `5690d482`에서 채팅별 모델 설정과 승인 이후 업무·제공자·모델 변경 거절, 손상 설정과 합성 키 비노출을 검증했다. 창·업무 저장소 연동 대기. 작업 브랜치 `d320e3f1`에서 채팅별 모델 설정을 업무 저장소에 연결하고 오래된 승인·다른 채팅 설정을 전송 직전에 거절했다. 저장소 13건과 모델 27건 통과. 외부 요청·실계정은 사용하지 않았다. 작업 브랜치 `641a2f4f`의 Win32 전송 대화상자에서 두 채팅의 모델 저장·전환·복원, 확인 중 모델 변경과 승인 무효화, 로컬 더미 작업자 실행을 검증했다. 도구 승인과 결합된 회귀와 실계정은 진행 중. `64033d63`으로 채팅별 모델 선택·저장·전환·복원과 전송 직전 재검사를 통합했다. 실제 Win32 메뉴에서 합성 제공자 작업자 실행과 확인 도중 모델 변경에 따른 요청 차단을 검증했다. 작업 브랜치 `d37fc0eb`에서 일반 OpenAI 요청의 WinHTTP 직렬화, 변경된 모델 승인 차단, 합성 응답과 취소를 로컬에서 검증했다. 후보 `46fa2ed6`에서 실제 Win32 본문 다듬기→OpenAI WinHTTP 로컬 합성 요청→도구 승인·취소·Undo를 검증했다. Windows 4건, 모델 런타임 43건 통과. `af6a8b3a`로 실제 Win32에서 OpenAI의 구조화 재작성 요청을 기존 선택과 연결했다. 로컬 WinHTTP에서 일반 요청, 선택한 모델 전달, 전송 취소를 검증했다. 공급자 실계정은 대기. 후보 `2950e21e`에서 Claude 일반·구조화 WinHTTP 요청, PDF·DOCX 자료 승인과 실제 Win32를 통과했다. 새 기준 통합과 실계정은 대기. `d79d6a0b`로 Claude 일반·도구 요청의 실제 Windows 메뉴와 합성 WinHTTP 응답을 통합했다. 기존 OpenAI와 모델·업무 저장 회귀 통과. 실계정은 대기. 후보 `8b1e235f`에서 실제 Win32 Gemini 일반·도구 및 OpenAI·Claude 회귀, 보이는 XLSX 저장 값의 인용을 합성 연결로 검증했다. 최신 기준·실계정 대기. `f34a0f3a`로 Gemini 일반·구조화 요청과 PDF·Word·Excel을 통합했다. 최신 격리 Win32에서 OpenAI·Claude·Gemini의 전송·승인·취소·Undo 및 채팅 전환 8건 통과.

[Windows 네 공급자 선택·전송 확인](evidence/native-rust/nr-20-provider-window.md)

#### NR-21

**Agent 도구 실행·승인·되돌리기**

본문 선택의 별도 전송 확인과 변경 전후 승인, 단일 Undo 및 오래된 버전 거절. 실계정과 다중 도구 실행 진행 중. 작업 브랜치 `e6c777eb`에서 본문 도구 묶음 승인·오래된 요청 거절·실패 원복과 Undo를 Windows 표적 8건으로 검증했다. 제공자·승인 창 연결 대기. 작업 브랜치 `bc73b173`에서 적용 직전 문서 버전·허용 범위 확인, 취소 및 재사용 승인 거절, 복수 편집을 한 Undo로 되돌리는 계약을 표적 12건으로 검증했다. 실제 승인 창의 취소·포커스와 모델 연결은 진행 중. 작업 브랜치 `eee5a9ec`의 격리 Win32 검토 창에서 Escape·닫기, 문서 변경 후 거절, 한 Undo, 명시적 포커스 복원을 검증했다. 앱 메시지 큐 통합 대기. 작업 브랜치 `c8aa9fb8`의 Win32 메시지 큐에 다중 도구 승인 적용을 연결했다. 합성 응답으로 창 종료·취소·포커스, 수동 편집 후 거절, 단일 Undo를 검증했다. 공급자 구조 응답과 통합 기준 검증은 진행 중. `64033d63`으로 실제 Win32 편집기 메뉴의 도구 검토·취소·적용·Undo를 통합했다. 합성 모델 연계 1건과 기존 회귀 3건 통과. 실계정·제공자의 실제 구조화 도구 응답은 진행 중. 작업 후보 `a3f1f0e8`에서 OpenAI Responses에 선택된 본문 교체 도구를 등록하고 구조 응답을 검토·승인 경로에 연결했다. 실제 제공자 검증 및 통합 대기. 후보 `31658829`에서 Anthropic Messages 합성 `tool_use`를 명시 검토 상태로 연결했다. Claude 메뉴 연동과 실계정은 대기. `af6a8b3a`로 OpenAI 구조화 완료 응답의 사용자 검토·승인·취소·Undo를 통합했다. 동일 앱의 다른 승인 경로가 회귀 4건을 통과했다. Claude 합성 후보 `2941760f`는 통합 대기. 후보 `93af6d81`에서 Gemini의 완료된 단일 구조 호출을 사용자 선택에 결합하는 합성 검증을 통과했다. 실제 앱 요청 연결과 실계정은 대기. 후보 `6058404a`의 실제 Win32 Gemini 일반 질문과 슬롯 확인·구조화 도구 승인·취소·Undo를 합성 연결로 검증했다. 최신 AI 통합과 실계정은 대기. 후보 `430b684f`의 HyperCLOVA HCX-005 단일 선택 도구를 실제 재작성 메뉴와 로컬 검토에 연결했다. HCX-007·DASH 일반 요청과 최신 통합·실계정은 검증 대기. 후보 `7614857c`에서 OpenAI·Claude·Gemini·HyperCLOVA의 합성 승인·취소·오래된 채팅 거절과 XLSX를 Win32 6건으로 검증했다. 최신 기준·실계정 대기.

[Windows AI 편집 승인·되돌리기](evidence/native-rust/nr-21-agent-review.md)

#### NR-22

**자료 첨부·검색·인용·RAG**

현재 업무의 연결 HWP/HWPX 한 파일의 본문·셀 정확 검색, 인용 선택, 업무·원본 재확인과 AI 데이터 연결. 다중 자료, 순위, 실계정 답변 검증 진행 중. 작업 브랜치 `64a9cbe4`에서 여러 HWP/HWPX 자료·원문 갱신·첨부 해제 거절을 Windows 표적 8건으로 검증했다. 선택 창 직접 검증과 채팅 단위 격리 대기. 작업 브랜치 `3c8a7507`에서 텍스트 PDF의 페이지별 인용, 원본 교체 시 인용 무효화, 갱신 실패 전 색인 보존을 Windows 표적 3건으로 검증했다. 작업 브랜치 `4baebecb`에서 PDF·HWP/HWPX 혼합 검색, 페이지 인용 소유권, 원본 교체·첨부 제거 뒤 인용 거절을 Windows 표적 28건으로 확인했다. 작업 브랜치 `f3161992`에서 선택한 PDF 페이지·문자 범위를 명시 승인한 자료만 요청에 포함했다. 업무·채팅·모델·목적지·원문 지문을 승인 소비 전 재검사한다. 실제 창 사용자 흐름은 진행 중. 작업 브랜치 `7b74c88a`의 Win32 자료 창에서 연결 PDF 검색·파일명·페이지·선택 발췌와 모델·목적지를 표시하고 명시 승인 후에만 합성 송신을 검증했다. 후보 `5b15a994`에서 두 PDF 중 선택 인용만 실제 Win32 승인 창에 표시하고 합성 공급자에 송신했다. 취소·채팅 전환·같은 목적지의 모델 변경 뒤 송신을 거절했다. 후보 `b1c4a106`에서 DOCX 본문·표 문단 추출·인용과 업무·채팅·SHA 재검사, 승인된 정확한 발췌만 송신하는 포트를 검증했다. `af6a8b3a`로 채팅·모델·공급자·PDF 변경 시 전송을 막고 선택한 발췌만 명시 승인 후 전달하는 Win32 흐름을 통합했다. Word 후보 `5074af87`은 통합 대기. 후보 `d3d962fe`에서 XLSX 저장 값과 시트·A1 주소의 정밀 인용 및 원본·채팅·모델 검토를 확인했다. Excel 선택 창과 DOCX 최신 기준 통합은 진행 중. `d79d6a0b`로 DOCX 본문·표 인용과 PDF·명시 승인·채팅/모델 검사를 함께 통합했다. Excel의 숨김 시트 제외와 실제 승인 후보 `0dfd452f`는 통합 대기. 후보 `c406bc05`에서 같은 업무 폴더의 PDF·DOCX·XLSX 동시 검색과 페이지·문단·시트/셀 발췌 선택을 실제 Win32로 검증했다. 선택형 로컬 OCR 실행 환경은 확보되지 않았다. `f34a0f3a`로 Excel의 보이는 시트·저장 값과 명시 인용 승인을 통합했다. 후보 `86a1e1f7`은 PDF·Word·Excel의 정확 범위와 셀 자연 순서 7결과를 검증했다. 혼합 검색 통합과 OCR 환경 대기.

[Windows 업무 자료 검색·로컬 문서 읽기](evidence/native-rust/nr-22-reference-index.md) · [Windows 인용문 선택](../apps/editor-native/.dosa/reference_selection_dialog.md)

#### NR-23

**반복 작업·매크로·기관 양식**

업무 메뉴에서 치환 정의 이름·템플릿 저장, 다시 불러와 변수 입력·본문 검토, 정확한 선택 삭제 확인. 표·구역 recipe, 기록·재생·기관 양식은 진행 중. 작업 브랜치 `e40ff25a`에서 구역 쪽 설정의 기록·승인·재생과 양형식 사본의 원본 불변·Undo/Redo·구형 기록 호환을 검증했다. 실제 창에서의 검토 연결 대기. 작업 브랜치 `c094f9b3`에서 셀 문단 치환의 기록·검토·재생과 양형식 사본의 Undo/Redo, 기록 스키마 1~3 호환과 원본 보존을 검증했다. 작업 브랜치 `d699857e`에서 위치·텍스트가 같아도 표 너비가 다른 양식 사본의 재생을 거절하는 셀 기하 지문을 검증했다. 양형식 원본과 기록 바이트를 보존했다. 작업 후보 `5bbcdd22`에서 기존 매크로 목록·입력·승인에 셀 치환을 연결해 변경 전후를 확인하고 단일 편집·기록으로 처리한다. 최신 기준 통합 검증은 진행 중. 후보 `11fd74f1`에서 실제 셀 치환 승인 모달과 양형식 원본 보존, Undo 및 이전 정의 읽기를 검증했다. 구역 모달과 최신 기준 통합 대기. 후보 `6396a1a4`와 `8307e231`에서 셀 치환·구역 용지 기록의 실제 검토·취소·단일 Undo, 두 형식 사본과 이전 기록 읽기를 확인했다. 후보 `225fc720`을 `ea16d34` 위에서 빌드하고 셀·구역 기록 및 재생, 모달·취소와 단일 Undo를 양형식에서 검증했다. 후보 `af683d69`에서 OpenAI/PDF Win32 메뉴와 셀·구역 매크로 승인·취소 및 양형식 Undo를 함께 검증했다. 최신 파일 보호 기준 통합 대기. 후보 `07600cbe`에서 최신 파일 보호 기준과 셀·구역 기록 Win32 모달, 라이브러리 5건 및 OpenAI·PDF 회귀가 통과했다. 후보 `e827de0f`의 셀·구역 기록과 `32f718b9`의 양식 복제·변수 검증을 기능별로 검사했다. Windows 양형식과 최신 앱 조합은 진행 중. 후보 `903853f7` 및 `a31b5e1d`에서 셀·구역 기록과 양식 복제·변수 검증을 현재 편집·파일 보호에서 확인했다. 최신 기준 합류 대기.

[반복 치환 입력·검토 창](../apps/editor-native/.dosa/macro_dialog.md) · [업무별 치환 정의 목록](../apps/editor-native/.dosa/macro_library_dialog.md)

#### NR-24

**보안·권한·검토**

선택 인용 데이터 분리와 파일 메뉴의 현재 미저장 일반 본문·선택 문서 읽기 전용 비교. 범위 표시, 버전과 원본 보존 확인. 문서 보안·추적 및 기관 환경 진행 중. 작업 브랜치 `a8fd5c80`에서 OpenAI Responses 합성 도구 응답을 명시 검토로 전달하는 포트를 구현했다. 응답 시점과 사용자 승인 후 적용 시점을 분리하고 취소·실패·버전 검사를 검증했다.

[Windows 참고 자료 검토](../apps/editor-native/.dosa/reference_review_dialog.md) · [두 문서 본문 비교](../apps/editor-native/.dosa/document_compare.md)

#### NR-25

**Windows 설치·오프라인 배포**

휴대 패키지·명시 문서 시작·Open With 생성, 해시 검증 후 버전별 복사 설치. 강제 중단 뒤 이전 CLI와 재시도 확인. 실제 등록·서명·클린 GUI 진행 중. 작업 브랜치 `953acecb`에서 격리 프로필로 체크포인트 GUI와 양형식 CLI를 확인했다. 이전 휴대 패키지의 GUI는 기대 제목을 보고하지 않았고 통합 릴리스·망 분리 검증이 남았다. 작업 브랜치 `bc5e42e8`의 `514ffa84` 기준 오프라인 키트에서 두 설치판의 HWP·HWPX 열기·종료와 중단·재시도·구형 복구 저장을 검증했다. 격리 프로필의 원자 교체가 거절되어 구형 업무·보기 변경 저장은 검증 대기. 작업 브랜치의 `0d3a8d4a` 키트로 설치 중단 복구, 두 형식 열기와 실제 GUI의 새 탭·쪽 나누기·저장 및 원본 보존을 검사했다. 구형 보기·업무의 저장소는 임시 작업 경로에서 각각 6건 통과, 폐기 Known Folder의 설치 GUI 저장은 대기. 작업 브랜치 `f8b2f393`에서 격리 Known Folder의 설치본과 별도 앱 UI 하니스 결과를 비교했다. 업무·보기 변경 저장은 임시 worktree 하니스에서 통과했으며 설치본 최종 검증은 원자 교체 가능 프로필을 기다린다. `35c300ff`로 오프라인 키트 생성기와 휴대 설치·중단 재시도·설치 실행 회귀를 통합했다. 실제 사용자 환경의 등록·서명과 폐기 프로필 설치 GUI 저장 검수는 대기. 작업 브랜치 `37f654a4`에 `f71f6bae` 오프라인 키트와 설치본 다중 탭·탭 간격·중첩 찾기·합성 AI 대화상자 검수 근거를 남겼다. 작업 브랜치 `ab9d7380`에서 `ea16d34` 오프라인 설치본의 HWP↔HWPX CLI·중첩 감사와 실제 정수·월 단위 날짜 채우기를 검증했다. 작업 브랜치 `420f0a2d`의 `af6a8b3a` 설치본에서 PDF 인용과 합성 AI 전송 확인 창을 통과했다. PDF에 별도 Poppler 파일과 `JUEONY_PDFTOTEXT`가 필요하며 설치본 루프백은 Transport(12029)로 실패해 원인 확인 중. `f3724e78`로 검증한 로컬 Poppler 파일의 선택형 오프라인 키트와 설치 진단을 통합했다. 실제 외부 업무 저장은 교체 가능한 폐기 LocalAppData, 설치본 AI 루프백은 TCP 허용 환경이 필요하다. 작업 브랜치 `623007b0`의 `03701a3c` 설치본에서 MCP 초기화 전 목록 거절, 초기화 후 승인 사본 도구 및 동봉 Poppler를 검증했다. `bce4efeb`로 선택형 업무 CLI를 설치 키트의 해시와 설치 경로에 포함했다. 두 CLI 부팅, 합성 업무 왕복·오류 원본 보존을 실제 설치본에서 검증했다.

[Windows 휴대 패키지](native-editor-portable-package.md) · [HWP/HWPX 연결 프로그램](native-editor-file-association.md) · [버전별 오프라인 설치](native-editor-portable-install.md)

#### NR-26

**전체 기능·한글·Agent 출시 검수**

현 작업 휴대 패키지·CLI에서 HWP/HWPX와 독립 PDF 물리 치수·한영 추출·보존 확인. 한글 2024·실계정·물리 인쇄·오프라인 클린 설치 진행 중. 작업 브랜치 `a5cddaba`에서 기존 `8130bd3d` 바이너리의 합성 코퍼스 HWP·HWPX 8개가 통과했다. 첫 줄의 들여쓰기 24pt 이동과 원본·기존 출력 보존을 확인했다. 새로운 통합 기준과 외부 검수 항목은 대기. 작업 브랜치 `7649aff8`에서 정확한 `ae5f0b50` Git 아카이브의 합성 코퍼스 8개와 탭 모델·다문단 붙여넣기·보기 상태 표적 회귀를 검증했다. 새 통합 기준과 실제 환경 검수는 진행 중. 작업 브랜치 `3dc0d4d2`의 독립 `0d3a8d4a` 빌드에서 두 형식 쪽 경계·캐럿·본문의 Poppler 검사와 직접 셀 병합·분할·원본 보존이 통과했다. 한글 2024는 등록·설치 경로 조회에서 실행 근거를 확인하지 못했다. `ec353b2c`로 독립 검수 실행기·합성 문서 생성기·세 기준의 증거를 통합했다. 81d2abc5의 홀짝 역순과 빈 인쇄 슬롯은 통과했다. 중첩 셀 끝 이모지 뒤 주소의 화면 좌표는 반환되지 않아 회귀 수정 중. 작업 검수 `e4217511`에서 채팅별 모델 계약 5건·도구 12건 통과, 실제 Win32 두 형식 동작은 통과했다. 격리 데스크톱 종료가 ERROR_BUSY로 전체 실패해 테스트 수명 수정 중이다. 엄격 캐럿 회귀는 수정 후보를 독립 재검증한다. `816cc195`로 독립 중첩 이모지 캐럿·찾기·서식 및 Agent 검수 도구를 통합했다. 양형식 끝 캐럿과 역방향 F5, 채팅 모델 1건 및 양형식 도구 10건은 원본 보존·종료 코드까지 통과했다. `f9c39e36`로 `ea16d34` 양형식 독립 검수 근거를 통합했다. 엄격 캐럿·F5, 정수·날짜 모달의 취소·Undo/Redo·재열기, CLI 6건과 변환 6건 및 원본·기존 대상 보존이 통과했다. `1248b38f`로 실제 Windows의 독립 채팅 모델 1건·OpenAI 합성 7건·PDF 승인 6건과 발췌 한도 검수를 통합했다. 모든 자식 프로세스의 종료 및 원본 보존을 확인했다. `e3d3e836`로 `1248b38f`의 독립 양형식 저장 잠금·강제 종료·손실 보호·구역·글꼴·수동 표 계산 검수를 통합했다. 자식 10개와 상위 29건 통과. `6f4eed9a`에 `03701a3c` 독립 격리 앱 4건·MCP 4건을 통합했다. Claude·Word·업무 가져오기와 실제 MCP 확인의 양방향 사본 재열기·취소·기존 원본 SHA-256을 확인했다. `2cac8fb4`로 `88489afb`의 실제 독립 Windows 자식 7건과 모델 런타임 29건을 반영했다. 양형식 구역·스타일·수식·삭제·손실 안내 및 원본 보호가 통과했다.

[Windows 릴리스 자동 검수](native-editor-release-check.md) · [HWP/HWPX PDF 치수·텍스트 독립 검수](evidence/native-rust/nr-07-cli-pdf-poppler.md)

## 기능별 세부 체크리스트

기능별 표에서 기존 기능 ID와 네이티브 담당 작업을 확인할 수 있다.

### 업무·채팅·폴더 관리

실행 작업 4개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G005](<features/01-workspaces.md#g005>) 업무 생성·전환·이름 변경 | [NR-18](#nr-18) | ☑ 완료 | ☑ 완료 | — | [Windows 업무 생성·이름 변경·전환·재실행](evidence/native-rust/nr-18-workspace-store.md) |
| [G006](<features/01-workspaces.md#g006>) 업무별 독립 채팅 생성·전환·이름 변경 | [NR-18](#nr-18) | ◐ 진행 | ◐ 부분 | — | [Windows 업무 관리](../apps/editor-native/.dosa/workspace_dialog.md) · [현재 채팅 기록](../apps/editor-native/.dosa/workspace_chat_view.md) |
| [G007](<features/01-workspaces.md#g007>) 여러 로컬 폴더 연결과 계층 트리 | [NR-18](#nr-18) | ◐ 진행 | ◐ 부분 | — | [Windows 업무 폴더 관리](evidence/native-rust/nr-18-linked-folders.md) |
| [G008](<features/01-workspaces.md#g008>) 폴더 연결 해제 시 원본 유지 | [NR-18](#nr-18) | ◐ 진행 | ◐ 부분 | — | [Windows 업무 폴더 관리](evidence/native-rust/nr-18-linked-folders.md) |

### AI 연결·Agent 실행

실행 작업 21개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G074](<features/02-agent-and-models.md#g074>) GPT Responses adapter와 연결 설정 | [NR-20](#nr-20) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G075](<features/02-agent-and-models.md#g075>) Claude Messages adapter와 연결 설정 | [NR-20](#nr-20) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G076](<features/02-agent-and-models.md#g076>) Gemini GenerateContent adapter와 연결 설정 | [NR-20](#nr-20) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G077](<features/02-agent-and-models.md#g077>) HyperCLOVA v3 adapter와 연결 설정 | [NR-20](#nr-20) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G078](<features/02-agent-and-models.md#g078>) 모델·제공자 선택을 실제 요청에 반영 | [NR-20](#nr-20) | ◐ 진행 | ◐ 부분 | ◐ 부분 | [실제 편집기 채팅 모델과 승인](evidence/native-rust/nr-20-nr-21-win32-integration.md) · [OpenAI·Claude·Gemini Windows 회귀](evidence/native-rust/nr-20-gemini-excel-integration.md) · [네 제공자 WinHTTP 루프백](evidence/native-rust/nr-20-provider-loopback.md) |
| [G079](<features/02-agent-and-models.md#g079>) DPAPI 키 보관·교체·삭제·재시작 복원 | [NR-20](#nr-20) · [NR-24](#nr-24) · [NR-25](#nr-25) | ◐ 진행 | ◐ 부분 | — | [Windows DPAPI 키 저장·입력 창](evidence/native-rust/nr-20-openai-runtime.md) |
| [G131](<features/02-agent-and-models.md#g131>) 모델 도구 지원 확인과 허용 주소 제어 | [NR-20](#nr-20) · [NR-21](#nr-21) · [NR-24](#nr-24) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N024](<features/02-agent-and-models.md#n024>) 브라우저 인증 링크 기반 계정 연결 | [NR-20](#nr-20) · [NR-24](#nr-24) · [NR-25](#nr-25) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N025](<features/02-agent-and-models.md#n025>) GPT 실제 계정·모델 호출 검증 | [NR-20](#nr-20) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N026](<features/02-agent-and-models.md#n026>) Claude 실제 계정 회귀와 오류 검증 | [NR-20](#nr-20) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N027](<features/02-agent-and-models.md#n027>) Gemini 실제 계정·모델 호출 검증 | [NR-20](#nr-20) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N028](<features/02-agent-and-models.md#n028>) 기관 HyperCLOVA endpoint·권한·망 검증 | [NR-20](#nr-20) · [NR-24](#nr-24) · [NR-25](#nr-25) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G080](<features/02-agent-and-models.md#g080>) 현재 미저장 문서 snapshot으로 문맥 구성 | [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G081](<features/02-agent-and-models.md#g081>) 진행·오류·취소와 실행 기록 | [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G082](<features/02-agent-and-models.md#g082>) 요청 변경 확인·undo/redo | [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G083](<features/02-agent-and-models.md#g083>) 읽기·편집 facade와 제공자 Port 분리 | [NR-21](#nr-21) | ◐ 진행 | ◐ 부분 | ◐ 부분 | [Windows AI 편집 승인·되돌리기](evidence/native-rust/nr-21-agent-review.md) |
| [G086](<features/02-agent-and-models.md#g086>) 2~3회 후보 검토 후 한 번 적용 | [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N029](<features/02-agent-and-models.md#n029>) 변경 비교 화면을 문서 구조 중심으로 개선 | [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N030](<features/02-agent-and-models.md#n030>) 전체 문서 장문 context 예산·선택 확장 | [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N031](<features/02-agent-and-models.md#n031>) 관찰→도구 실행→결과 확인 Agent loop | [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N032](<features/02-agent-and-models.md#n032>) tool 결과 기반 재계획·복구·중단 정책 | [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |

### 참고 자료·검색·RAG

실행 작업 11개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G009](<features/03-references-and-rag.md#g009>) 폴더 없이 참고 파일 첨부 | [NR-22](#nr-22) | ☐ 계획 | ☐ 미검증 | — | — |
| [G010](<features/03-references-and-rag.md#g010>) 임시 자료의 업무·채팅 격리 | [NR-22](#nr-22) | ☐ 계획 | ☐ 미검증 | — | — |
| [G011](<features/03-references-and-rag.md#g011>) 자료 원본을 모델 시스템 명령과 분리 | [NR-22](#nr-22) | ◐ 진행 | ◐ 부분 | — | [Windows 인용문 선택](../apps/editor-native/.dosa/reference_selection_dialog.md) · [승인 원문의 공급자 데이터 분리](../apps/editor-native/.dosa/model_runtime/reference_data.md) |
| [G084](<features/03-references-and-rag.md#g084>) 명시한 자료의 메모리 문자열 검색 | [NR-22](#nr-22) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 업무 자료 문자열 검색](evidence/native-rust/nr-22-reference-index.md) |
| [G085](<features/03-references-and-rag.md#g085>) 검색 코퍼스 21파일·정답 질문 22개 | [NR-22](#nr-22) | ☐ 계획 | ☐ 미검증 | — | — |
| [G126](<features/03-references-and-rag.md#g126>) PDF·Word·Excel 참고 자료 추출 | [NR-22](#nr-22) | ◐ 진행 | ◐ 부분 | ◐ 부분 | [Windows PDF 인용](evidence/native-rust/nr-20-nr-21-nr-22-ai-integration.md) · [Windows DOCX 인용](evidence/native-rust/nr-20-claude-word-integration.md) · [Windows XLSX 셀 값 인용](evidence/native-rust/nr-20-gemini-excel-integration.md) |
| [N033](<features/03-references-and-rag.md#n033>) 검색 순위·구본 우선 문제와 무답 판별 | [NR-22](#nr-22) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N034](<features/03-references-and-rag.md#n034>) 표 숫자·셀/문단 좌표 기반 출처 | [NR-22](#nr-22) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 참고 자료의 본문·표 주소](evidence/native-rust/nr-22-source-address.md) |
| [N035](<features/03-references-and-rag.md#n035>) 로컬 상시 증분 자료 색인 | [NR-22](#nr-22) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N036](<features/03-references-and-rag.md#n036>) BM25·임베딩·hybrid 검색 비교 실험 | [NR-22](#nr-22) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N037](<features/03-references-and-rag.md#n037>) 실제 모델의 근거·인용·prompt injection 평가 | [NR-22](#nr-22) · [NR-21](#nr-21) · [NR-24](#nr-24) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |

### 반복 작업·공무원 업무 양식

실행 작업 7개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G087](<features/04-macros-and-business.md#g087>) 업무별 반복 명령 저장·변수·재실행 | [NR-23](#nr-23) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [업무별 치환 정의 목록과 실행](../apps/editor-native/.dosa/macro_library_dialog.md) · [Windows 반복 치환 입력·검토](../apps/editor-native/.dosa/macro_dialog.md) |
| [G088](<features/04-macros-and-business.md#g088>) 구역·쪽·바탕쪽 반복 recipe 확장 | [NR-23](#nr-23) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G089](<features/04-macros-and-business.md#g089>) 공문·계획·결과 보고 기본 초안 | [NR-23](#nr-23) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G133](<features/04-macros-and-business.md#g133>) 변수를 채운 기본 업무 양식 사본 | [NR-23](#nr-23) | ☐ 계획 | ☐ 미검증 | — | — |
| [N038](<features/04-macros-and-business.md#n038>) 반복 작업의 표·개체 명령 확장 | [NR-23](#nr-23) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N039](<features/04-macros-and-business.md#n039>) 수동 편집 동작의 매크로 기록·재생 | [NR-23](#nr-23) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N040](<features/04-macros-and-business.md#n040>) 기관별 공식 양식·공문 업무 흐름 | [NR-23](#nr-23) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |

### 파일·저장·복구·형식 보존

실행 작업 26개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G093](<features/05-files-storage-recovery.md#g093>) 실제 저장 파일 readback 후 성공 확인 | [NR-06](#nr-06) · [NR-08](#nr-08) · [NR-17](#nr-17) | ◐ 진행 | ◐ 부분 | — | [Windows 파일 선택·재실행 검증](evidence/native-rust/nr-06-file-dialog-windows.md) |
| [G094](<features/05-files-storage-recovery.md#g094>) 다른 형식 저장 뒤 출력 형식 유지·취소·재저장 | [NR-06](#nr-06) · [NR-08](#nr-08) · [NR-17](#nr-17) | ☐ 계획 | ☐ 미검증 | — | — |
| [G102](<features/05-files-storage-recovery.md#g102>) Windows Rust 저장 기준·실제 바이트·잠금 보호 | [NR-06](#nr-06) · [NR-08](#nr-08) · [NR-17](#nr-17) | ◐ 진행 | ◐ 부분 | — | [Windows 파일 선택·재실행 검증](evidence/native-rust/nr-06-file-dialog-windows.md) |
| [G065](<features/05-files-storage-recovery.md#g065>) 문서 사본에서 적용→저장→재열기 사전 검사 | [NR-17](#nr-17) · [NR-03](#nr-03) · [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G066](<features/05-files-storage-recovery.md#g066>) 오래된 문서 버전 결과의 덮어쓰기 거절 | [NR-17](#nr-17) · [NR-03](#nr-03) · [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G067](<features/05-files-storage-recovery.md#g067>) 부분 Native 변경·재렌더 실패의 요청 원복 | [NR-17](#nr-17) · [NR-03](#nr-03) · [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G068](<features/05-files-storage-recovery.md#g068>) 복구 렌더와 새 변경 검증의 분리 | [NR-17](#nr-17) · [NR-03](#nr-03) · [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G069](<features/05-files-storage-recovery.md#g069>) HWPX 기본 탭 저장 값 보정 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G070](<features/05-files-storage-recovery.md#g070>) 숨김 끝 문단의 실제 페이지 소유 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G071](<features/05-files-storage-recovery.md#g071>) 겹침 금지 HWP 후속 표의 저장 앵커 소유 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G072](<features/05-files-storage-recovery.md#g072>) HWP 메모 carrier의 본문 소유 분리 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G073](<features/05-files-storage-recovery.md#g073>) 표 바깥 여백의 HWP/HWPX 모델·저장 일치 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G090](<features/05-files-storage-recovery.md#g090>) HWP 단순 겹침 표 tail의 저장 snapshot 원점 기록 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G092](<features/05-files-storage-recovery.md#g092>) HWP 글상자 알려진 세로 정렬과 raw list 비트 동기화 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G096](<features/05-files-storage-recovery.md#g096>) HWP 겹침 표 뒤 단일 본문 글줄의 저장 원점 보존 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G097](<features/05-files-storage-recovery.md#g097>) 알려진 HWP 겹침 배치 손상의 원본 쓰기 차단 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ◐ 진행 | ◐ 부분 | — | [Windows 원본 보존과 복구](evidence/native-rust/nr-17-file-port-integration.md) |
| [G101](<features/05-files-storage-recovery.md#g101>) 복구본 내용·업무 지문 검증과 강제 종료 복원 | [NR-17](#nr-17) · [NR-18](#nr-18) | ◐ 진행 | ◐ 부분 | — | [Windows 복구·별도 편집기 프로세스](evidence/native-rust/nr-17-recovery-store.md) |
| [G103](<features/05-files-storage-recovery.md#g103>) 다운로드 최종 승인·출력 형식·원본 연결 수명 | [NR-17](#nr-17) · [NR-06](#nr-06) · [NR-16](#nr-16) | ◐ 진행 | ◐ 부분 | — | [Windows 파일 선택·재실행 검증](evidence/native-rust/nr-06-file-dialog-windows.md) |
| [G104](<features/05-files-storage-recovery.md#g104>) 복구본 폐기 실패 시 열린 문서 상태 보존 | [NR-17](#nr-17) · [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [G105](<features/05-files-storage-recovery.md#g105>) 겹침 표 후속 여러 줄 본문·캡션 원점 보존 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G106](<features/05-files-storage-recovery.md#g106>) 후속 통째 표의 의미 흐름과 실제 양수 offset 보존 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G107](<features/05-files-storage-recovery.md#g107>) 네이티브 파일 선택·저장·복구 후 실제 창 종료 | [NR-17](#nr-17) · [NR-06](#nr-06) · [NR-16](#nr-16) · [NR-18](#nr-18) | ◐ 진행 | ◐ 부분 | — | [Windows 파일 선택·재실행 검증](evidence/native-rust/nr-06-file-dialog-windows.md) |
| [N001](<features/05-files-storage-recovery.md#n001>) HWP 겹침 표의 복잡 배치·불명확 원점 저장 보존 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [N002](<features/05-files-storage-recovery.md#n002>) 공개 형식 변환의 필드 보존 차이 4건 | [NR-17](#nr-17) | ☐ 계획 | ☐ 미검증 | — | — |
| [N046](<features/05-files-storage-recovery.md#n046>) HWPX 문단 textDir의 HWP5 형식 보존 | [NR-17](#nr-17) · [NR-01](#nr-01) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G129](<features/05-files-storage-recovery.md#g129>) Word·PDF의 HWPX 변환 사본 | [NR-19](#nr-19) · [NR-17](#nr-17) | ☐ 계획 | ☐ 미검증 | — | — |

### 본문 편집·입력·선택·찾기

실행 작업 15개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [A001](<features/06-editing-and-selection.md#a001>) 새 본문 문서 작성 | [NR-03](#nr-03) · [NR-04](#nr-04) · [NR-06](#nr-06) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 편집기·저장 검사](evidence/native-rust/nr-02-nr-06-editor-windows.md) |
| [A002](<features/06-editing-and-selection.md#a002>) 여러 본문 문단 삽입 | [NR-03](#nr-03) · [NR-04](#nr-04) · [NR-08](#nr-08) · [NR-21](#nr-21) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 문단·공개 명령 검사](evidence/native-rust/nr-10-paragraph-wrapper.md) · [Windows 문단·이력 키 검사](evidence/native-rust/nr-04-body-keyboard-windows.md) |
| [A003](<features/06-editing-and-selection.md#a003>) 본문 범위 교체 | [NR-03](#nr-03) · [NR-04](#nr-04) · [NR-08](#nr-08) · [NR-21](#nr-21) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 편집기·저장 검사](evidence/native-rust/nr-02-nr-06-editor-windows.md) · [Windows 문서 이력 검사](evidence/native-rust/nr-03-edit-history-windows.md) |
| [A004](<features/06-editing-and-selection.md#a004>) 본문 범위 삭제 | [NR-03](#nr-03) · [NR-04](#nr-04) · [NR-08](#nr-08) · [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G019](<features/06-editing-and-selection.md#g019>) 본문과 표의 한글 IME 조합 보호 | [NR-04](#nr-04) · [NR-05](#nr-05) · [NR-08](#nr-08) | ◐ 진행 | ◐ 부분 | — | [실제 Windows 표 셀 두벌식](evidence/native-rust/nr-04-cell-input-window.md) · [Windows 두벌식과 본문 편집](evidence/native-rust/nr-04-selection-clipboard-windows.md) |
| [G110](<features/06-editing-and-selection.md#g110>) 본문 경계 선택과 기본 서식 단축키 | [NR-04](#nr-04) | ◐ 진행 | ◐ 부분 | — | [여러 문단 선택·삭제·Undo](evidence/native-rust/nr-04-multi-paragraph-selection-windows.md) · [Windows 선택·클립보드·두벌식](evidence/native-rust/nr-04-selection-clipboard-windows.md) |
| [G023](<features/06-editing-and-selection.md#g023>) 특수 공백·하이픈 입력 | [NR-10](#nr-10) | ☐ 계획 | ☐ 미검증 | — | — |
| [G024](<features/06-editing-and-selection.md#g024>) 본문 책갈피와 탐색 이력 | [NR-10](#nr-10) · [NR-14](#nr-14) | ☐ 계획 | ☐ 미검증 | — | — |
| [G108](<features/06-editing-and-selection.md#g108>) 본문 모양 복사 원자적 되돌리기 | [NR-10](#nr-10) | ☐ 계획 | ☐ 미검증 | — | — |
| [G109](<features/06-editing-and-selection.md#g109>) 본문·표·중첩 표 찾기와 안전한 바꾸기 | [NR-10](#nr-10) | ☑ 완료 | ◐ 부분 | — | [본문 찾기·교체](evidence/native-rust/nr-10-editable-body.md) · [중첩 표 찾기와 실제 Windows 창](evidence/native-rust/nr-10-nested-cell-find-api.md) |
| [G114](<features/06-editing-and-selection.md#g114>) 선택한 표·그림·도형 잘라내기 실패 보호 | [NR-10](#nr-10) | ☐ 계획 | ☐ 미검증 | — | — |
| [G115](<features/06-editing-and-selection.md#g115>) Unicode 단어 삭제와 블록 선택 경계 | [NR-10](#nr-10) | ☐ 계획 | ☐ 미검증 | — | — |
| [G117](<features/06-editing-and-selection.md#g117>) 본문·셀 잘라내기의 rich clipboard 성공 확인 | [NR-10](#nr-10) | ☐ 계획 | ☐ 미검증 | — | — |
| [G118](<features/06-editing-and-selection.md#g118>) 표 셀 경계의 자동 단어 삭제 보호 | [NR-10](#nr-10) | ☐ 계획 | ☐ 미검증 | — | — |
| [G119](<features/06-editing-and-selection.md#g119>) 서식 있는 붙이기 실패 원문 보존 | [NR-10](#nr-10) | ☐ 계획 | ☐ 미검증 | — | — |

### 글자·문단·스타일·번호

실행 작업 25개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [A008](<features/07-formatting-and-styles.md#a008>) 다음 문단 스타일 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A009](<features/07-formatting-and-styles.md#a009>) 문단 스타일 이름 변경 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A010](<features/07-formatting-and-styles.md#a010>) 저장 모양을 공유하는 스타일 생성 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A011](<features/07-formatting-and-styles.md#a011>) 구역 개요 정의의 수준 적용·해제 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A012](<features/07-formatting-and-styles.md#a012>) 새 기본 문단 번호 생성 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A013](<features/07-formatting-and-styles.md#a013>) 문단 번호 모양 복제 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A014](<features/07-formatting-and-styles.md#a014>) 기본 글머리표 생성 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A015](<features/07-formatting-and-styles.md#a015>) 저장된 번호·글머리표 적용·해제 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A016](<features/07-formatting-and-styles.md#a016>) 문단 기본 테두리·배경 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A017](<features/07-formatting-and-styles.md#a017>) 문단 사용자·자동 탭 | [NR-11](#nr-11) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [양형식 문단 탭 회귀](../apps/editor-native/tests/native_paragraph_tabs.rs) · [Windows 문단 탭](../apps/editor-native/src/window_tabs_test.rs) |
| [A029](<features/07-formatting-and-styles.md#a029>) 본문 글꼴·글자 서식 | [NR-11](#nr-11) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 글꼴 메뉴·양형식 재열기](evidence/native-rust/nr-11-body-font-menu.md) · [글자 서식 단축키](evidence/native-rust/nr-11-underline.md) |
| [A030](<features/07-formatting-and-styles.md#a030>) 본문 문단 서식 | [NR-11](#nr-11) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 문단 정렬 메뉴·래퍼](../engine/rhwp-wrap/.dosa/paragraph_alignment.md) |
| [A039](<features/07-formatting-and-styles.md#a039>) 기존 문단 스타일 적용 | [NR-11](#nr-11) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 저장 문단 스타일·직접 서식 유지](evidence/native-rust/nr-11-body-style-selection.md) |
| [G020](<features/07-formatting-and-styles.md#g020>) Ctrl+1~0 기본 스타일과 입력 문맥 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | — | — |
| [G021](<features/07-formatting-and-styles.md#g021>) 문단 여백·첫 줄 증감 빠른키 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | — | — |
| [G036](<features/07-formatting-and-styles.md#g036>) 글자 스타일의 선택 범위 모양 적용 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | — | — |
| [G037](<features/07-formatting-and-styles.md#g037>) 문단 끝 Enter의 다음 스타일 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | — | — |
| [G038](<features/07-formatting-and-styles.md#g038>) 스타일 순서 이동과 참조 재배치 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | — | — |
| [G039](<features/07-formatting-and-styles.md#g039>) 특수 영역의 스타일 모양 전파 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | — | — |
| [G113](<features/07-formatting-and-styles.md#g113>) 새 글꼴 선언과 언어별 글꼴 참조 보존 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | — | — |
| [G120](<features/07-formatting-and-styles.md#g120>) 글자·문단 대화상자의 오래된 적용 대상 거절 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | — | — |
| [N011](<features/07-formatting-and-styles.md#n011>) 스타일 가져오기·내보내기 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N012](<features/07-formatting-and-styles.md#n012>) 범위 글자 스타일의 영구 정의 연결 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N013](<features/07-formatting-and-styles.md#n013>) 스타일마당과 사용자 번호키 재할당 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N022](<features/07-formatting-and-styles.md#n022>) 문단 여백 복합키의 한글 차이 해결 | [NR-11](#nr-11) | ☐ 계획 | ☐ 미검증 | — | — |

### 표·셀·크기·계산

실행 작업 43개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [A031](<features/08-tables.md#a031>) 새 단순 표 생성 | [NR-05](#nr-05) · [NR-08](#nr-08) · [NR-12](#nr-12) · [NR-21](#nr-21) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 새 표](../apps/editor-native/.dosa/insert_table_dialog.md) · [Windows 양형식 표 셀 검사](evidence/native-rust/nr-12-cell-wrapper.md) |
| [A032](<features/08-tables.md#a032>) 단순 셀 원문 검사·교체 | [NR-05](#nr-05) · [NR-08](#nr-08) · [NR-12](#nr-12) · [NR-21](#nr-21) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 단순 셀 전환과 입력](evidence/native-rust/nr-04-cell-input-window.md) |
| [A005](<features/08-tables.md#a005>) 사각형 셀 병합 | [NR-12](#nr-12) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 표 셀 병합·Undo/Redo](../apps/editor-native/src/window_tabs_test.rs) |
| [A006](<features/08-tables.md#a006>) 연속 제목 행 지정·반복 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A007](<features/08-tables.md#a007>) 표 쪽 나눔 none/cell/row | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A033](<features/08-tables.md#a033>) 단순 셀 서식·안 여백·열 너비·행 높이 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A035](<features/08-tables.md#a035>) 단순 표 행 추가 | [NR-12](#nr-12) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 표 행 삽입 메뉴와 양형식 재열기](evidence/native-rust/nr-12-table-row.md) |
| [A036](<features/08-tables.md#a036>) 단순 표 열 추가 | [NR-12](#nr-12) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 왼쪽·오른쪽 열 삽입](../apps/editor-native/.dosa/native_table_columns.md) |
| [A037](<features/08-tables.md#a037>) 단순 표 행 삭제 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A038](<features/08-tables.md#a038>) 단순 표 열 삭제 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A047](<features/08-tables.md#a047>) 기본 병합 셀 증거 격자 분할 | [NR-12](#nr-12) | ☑ 완료 | ◐ 부분 | ☐ 미연결 | [Windows 표 셀 분할·두 형식 저장](../apps/editor-native/tests/native_table_spans.rs) |
| [A048](<features/08-tables.md#a048>) 표 내부 행 경계 나누기 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A049](<features/08-tables.md#a049>) 조회된 호환 다음 표 붙이기 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A050](<features/08-tables.md#a050>) 병합 주 셀의 지정 문단 교체 | [NR-12](#nr-12) · [NR-21](#nr-21) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A051](<features/08-tables.md#a051>) 비병합 셀의 지정 행·열 분할 | [NR-12](#nr-12) · [NR-21](#nr-21) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G040](<features/08-tables.md#g040>) 단순 문자열→표·표→문자열 변환 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | — | — |
| [G041](<features/08-tables.md#g041>) 정수 자동 채우기 | [NR-12](#nr-12) | ☑ 완료 | ☑ 완료 | — | [Windows F5 정수 채우기와 양형식 검증](evidence/native-rust/nr-12-table-integer-menu.md) |
| [G042](<features/08-tables.md#g042>) 셀 높이/너비 수동 균등 경로 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G043](<features/08-tables.md#g043>) 연속 여러 제목 행과 반복 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G044](<features/08-tables.md#g044>) 표·셀 보호 상태의 Native 재확인 | [NR-12](#nr-12) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 기본 표 셀 검사](evidence/native-rust/nr-12-cell-wrapper.md) |
| [G045](<features/08-tables.md#g045>) HWPX 셀 안 여백 네 방향·기본값 복귀 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G046](<features/08-tables.md#g046>) 표 기본 안 여백 변경 뒤 재배치 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | — | — |
| [G047](<features/08-tables.md#g047>) HWPX 열 너비 같게·정수 나머지 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G048](<features/08-tables.md#g048>) HWPX 열 너비 mm 직접 지정 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G049](<features/08-tables.md#g049>) HWPX 행 높이 같게·정수 나머지 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G050](<features/08-tables.md#g050>) HWPX 행 높이 mm 직접 지정 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G051](<features/08-tables.md#g051>) HWPX 한 쪽 평면 표 사각형 병합 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G052](<features/08-tables.md#g052>) 병합 중 다른 표의 같은 길이 텍스트 오염 거절 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G095](<features/08-tables.md#g095>) 속성창 변경값만 적용해 원본 정밀도 유지 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | — | — |
| [G098](<features/08-tables.md#g098>) 병합 행 경계 추가·삭제 시 검증된 셀 높이 동기화 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | — | — |
| [G121](<features/08-tables.md#g121>) 날짜 자동 채우기의 실행 거절·실패 보존 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | — | — |
| [G122](<features/08-tables.md#g122>) 표 계산 결과 자릿수·실제 셀 주소·원자적 적용 | [NR-12](#nr-12) | ◐ 진행 | ◐ 부분 | — | [Windows 수동 계산·승인·Undo](evidence/native-rust/nr-12-table-calculation-modal.md) |
| [G123](<features/08-tables.md#g123>) 표·셀 크기 대화상자의 오래된 대상 거절 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | — | — |
| [G125](<features/08-tables.md#g125>) 쪽 배치와 표 셀 넘침 검사 | [NR-12](#nr-12) · [NR-19](#nr-19) · [NR-26](#nr-26) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [CLI 중첩·병합 셀 겹침·넘침](evidence/native-rust/nr-19-table-cell-projection.md) |
| [G132](<features/08-tables.md#g132>) 중첩 표의 단일 행 셀 병합과 분할 | [NR-12](#nr-12) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N003](<features/08-tables.md#n003>) 병합 셀 기본 분할의 Agent 계약·실행 | [NR-12](#nr-12) · [NR-21](#nr-21) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N004](<features/08-tables.md#n004>) 기존 병합 원본의 후속 Agent 셀 편집 | [NR-12](#nr-12) · [NR-21](#nr-21) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N005](<features/08-tables.md#n005>) 임의 N×M 셀 분할 Agent | [NR-12](#nr-12) · [NR-21](#nr-21) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N006](<features/08-tables.md#n006>) 중첩 표 Agent 조회·경로·편집 | [NR-12](#nr-12) · [NR-21](#nr-21) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N007](<features/08-tables.md#n007>) 병합 포함 행/열 추가·삭제 Agent | [NR-12](#nr-12) · [NR-21](#nr-21) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N008](<features/08-tables.md#n008>) 표 나누기·붙이기 Agent | [NR-12](#nr-12) · [NR-21](#nr-21) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N009](<features/08-tables.md#n009>) 표 계산식 Agent 편집·갱신 | [NR-12](#nr-12) · [NR-21](#nr-21) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N010](<features/08-tables.md#n010>) 날짜·수식 자동 채우기 | [NR-12](#nr-12) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 날짜 채우기](evidence/native-rust/nr-12-table-date-menu.md) · [Windows 수식 채우기 메뉴와 재열기](evidence/native-rust/nr-12-table-formula-menu.md) |

### 쪽·구역·용지·배경

실행 작업 23개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [A034](<features/09-pages-and-sections.md#a034>) 용지·방향·여백 | [NR-05](#nr-05) · [NR-08](#nr-08) · [NR-13](#nr-13) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 용지 설정 메뉴와 재열기](evidence/native-rust/nr-13-page-setup.md) |
| [A026](<features/09-pages-and-sections.md#a026>) 검증된 일반 본문 구역 합치기 | [NR-13](#nr-13) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [이전 구역 합치기와 실제 양형식 편집](evidence/native-rust/nr-13-section-merge.md) |
| [A027](<features/09-pages-and-sections.md#a027>) 검증된 빈 본문 구역 삭제 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A028](<features/09-pages-and-sections.md#a028>) 일반 본문 구역 나누기 | [NR-13](#nr-13) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 구역 나누기](evidence/native-rust/nr-13-section-break.md) |
| [A040](<features/09-pages-and-sections.md#a040>) 구역 단 설정 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A041](<features/09-pages-and-sections.md#a041>) 쪽 감추기 플래그 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A042](<features/09-pages-and-sections.md#a042>) 구역 기본 탭 | [NR-13](#nr-13) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [양형식 구역 기본 탭 회귀](../apps/editor-native/tests/native_section_tabs.rs) · [Windows 구역 탭](../apps/editor-native/src/window_tabs_test.rs) |
| [A043](<features/09-pages-and-sections.md#a043>) HWPX 기본 본문 줄 번호 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A044](<features/09-pages-and-sections.md#a044>) 기본 단색 쪽 배경 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A045](<features/09-pages-and-sections.md#a045>) 기본 텍스트 바탕쪽 지정 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A046](<features/09-pages-and-sections.md#a046>) 기본 텍스트 바탕쪽 삭제 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G053](<features/09-pages-and-sections.md#g053>) 수동 쪽 테두리의 적용 범위/포함 정책 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G054](<features/09-pages-and-sections.md#g054>) 단색/두 색 쪽 그러데이션 배경 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G055](<features/09-pages-and-sections.md#g055>) 로컬 그림 쪽 배경과 안전한 자산 저장 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | — | — |
| [G056](<features/09-pages-and-sections.md#g056>) 구역 용지·방향·여백 범위 설정 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G057](<features/09-pages-and-sections.md#g057>) 기본 텍스트 바탕쪽 수동 편집 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G058](<features/09-pages-and-sections.md#g058>) HWPX 기본 본문 줄 번호 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G059](<features/09-pages-and-sections.md#g059>) 완전한 본문 쪽 삭제 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | — | — |
| [G060](<features/09-pages-and-sections.md#g060>) 기본 본문 쪽 복사·붙이기 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | — | — |
| [G061](<features/09-pages-and-sections.md#g061>) 다른 용지 본문 쪽 붙이기 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | — | — |
| [G062](<features/09-pages-and-sections.md#g062>) 기본 문단/글자 스타일의 쪽 붙이기 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | — | — |
| [G063](<features/09-pages-and-sections.md#g063>) 그림 포함 본문 쪽 붙이기 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | — | — |
| [G064](<features/09-pages-and-sections.md#g064>) 검증된 빈 본문 구역 삭제 | [NR-13](#nr-13) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |

### 머리말·각주·필드·책갈피

실행 작업 9개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [A018](<features/10-headers-notes-fields.md#a018>) 본문 점 책갈피 추가 | [NR-14](#nr-14) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A019](<features/10-headers-notes-fields.md#a019>) 본문 책갈피 이름 변경 | [NR-14](#nr-14) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A020](<features/10-headers-notes-fields.md#a020>) 본문 책갈피 삭제 | [NR-14](#nr-14) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A021](<features/10-headers-notes-fields.md#a021>) 단순 머리말/꼬리말 정의 생성 | [NR-14](#nr-14) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [Windows 구역 직속 선언 생성과 편집](evidence/native-rust/nr-14-header-footer.md) |
| [A022](<features/10-headers-notes-fields.md#a022>) 단순 머리말/꼬리말 삭제 | [NR-14](#nr-14) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A023](<features/10-headers-notes-fields.md#a023>) 머리말/꼬리말 문단 서식 | [NR-14](#nr-14) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A024](<features/10-headers-notes-fields.md#a024>) 머리말/꼬리말 글자 서식 | [NR-14](#nr-14) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [A025](<features/10-headers-notes-fields.md#a025>) 머리말/꼬리말 내용 변경 | [NR-14](#nr-14) | ◐ 진행 | ◐ 부분 | ☐ 미연결 | [현재 구역 머리말·꼬리말 Windows 편집](evidence/native-rust/nr-14-header-footer.md) |
| [G100](<features/10-headers-notes-fields.md#g100>) 새 각주의 고정 스타일 인덱스 참조 오류 수정 | [NR-14](#nr-14) | ☐ 계획 | ☐ 미검증 | — | — |

### 그림·도형·글상자·수식·개체

실행 작업 1개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G022](<features/11-objects.md#g022>) 선택 개체 속성 키 경로 | [NR-15](#nr-15) · [NR-16](#nr-16) | ☐ 계획 | ☐ 미검증 | — | — |

### 화면·메뉴·작업 창·단축키

실행 작업 11개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G012](<features/12-ui-and-shortcuts.md#g012>) 앱과 편집기의 중복 메뉴 통합 | [NR-16](#nr-16) | ◐ 진행 | ◐ 부분 | — | [Windows 네이티브 메뉴·새 문서](evidence/native-rust/nr-16-window-menu.md) |
| [G013](<features/12-ui-and-shortcuts.md#g013>) 채팅·문서 사이 가변 너비 | [NR-16](#nr-16) | ☐ 계획 | ☐ 미검증 | — | — |
| [G014](<features/12-ui-and-shortcuts.md#g014>) 채팅 목록·폴더 트리 사이 가변 높이 | [NR-16](#nr-16) | ☐ 계획 | ☐ 미검증 | — | — |
| [G015](<features/12-ui-and-shortcuts.md#g015>) 문서 집중 보기·패널 복원 | [NR-16](#nr-16) | ☐ 계획 | ☐ 미검증 | — | — |
| [G016](<features/12-ui-and-shortcuts.md#g016>) 문서 탭 순환과 활성 탭 소유 | [NR-16](#nr-16) | ☑ 완료 | ☑ 완료 | — | [Windows 문서 탭과 독립 상태](../apps/editor-native/.dosa/document_tabs.md) |
| [G017](<features/12-ui-and-shortcuts.md#g017>) 채팅 Enter 전송·Shift+Enter 줄바꿈 | [NR-16](#nr-16) | ☐ 계획 | ☐ 미검증 | — | — |
| [G018](<features/12-ui-and-shortcuts.md#g018>) 미지원 기능의 성공 표시 차단 | [NR-16](#nr-16) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [N019](<features/12-ui-and-shortcuts.md#n019>) 한글의 모든 리본·빠른 메뉴·문맥 메뉴 비교 | [NR-16](#nr-16) | ☐ 계획 | ☐ 미검증 | — | — |
| [N020](<features/12-ui-and-shortcuts.md#n020>) 한글 대화상자 활성화 오류 재현·해결 | [NR-16](#nr-16) | ☐ 계획 | ☐ 미검증 | — | — |
| [N021](<features/12-ui-and-shortcuts.md#n021>) 본문/표/특수 영역 전체 단축키 매트릭스 | [NR-16](#nr-16) | ◐ 진행 | ◐ 부분 | — | [Windows 선택·클립보드·두벌식](evidence/native-rust/nr-04-selection-clipboard-windows.md) |
| [N023](<features/12-ui-and-shortcuts.md#n023>) 큰 DPI·배율·좁은 화면 전체 환경 | [NR-16](#nr-16) | ◐ 진행 | ◐ 부분 | — | [화면 캐럿과 TSF 좌표](evidence/native-rust/nr-04-tsf-caret-window.md) |

### 상태 저장·환경·선택 복원

실행 작업 21개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G035](<features/13-state-and-preferences.md#g035>) 문서 bytes·dirty의 미저장 workspace 복원 | [NR-17](#nr-17) · [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | ☐ 미연결 | — |
| [G025](<features/13-state-and-preferences.md#g025>) 숫자 배율·쪽/폭 맞춤 복원 | [NR-18](#nr-18) | ◐ 진행 | ◐ 부분 | — | [Windows 시작 보기 저장·재열기](../apps/editor-native/.dosa/view_preferences.md) |
| [G026](<features/13-state-and-preferences.md#g026>) 활성 문서 스크롤 복원 | [NR-18](#nr-18) | ☑ 완료 | ☑ 완료 | — | [Windows 문서별 스크롤 복원](evidence/native-rust/nr-18-document-view-state.md) |
| [G027](<features/13-state-and-preferences.md#g027>) 본문 커서·역방향 선택 복원 | [NR-18](#nr-18) | ☑ 완료 | ☑ 완료 | — | [Windows 본문 역방향 선택 복원](evidence/native-rust/nr-18-document-view-state.md) |
| [G028](<features/13-state-and-preferences.md#g028>) 표 셀 커서·F5 셀 블록 복원 | [NR-18](#nr-18) | ☑ 완료 | ☑ 완료 | — | [Windows 셀 캐럿과 F5 복원](evidence/native-rust/nr-18-cell-view-state.md) · [이모지 뒤 캐럿 독립 재검증](evidence/native-rust/nr-26-caret-agent-find-recheck.md) |
| [G029](<features/13-state-and-preferences.md#g029>) 중첩 셀 경로의 선택 복원 | [NR-18](#nr-18) | ☑ 완료 | ☑ 완료 | — | [Windows 중첩 셀 복원](evidence/native-rust/nr-18-cell-view-state.md) · [이모지 뒤 캐럿 독립 재검증](evidence/native-rust/nr-26-caret-agent-find-recheck.md) |
| [G030](<features/13-state-and-preferences.md#g030>) 본문 그림 선택 복원 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [G031](<features/13-state-and-preferences.md#g031>) 머리말/꼬리말 선택·본문 복귀 위치 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [G032](<features/13-state-and-preferences.md#g032>) 본문 각주 선택 복원 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [G033](<features/13-state-and-preferences.md#g033>) 용지·글꼴 기본값은 새 문서에만 적용 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [G034](<features/13-state-and-preferences.md#g034>) 환경 백업 JSON과 버전/손상 보호 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [G091](<features/13-state-and-preferences.md#g091>) Rectangle 글상자 커서·선택·미저장 재시작 복원 | [NR-18](#nr-18) · [NR-17](#nr-17) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G099](<features/13-state-and-preferences.md#g099>) 머리말·본문 각주의 소유·서식 지문과 재시작 복원 | [NR-18](#nr-18) · [NR-17](#nr-17) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G111](<features/13-state-and-preferences.md#g111>) 리본·스타일 창 환경과 중첩 보기 복원 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [G112](<features/13-state-and-preferences.md#g112>) 최근 글꼴 목록과 표시 옵션 저장 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [G116](<features/13-state-and-preferences.md#g116>) 대표 글꼴 설정 실패·동시 변경 보존 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [N014](<features/13-state-and-preferences.md#n014>) 글상자 내부 커서·선택 복원 | [NR-18](#nr-18) · [NR-17](#nr-17) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [N015](<features/13-state-and-preferences.md#n015>) 다중 개체·그룹 선택 복원 | [NR-18](#nr-18) · [NR-17](#nr-17) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [N016](<features/13-state-and-preferences.md#n016>) 미주·나머지 특수 영역 선택 복원 | [NR-18](#nr-18) · [NR-17](#nr-17) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [N017](<features/13-state-and-preferences.md#n017>) 전체 환경의 한글 기본값·저장 수명 실측 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [N018](<features/13-state-and-preferences.md#n018>) undo/redo 이력의 재실행 지속 정책 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |

### 보안·개인정보·검토·메모

실행 작업 1개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G128](<features/14-security-and-review.md#g128>) 본문 점 메모 조회·수정·삭제 | [NR-14](#nr-14) · [NR-24](#nr-24) | ☐ 계획 | ☐ 미검증 | — | — |

### 출력·변환·교정·외부 도구

실행 작업 3개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G124](<features/15-output-and-tools.md#g124>) 행정 문서 글꼴과 표 읽기 검사 | [NR-19](#nr-19) | ◐ 진행 | ◐ 부분 | — | [CLI 글꼴·표 검사](evidence/native-rust/nr-19-table-audit-dialog.md) · [중첩·병합 셀 CLI 검사](evidence/native-rust/nr-19-table-cell-projection.md) |
| [G127](<features/15-output-and-tools.md#g127>) 2쪽·4쪽 모아찍기 | [NR-19](#nr-19) | ◐ 진행 | ◐ 부분 | — | [Windows 1·2·4쪽 모아보기](../apps/editor-native/.dosa/print_preview.md) · [Windows 모아 인쇄·홀짝·역순](../apps/editor-native/.dosa/print_dialog.md) |
| [G130](<features/15-output-and-tools.md#g130>) CLI·MCP에서 본문 수정 사본 저장 | [NR-19](#nr-19) | ◐ 진행 | ◐ 부분 | — | [CLI 명시 승인 편집 사본](../apps/editor-native/.dosa/bin/jueony-doc.md) · [Windows 확인을 거치는 MCP stdio](evidence/native-rust/nr-19-mcp-approved-copy-contract.md) |

### 모듈·실행 기반·배포·최종 검수

실행 작업 25개

| 기존 항목 | 작업 | 구현 | 검증 | Agent | 근거 |
| --- | --- | --- | --- | --- | --- |
| [G001](<features/16-architecture-and-validation.md#g001>) rhwp 고정 소스·Rust/WASM 검수 빌드 | [NR-01](#nr-01) · [NR-25](#nr-25) · [NR-26](#nr-26) | ☑ 완료 | ☑ 완료 | — | [Windows 래퍼 7개 검사](evidence/native-rust/nr-01-wrapper-windows.md) |
| [G004](<features/16-architecture-and-validation.md#g004>) 앱/엔진 소스와 검수 자산 해시 대조 | [NR-01](#nr-01) · [NR-25](#nr-25) · [NR-26](#nr-26) | ◐ 진행 | ◐ 부분 | — | [Windows 래퍼 7개 검사](evidence/native-rust/nr-01-wrapper-windows.md) |
| [R00](<features/16-architecture-and-validation.md#r00>) 현재 동작과 데이터 기준 고정 | [NR-01](#nr-01) · [NR-09](#nr-09) · [NR-26](#nr-26) | ◐ 진행 | ◐ 부분 | — | [Windows 래퍼 7개 검사](evidence/native-rust/nr-01-wrapper-windows.md) |
| [R02](<features/16-architecture-and-validation.md#r02>) 모듈 경계와 계약 검사 기반 | [NR-01](#nr-01) · [NR-26](#nr-26) | ◐ 진행 | ◐ 부분 | — | [Windows 래퍼 7개 검사](evidence/native-rust/nr-01-wrapper-windows.md) |
| [R13](<features/16-architecture-and-validation.md#r13>) iframe와 빌드 패치 의존을 adapter로 격리 | [NR-01](#nr-01) · [NR-16](#nr-16) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [G003](<features/16-architecture-and-validation.md#g003>) Windows 독립 검수 실행기·포트 분리 | [NR-02](#nr-02) · [NR-25](#nr-25) | ☐ 계획 | ☐ 미검증 | — | — |
| [R03](<features/16-architecture-and-validation.md#r03>) Composition Root와 호환 진입점 준비 | [NR-02](#nr-02) · [NR-06](#nr-06) · [NR-25](#nr-25) | ◐ 진행 | ◐ 부분 | — | [Windows 편집기·저장 검사](evidence/native-rust/nr-02-nr-06-editor-windows.md) |
| [R01](<features/16-architecture-and-validation.md#r01>) 모듈별 공개 계약과 상태 소유권 고정 | [NR-03](#nr-03) · [NR-26](#nr-26) | ◐ 진행 | ◐ 부분 | — | [Windows 편집기·저장 검사](evidence/native-rust/nr-02-nr-06-editor-windows.md) |
| [R04](<features/16-architecture-and-validation.md#r04>) Document facade와 rhwp adapter 분리 | [NR-03](#nr-03) · [NR-01](#nr-01) · [NR-26](#nr-26) | ◐ 진행 | ◐ 부분 | — | [Windows 편집기·저장 검사](evidence/native-rust/nr-02-nr-06-editor-windows.md) |
| [N042](<features/16-architecture-and-validation.md#n042>) 한글·Jueony 인쇄/PDF 조판 비교 | [NR-07](#nr-07) · [NR-08](#nr-08) · [NR-19](#nr-19) | ◐ 진행 | ◐ 부분 | — | [HWP/HWPX PDF 치수·텍스트 독립 검수](evidence/native-rust/nr-07-cli-pdf-poppler.md) |
| [R12](<features/16-architecture-and-validation.md#r12>) Session과 UI controller로 shell 해체 | [NR-16](#nr-16) | ☐ 계획 | ☐ 미검증 | — | — |
| [N043](<features/16-architecture-and-validation.md#n043>) 실제 Windows 파일 picker·권한·외부 수정 | [NR-17](#nr-17) · [NR-06](#nr-06) · [NR-26](#nr-26) | ◐ 진행 | ◐ 부분 | — | [Windows 파일 선택·재실행 검증](evidence/native-rust/nr-06-file-dialog-windows.md) |
| [N044](<features/16-architecture-and-validation.md#n044>) 비정상 종료·저장 실패·복구 통합 | [NR-17](#nr-17) · [NR-06](#nr-06) · [NR-26](#nr-26) | ☐ 계획 | ☐ 미검증 | — | — |
| [R05](<features/16-architecture-and-validation.md#r05>) 파일 저장과 복구 유스케이스 분리 | [NR-17](#nr-17) | ◐ 진행 | ◐ 부분 | — | [Windows 편집기·저장 검사](evidence/native-rust/nr-02-nr-06-editor-windows.md) |
| [R06](<features/16-architecture-and-validation.md#r06>) 업무와 채팅 모델 및 저장 Port 분리 | [NR-18](#nr-18) | ☐ 계획 | ☐ 미검증 | — | — |
| [R08](<features/16-architecture-and-validation.md#r08>) 환경과 보기 상태 모듈 분리 | [NR-18](#nr-18) | ◐ 진행 | ◐ 부분 | — | [Windows 시작 보기 저장·재열기](../apps/editor-native/.dosa/view_preferences.md) |
| [R14](<features/16-architecture-and-validation.md#r14>) 기존 상태와 자격증명 호환 최종 검수 | [NR-18](#nr-18) · [NR-20](#nr-20) · [NR-25](#nr-25) | ☐ 계획 | ☐ 미검증 | — | — |
| [R09](<features/16-architecture-and-validation.md#r09>) 모델 연결과 제공자 adapter 경계 분리 | [NR-20](#nr-20) | ◐ 진행 | ◐ 부분 | — | [채팅별 모델 저장 및 전송 재확인](evidence/native-rust/nr-20-chat-model-settings.md) · [Windows 채팅 모델과 도구 승인](evidence/native-rust/nr-20-nr-21-win32-integration.md) |
| [R10](<features/16-architecture-and-validation.md#r10>) Agent 실행과 context 조립 분리 | [NR-21](#nr-21) | ☐ 계획 | ☐ 미검증 | — | — |
| [R07](<features/16-architecture-and-validation.md#r07>) 자료와 검색 경계 분리 | [NR-22](#nr-22) | ☐ 계획 | ☐ 미검증 | — | — |
| [R11](<features/16-architecture-and-validation.md#r11>) 매크로와 업무 템플릿 경계 분리 | [NR-23](#nr-23) | ☐ 계획 | ☐ 미검증 | — | — |
| [G002](<features/16-architecture-and-validation.md#g002>) 제3자 고지와 실행 묶음 고지 포함 | [NR-25](#nr-25) | ☐ 계획 | ☐ 미검증 | — | — |
| [N045](<features/16-architecture-and-validation.md#n045>) 기관 배포용 완전 오프라인 자산/허용 서버 정책 | [NR-25](#nr-25) · [NR-20](#nr-20) · [NR-24](#nr-24) | ☐ 계획 | ☐ 미검증 | — | — |
| [N041](<features/16-architecture-and-validation.md#n041>) 독립 한글에서 복합 코퍼스 일괄 검수 | [NR-26](#nr-26) · [NR-08](#nr-08) · [NR-12](#nr-12) · [NR-13](#nr-13) · [NR-17](#nr-17) | ◐ 진행 | ☐ 미검증 | — | [두 쪽 새 문서·PDF 비교 입력](evidence/native-rust/nr-08-authoring-case.md) |
| [R15](<features/16-architecture-and-validation.md#r15>) 통합 회귀와 모듈별 변경 영향 검증 | [NR-26](#nr-26) · [NR-09](#nr-09) | ☐ 계획 | ☐ 미검증 | — | — |

## 상태 갱신

26개 작업의 상태는 [작업 상태 CSV](native-rust-work-status.csv)에서 갱신한다. 기능별 상태와 근거는 [이관표 CSV](native-rust-migration.csv)에서 갱신한다. 다음 착수 가능 표시는 선행 작업의 상태를 기준으로 계산한다.

```text
python scripts/render_native_rust_progress.py
python scripts/render_native_rust_progress.py --check
```
