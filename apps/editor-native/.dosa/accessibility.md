# Windows 현재 쪽 텍스트 접근

## 자기 계약과 사용 계약

`PageAccessibility::attach`는 현재 프로세스와 UI 스레드가 소유한 HWND에 접근성 자식을 연결한다. 표준 Windows Edit가 UI Automation의 읽기 전용 `ValuePattern`을 제공한다. 부모는 표준 창·메뉴 프로바이더를 사용한다. 선행 Windows 레이블에서 자식 이름을 `현재 쪽 텍스트`로 얻는다. 두 자식은 표시 트리에 포함되며 문서 화면에 그리지 않는다. 명시적 포커스 요청이 읽기 자식에 도달하면 같은 UI 스레드의 이전 대상에 돌려준다. [구현](../src/accessibility.rs) · [Win32 Edit 접근성](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-supporteditcontroltype)

`publish`는 현재 쪽의 텍스트 런에서 복사한 요약을 채운다. 같은 기준선의 런을 이어 붙이고 다른 기준선은 가운데점으로 구분한다. 제어 문자는 공백으로 바꾸며 최대 UTF-16 4,096 코드 단위에서 문자 경계를 보존하고 생략 기호를 붙인다. 값이 같으면 같은 자식의 텍스트를 재설정하는 작업을 생략한다. 호출자는 공개할 쪽이 사라졌을 때 `publish(None)`으로 빈 값을 전달한다.

편집기 창은 Direct2D 그리기가 성공한 후 문서 버전과 쪽 번호가 바뀔 때 요약을 게시한다. 쪽을 그리지 못하거나 새 문서로 교체할 때 이전 텍스트를 지운다. 캐럿·스크롤만 바뀌면 쪽 요약을 다시 만들지 않는다. [Windows 창](window.md)

UI Automation의 자식과 그 값은 창 수명에 묶인다. 파괴된 창의 표준 값 조회는 이전 텍스트에 접근할 수 없고, 이전 연결에서 다시 게시하면 `UIA_E_ELEMENTNOTAVAILABLE`을 반환한다. 원래 문서와 편집 상태는 호출자가 보유한다. 이 단계의 단위는 현재 쪽의 문자열 요약이다. 문서 범위·선택·캐럿의 접근성은 별도 범위다. [표준 값 패턴](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-implementingvalue)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 현재 자기 창에 접근성 자식을 연결한다 | 창의 실제 프로세스와 스레드를 확인한다. Windows 읽기 전용 Edit와 이름 레이블을 만든다. | `verify_owner`, `PageAccessibility::attach` |
| 문서와 분리된 요약만 공개한다 | 보이는 쪽의 런을 순서대로 모으고 Unicode 경계에서 길이를 제한한다. 새 값만 현재 HWND에 게시한다. | `page_snapshot`, `PageAccessibility::publish` |
| 창의 수명을 넘겨 값을 노출하지 않는다 | 자식의 최종 파괴 메시지에서 핸들을 무효화하고, 연결이 사라지면 값을 다시 게시하지 않는다. | `child_proc`, `AccessibleChild::drop` |

## Windows 검증

실제 편집기 HWND에 별도 MTA 스레드의 UI Automation 클라이언트를 연결했다. 부모의 이름·창 컨트롤 타입과 HWND, 자식의 이름과 읽기 전용 속성, 검색·바꾸기 후 현재 쪽의 `바꾼📝`을 확인했다. 새 문서 명령에서 이전 게시 상태가 지워지고 창 그리기와 TSF 동작이 유지됐다. `build/rhwp-wrap/test-editor-accessibility-focus.log` SHA-256은 `2e5d7b91429bb4c283d2b717d9d68ff497067fc342443c89f619036cbdbe8bc5`다.

격리 Windows 테스트 5개는 ControlView 트리의 자식 탐색, 다른 쪽과 빈 값 전환, 명시적 포커스 요청 후 원래 HWND 복귀, UIA 쓰기 거절, 종료 후 이전 문자열이 사라지는 동작을 확인했다. `build/rhwp-wrap/test-uia-page-accessibility-windows.log` SHA-256은 `7d1fbab7a9d10cad7ab2133f9e8612b26ebecdc861035092054bd44fc3d495ab`다. Narrator의 음성 출력은 따로 검증해야 한다.
