# 30차 Windows 네이티브 검증 기록

2026년 12월 3일 02:54~02:57(한국 시각), 후보 `a2b8b7799b8a85ae434d96ebe6a0e32f24f7e13c`의 선별 Cargo 시험 **28건**과 같은 실행 파일의 **N024 메뉴 시험 1건**이 통과했다. 이 배치의 마지막 전용 클립보드 시험은 일반 권한에서 실패해 종료 코드가 101이었다. 03:51에 같은 실행 파일로 관리자 검증을 별도로 실행해 통과했다.

## R12와 PNG 선택기

- **R12.** 28차 실행 파일에는 실행 시점의 UI 소스를 읽는 경계 검사가 들어 있다. 이 검사가 읽은 29차 코드에서는 Google 계정 연결을 해제할 때 창 모듈이 `GoogleAccountStore::open`을 직접 호출했다. `926c9ca50`에서 저장소 열기, 승인한 슬롯 재확인, 철회와 삭제를 `credential_session::revoke_reviewed_google_connection`으로 옮겼다. `8c0fbfdf6`은 모델·자격증명 변경 시 R12도 실행하도록 `change-impact-map.json`을 갱신했다.
- **선별 실행.** Cargo 한 번으로 라이브러리 21건과 편집기 7건이 통과했다. 두 타깃에서 각각 7건과 2건이 무시됐다. 편집기 로그에 R12의 창·대화상자 경계 검사 통과가 기록됐다. 같은 편집기 실행 파일로 N024 Google 계정 메뉴 연결·취소·재시작·연결 해제도 1/1 통과했다.
- **PNG.** `a2b8b7799`부터 시험 전용 데스크톱에서 별도 프로세스로 실제 파일 선택기를 연다. 선별 실행에서 자식 PID `33840`의 취소·선택이 모두 확인됐고 종료 코드는 0이었다. 부모 시험도 통과했다.
- **전용 클립보드.** 일반 권한에서는 전용 윈도우 스테이션을 만드는 `CreateWindowStationW`가 접근 거부(`0x80070005`)를 반환해 클립보드 왕복에 도달하지 못했다. 관리자 실행은 종료 코드 0이었고 HWP와 HWPX 각각에서 본문과 표 셀 사이의 복사·붙여넣기, 부분 HTML 굵기의 저장·재열기와 실행 취소를 확인했다.

## 28차 종료 현상 비교

보존한 28차 편집기 시험 파일의 SHA-256은 `8e8f3241ba40eba8531649f0b1bb10c91a9e2aee9a823618931120dc540c0bb2`이다.

| 실행 | 관측 결과 |
| --- | --- |
| 원래 전체 실행 | 최상위 1,099건 통과, 실패 0건, 무시 378건을 출력한 **뒤** 프로세스가 `0xC0000409`로 종료됐다. 장애 기록은 `amdxx64.dll+0xDC38F5`를 가리켰다. |
| 보존 실행 파일로 전체 LLDB | 명시적 실패 행은 R12 한 건이었다. 이후 PNG 선택기 시험 중 `dui70.dll!DirectUI::Element::OnDestroy`에서 `0xC000041D`로 중단됐다. 마지막 1건 통과 요약은 앞선 R14 자식 시험의 결과이며, 부모의 최종 집계는 나오지 않았다. |
| 같은 파일로 PNG 한 건만 실행 | 일반 실행은 1/1 통과·종료 코드 0이었다. LLDB에서는 같은 선택기 한 건만으로 `dui70.dll!DirectUI::Element::OnDestroy`, `0xC000041D`가 재현됐다. |

PNG 선택기의 디버거 중단과 원래 1,099건 완료 후의 비정상 종료는 발생 시점·모듈·예외 코드가 다르다. 선택기 창을 동기적으로 닫는 동작이 원래 종료 오류의 원인인지는 확인되지 않았다. 기관 환경과 AI 검증은 [29차 검증 기록](integration-round29-20261203.md)에 있다.

## 30차 전체 편집기 실행

03:06~04:28(한국 시각)에 같은 30차 후보의 편집기 실행 파일을 일반 권한으로 실행했다. 최상위 시험 1,477건 중 **1,099건 통과, 실패 0건, 무시 378건**을 출력했다. R12 두 건과 전용 자식 프로세스로 실행한 PNG 선택·취소도 통과했다. 이후 **편집기 시험 프로세스가 04:28:21에 `0xC0000409`로 비정상 종료**했다. 이 전체 실행의 판정은 실패다.

Windows Application 이벤트 1000(기록 4237, 04:28:17.438)은 실행 파일의 전체 경로와 PID `27328`(`0x6AC0`)이 일치하며 `amdxx64.dll+0xDC38F5`, 예외 `0xC0000409`를 기록했다. 이벤트 1001(기록 4238, 04:28:21.448)은 같은 보고서 ID의 `BEX64`이며 P9는 `0x7`이다. 28차 일반 실행과 장애 위치·예외가 일치한다. 어떤 자원의 해제나 종료 순서가 이를 일으키는지는 확인되지 않았다.

