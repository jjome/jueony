# Windows 편집기 메뉴

이 문서는 [Win32 메뉴 어댑터](../src/document_menu.rs)에 대응한다. 파일, 편집, 보기와 AI 메뉴를 현재 창의 명령으로 연결한다.

## 자기 계약과 사용 계약

- 메뉴마다 고유 식별자를 배정한다. 창이 메뉴에서 받은 `WM_COMMAND`만 해석하고, 컨트롤 알림이나 알 수 없는 ID는 다른 경로에서 처리한다. [Windows 메뉴 명령](https://learn.microsoft.com/en-us/windows/win32/menurc/wm-command)
- 메뉴 명령은 기존 단축키와 같은 파일·선택·문서 편집·확인 함수를 호출한다. 접근 가능한 기본 Win32 메뉴와 키보드 접근 문자를 사용한다.
- 메뉴 설치까지는 생성자가 핸들을 정리한다. 설치가 성공하면 메뉴와 하위 메뉴의 수명은 창에 따른다. [SetMenu](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setmenu) · [DestroyMenu](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-destroymenu)

## 로컬 IPR

1. 메뉴 항목에 이름, 식별자와 현재 단축키를 붙인다.
2. 준비한 메뉴를 창에 연결하고, 명령 메시지의 출처와 ID를 확인한다.
3. 창이 현재 입력·대화상자·문서 상태에 따라 동일한 명령을 실행한다.

파일의 최근 문서 하위 메뉴를 열면 현재 프로필의 최신 경로를 표시한다. 항목의 ID는 표시 시점에 캡처한 경로를 사용한다. 다른 창에서 최근 순서를 바꿔도 사용자가 보았던 항목을 연다. [Windows 하위 메뉴 초기화](https://learn.microsoft.com/en-us/windows/win32/menurc/wm-initmenupopup)

### N013 및 N031의 메뉴 ID

[MenuCommand 선언](../src/document_menu.rs#L105)에서 사용자 스타일 번호 배정은 `UserStyleShortcuts = 1637`을 사용한다. [선택 읽기](../src/document_menu.rs#L187)는 `ReadSelection = 1700`을 사용한다. ID를 추가할 때는 고정 명령과 [동적 최근 문서 범위](../src/document_menu.rs#L206)를 함께 확인하고 [Win32 ID 회귀](../src/document_menu.rs#L524)의 실제 메뉴 및 명령 매핑을 갱신한다. [Window 디스패치](../src/window.rs#L817)는 선택 읽기와 스타일 설정을 각각 해당 핸들러로 전달한다. [N013 검증](../../../docs/evidence/native-rust/n013-win32-user-style-shortcut-session.md) · [N031 검증](../../../docs/evidence/native-rust/nr-21-n031-selection-command.md)

### 로컬 IPR · N031 승인 읽기

[선택 읽기 창](../src/window_selection_read.rs#L8)은 파일 모달 또는 IME 조합 중에는 시작하지 않는다. [SelectionReadReview](../src/selection_read.rs#L14)는 한 본문 문단의 유효 UTF-8 범위와 1~4,000자를 확인해 로컬 확인에 쓴다. `respond(self, …)`가 만든 승인은 [read(self, …)](../src/selection_read.rs#L40)에서 한 번 소비되며 인스턴스, 현재 버전과 선택을 재확인한다. 취소 또는 바뀐 대상에서는 결과를 내지 않는다. 파일·Undo·네트워크 쓰기 경로와 연결되지 않는다. [읽기 포트 검증](../../../docs/evidence/native-rust/nr-21-n031-selection-read-port.md)

### A043·A049 정규 OpenAI 메뉴와 검증 범위

[명령 선언](../src/document_menu.rs#L189)과 [Win32 메뉴 ID 검증 목록](../src/document_menu.rs#L532)은 A043 줄 번호 제안 1639, A049 다음 표 붙이기 제안 1798, 수동 줄 번호 1566, 선택 읽기 1700, 사용자 스타일 번호 배정 1637을 확인한다. [창 디스패치](../src/window.rs#L893)는 두 OpenAI 명령을 공용 모델 요청에 연결하고, 적용은 별도의 [Agent 승인 계약](agent_review.md)을 따른다.

ff477bdc 기준의 일반 검수는 선택 읽기·스타일의 소스 매핑과 패키지 PE에 한정했다. 같은 기준에 A043을 추가한 제품 소스 1bbdbbd3에서는 일반 오프라인 릴리스 빌드와 실제 HWND의 1639·1566·1700·1637 등록을 확인했다. 해당 실행의 로컬 근거는 작업트리의 build/rhwp-wrap/a043-release/audit-release.ps1 및 release-final.log다. A043과 A049를 합친 dd2b6e79 기준의 검증 소스 67fe7ec9에서는 고정 엔진 14adbbf83c779371과 255개 패치로 합성 격리 Win32 표적 7개가 통과했다. 해당 검증은 두 기능의 실제 메뉴, 엄격한 슬롯, N045, 전송·편집 승인, 재열기·Undo와 메뉴 ID를 포함한다. dd2b6e79 및 문서 기준 87e666c8에서는 일반 릴리스를 다시 빌드하지 않았다. [ff477bdc 일반 검수](../../../docs/evidence/native-rust/native-validation-ff477bdc.md) · [합류 표적 목록과 재현 명령](../../../docs/evidence/native-rust/nr-21-a043-dd2b6e79-integration.md)

### N019·N021 한글 명령 대응과 빠른 메뉴

[한글 명령 대응표](../src/hangul_command_map.rs)는 한글 2024 명령 B001~B182마다 네이티브 메뉴 명령, 키 경로, 실행 조건(`Activation`)과 대응 범위를 둔다. 표에 적은 명령은 메뉴 줄에 설치된 것만 쓴다. [빠른 메뉴](../src/window_quick_menu.rs)는 수식·그림·글상자·한 셀 크기 메뉴가 받지 않은 `WM_CONTEXTMENU`를 받아 본문·표 셀·셀 블록·읽기 선택별 항목을 연다. 항목 상태는 편집 메뉴의 판정과 대응표의 실행 조건을 함께 쓰고, 고른 명령은 탭·개정·문맥이 그대로일 때만 `menu_command`로 보낸다. 키로만 실행하던 기능은 2160~2185 명령으로 편집·보기 메뉴에 둔다. [단축키 라우터](../src/window_hangul_shortcuts.rs)는 메시지 루프 맨 앞에서 한글 단축키와 연속키를 같은 메뉴 명령으로 보내고, 영역별 동작은 [단축키 매트릭스](../src/shortcut_matrix.rs)와 같다. [구현 기록](../../../docs/evidence/native-rust/impl-nr16-commands-20261201.md)

### R05 원본에 암호 걸기

파일 메뉴의 "원본에 암호 걸기…"는 `ProtectOriginal = 1854`를 쓴다. 암호 사본(1851) 바로 아래에 두고, [Win32 ID 회귀](../src/document_menu.rs)의 확인 목록에 넣었다. 구역 선택 보기에서도 암호 사본처럼 선택을 풀고 실행한다. 흐름은 [원본에 암호 걸기 창 명령](window_protected_original.md)에 있다.

파일 메뉴의 "중단된 암호 전환 기록 정리…"는 `ResolveInterruptedConversions = 1855`를 쓴다. 자동 복구 저장 설정 아래에 두고 같은 확인 목록에 넣었다. [중단된 암호 전환 기록 정리](window_interrupted_conversions.md)
