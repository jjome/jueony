# Windows 문서 탭 스트립

## 자기 계약과 사용 계약

`DocumentTabs::attach`는 같은 프로세스와 UI 스레드의 소유 창에 한 줄 Win32 탭 컨트롤을 준비한다. 호출자가 문서별로 부여한 `DocumentTabId`는 0이 아닌 64비트 값이다. 탭은 ID로 선택하며 읽기 전용 이름은 표시용이다. 이름은 한글과 보조 평면 문자를 포함해 최대 UTF-16 코드 단위 260개까지 허용한다. 최대 128개 항목을 관리한다. 같은 이름의 여러 문서에는 서로 다른 ID를 준다. [구현](../src/document_tabs.rs) · [Windows 탭 컨트롤](https://learn.microsoft.com/en-us/windows/win32/controls/tab-controls)

| 요청 | 결과 |
| --- | --- |
| `replace(tabs, selected)` | 숨긴 자식에 새 목록과 확정 탭을 설정하고 전체 항목을 대조한 뒤 게시한다. 새 목록은 별도의 HWND와 세대별 컨트롤 ID를 사용한다. 목록이 같으면 같은 자식을 유지하고 선택을 적용한다. |
| `select(selected)` | 현재 목록에서 확정할 ID를 찾아 Windows 표시를 맞춘다. 프로그램이 선택을 적용할 때 사용자 선택 알림은 발생하지 않는다. |
| `resize(width_px, dpi)` · `height_px()` | 창 상단을 기준으로 글꼴과 픽셀 크기를 맞추고 예약할 높이를 전달한다. 항목이나 너비가 없으면 높이는 0이다. |
| `selection_request(hwnd, wparam, lparam)` | 부모가 받는 동기 `WM_NOTIFY`에서 컨트롤의 현재 HWND와 세대별 ID를 확인한다. 선택 의도를 안정 ID로 변환하고 확정 탭을 다시 표시한다. |

창은 TSF 조합과 편집을 정리한 뒤 이동을 승인한다. `select`로 Windows 선택을 확정하고 활성 문서 상태를 교체한다. 실패하거나 이동이 차단되면 기존 확정 탭이 표시된다. 탭 컨트롤의 요청 데이터를 즉시 복사하며 `WM_NOTIFY`의 포인터는 메시지 처리 중에만 유효하다. [Windows WM_NOTIFY](https://learn.microsoft.com/en-us/windows/win32/controls/wm-notify) · [Windows 프로그램 선택](https://learn.microsoft.com/en-us/windows/win32/controls/tcm-setcursel)

스크롤할 수 있는 Windows 단일 행 스타일과 클릭 시 포커스를 보존하는 탭 스타일을 사용한다. 탭 너비와 높이는 픽셀 단위이며, DPI는 글자 크기를 계산하고 윈도우가 돌려준 탭 여백에 적용한다. 부모 HWND와 기본 UI Automation 제공자는 Windows가 관리한다. [Windows 탭 스타일](https://learn.microsoft.com/en-us/windows/win32/controls/tab-control-styles) · [Windows 탭 여백](https://learn.microsoft.com/en-us/windows/win32/controls/tcm-adjustrect)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 현재 목록을 정확히 게시한다 | ID·이름·선택을 먼저 검사한다. 새 자식에 담긴 모든 행의 UTF-16 이름과 행 번호를 대조한다. | `checked_rows`, `check_native_rows`, `DocumentTabs::replace` |
| 다른 창의 알림을 걸러낸다 | 부모·자식·세대별 ID·선택 알림을 확인한다. 과거 HWND와 컨트롤 ID는 선택을 만들지 않는다. | `DocumentTabs::selection_request`, `NativeControl` |
| 사용자가 확인한 선택만 표시한다 | 알림에서 본 행을 읽고 기존 확정 행을 복원한다. 호출자가 승인한 ID를 선택한다. | `selection_request`, `select` |
| 크기와 종료 수명을 맞춘다 | DPI에 맞춘 Windows 글꼴로 탭 높이를 계산한다. 자식 파괴에서 실제 핸들을 무효화한다. | `position_control`, `TabFont`, `control_proc` |

## NR-16 G016 창 통합

파일 메뉴에서 새 탭을 만들거나 다른 파일을 새 탭에 열 수 있다. Ctrl+T는 빈 탭을 만들고 Ctrl+W는 현재 탭을 닫는다. 마지막 탭을 닫으면 빈 문서를 표시한다. Ctrl+Tab과 Ctrl+Shift+Tab은 양방향으로 순환한다. 저장되지 않은 탭에서 닫기를 취소하면 문서와 탭 선택을 유지한다. 창을 닫을 때는 비활성 탭의 미저장 변경도 확인한다.

탭은 파일 연결, 문서와 Undo 기록, 쪽과 선택, 배율과 스크롤, 자동 복구 발행 상태를 보유한다. 백그라운드 탭도 자동 복구를 발행한다. 전환할 때 기존 쪽의 UIA 텍스트와 TSF 좌표를 지우고, 새 탭의 TSF 텍스트와 선택을 동기화한다. 다음 프레임에서 활성 쪽의 UIA 텍스트와 TSF 좌표를 게시한다. 본문 렌더링, 포인터 변환, 배율 계산과 TSF 뷰포트에는 같은 Win32 탭 높이를 적용한다.

격리 데스크톱 통합 테스트는 실제 탭 HWND에 클릭 메시지를 보내고, 창 메시지 경로로 단축키와 메뉴를 실행한다. 격리된 임시 파일·복구 프로필에서 교차 탭 Undo, 저장 파일과 초안의 독립성, 닫기 확인 취소, Win32 편집 컨트롤의 UIA 값과 TSF 텍스트·선택·좌표를 검사한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests native_document_tabs_isolate_document_state -- --nocapture --test-threads=1
```

2026-11-24 Windows GNU, Rust 1.93.1에서 검증했다. 준비 엔진은 `1a76570e833917d15817415a53c09ad61ab3203f`와 패치 253개로 구성된 `1bf746d86ab660f6`이다. 로컬 캐시 라이브러리의 입력 33개를 개행을 정규화한 뒤 배정 worktree와 대조했다. 앱과 테스트 실행 파일을 이 캐시에 연결해 빌드했고, 격리 데스크톱 통합 테스트 1개와 앱 회귀 테스트 130개가 통과했다. 회귀 검사에서 상호작용 데스크톱 등의 조건을 요구하는 테스트 16개가 제외됐다.

재현 스크립트와 로그는 배정 worktree의 `build/rhwp-wrap`에 있다. `tabs-cached-rustc.ps1 -Production`은 앱을 빌드한다. 인수 없이 실행하면 테스트 실행 파일을 빌드한다. `tabs-cached-tests.exe --test-threads=1`은 회귀를 검사한다. `tabs-cache-source-check.log`, `tabs-cached-production.log`, `tabs-cached-isolated-elevated.log`, `tabs-cached-regression.log`에 결과를 남겼다. 기본 샌드박스에서 `CreateDesktopW`가 액세스 거부를 반환해 해당 테스트만 별도 권한으로 실행했다.