전체 실행 파일 SHA-256은 `cd6ebdb100a202716c2b23019e9634cb64da8c290abedc66ad834d0e67064b34`다. 원본 영수증은 시험 집계와 프로세스 종료 코드를 기록한 뒤 Windows 이벤트의 빈 XML 필드 처리에서 오류가 났다. 이벤트 대조는 별도 기록에 보존했다.

04:30~04:31에 같은 실행 파일로 두 순서를 대조했다. 스타일 저장 대화상자만 실행했을 때는 1/1 통과 후 정상 종료했고, 관측 대상 모듈 중 `d3d11.dll`과 `dui70.dll`이 표본에 나타났다. WinRT PDF 시험에 이어 같은 대화상자를 실행했을 때도 2/2 통과 후 정상 종료했다. 두 번째 실행에서는 시작 163ms에 `amdxx64.dll`과 `amdihk64.dll`이 함께 관측됐다. 두 모듈이 로드된 이 순서만으로는 전체 실행의 종료 오류가 재현되지 않았다.

11월 28일 배포본에서는 HWP·HWPX 문서 창 4개가 다시 그리기에 응답하고 정상 종료했다. 30차 장애는 전체 편집기 시험 실행 파일에서 재현됐으며, 같은 예외가 30차 제품 GUI에서 발생하는지는 확인되지 않았다. [11월 28일 배포본 창 검증](nr-25-d9dd496e4-windows-kit.md)

## 원시 기록

첫 두 경로의 기준은 `verify` 작업트리이고 나머지는 중앙 관리 작업트리의 `build/central-local-review/runs/`이다.

| 기록 | 상대 경로 | SHA-256 |
| --- | --- | --- |
| 28차 전체 Cargo 원본 | `build/tests/round28/EditorFeatures.log` | `90e15c4c19aa19a2f58b40d1b5e8c2aaa3b97eec027db0e4bb6b33b8fcd026c5` |
| 28차 실행 파일·장애 위치 | `build/tests/round28/exit-diagnostics/source.json` | `7abba2c3ae374fcdadf66912c9d077f0982d33aff15b653e56b8f6ba27ce4171` |
| 28차 전체 LLDB | `round28-lldb-full-20261202-164702-750/receipt.json` | `88ca0d338e4caebd322bcb25f321c428917b28d4da07afeb2442d1cbf7feec2d` |
| 28차 PNG 일반 | `round28-picker-20261202-174910-248/receipt.json` | `11267798736cdecec7605670fb1a4f2cf0a82ded0bffb31403482ee7b1b6f6a3` |
| 28차 PNG LLDB | `round28-picker-lldb-focused-20261202-174931-817/receipt.json` | `98e8d7c88a8923c67dd59c8b000d43bcb41ab9eab4cfde197b48f062a2712da7` |
| 30차 선별·메뉴·비관리자 클립보드 | `round30-r12/receipt.json` | `b83d0df2cd1713b26658e8cca6ef9b416767685426ac72ea25a971c510de4602` |
| 30차 관리자 전용 클립보드 | `round30-private-clipboard-e2d633276a044a36a92ac57df9a784cf/result.json` | `72040c8480d2f7a459bb1f2fc920179f0f74ceaf0de11040f556f53e33c457cd` |
| 30차 전체 원본 영수증 | `round30-full-editor-20261202-180640-400/receipt.json` | `69f447f36f49fe16fa46f7df14585a2d108db10213e02524b2c45fca22d8c2fd` |
| 30차 전체 표준 출력 | `round30-full-editor-20261202-180640-400/full-editor.stdout.log` | `d96bc7180549b9be9171584bbd73f43ae0da4917b7f2987c2eb48c3f2c675a8e` |
| 30차 전체 표준 오류 | `round30-full-editor-20261202-180640-400/full-editor.stderr.log` | `f287cd38170837505f817783b159dc94d8c9d260a2b6814d8d061c1ab197bb56` |
| 30차 Windows 오류 이벤트 대조 | `round30-full-editor-20261202-180640-400/wer-correlation.json` | `3f3a3c11c65750c5ea927cf5e290b20655bc9240f31ae52062de9762518f8351` |
| 스타일 저장 대화상자 단독 | `round30-pre-png-shell-20261202-193007-121/receipt.json` | `5defa2b25589fba2a7eab625d134b7edb34841ea59b6a9c17f2c3f4fef65f071` |
| WinRT PDF 후 스타일 저장 대화상자 | `round30-pre-png-rasterthenshell-20261202-193048-796/receipt.json` | `b6bd58e9c3d205cd5d4f8a22a80dab86a1349f3d2f62b152511112580a4c3c03` |
