# Windows 표 만들기

## 자기 계약과 사용 계약

`insert_table_dimensions`는 현재 편집기 스레드의 소유 창에서 모달을 연다. 초기값은 2줄·2칸이다. 만들기 또는 Enter는 유효한 `TableDimensions`를 반환한다. 취소, Esc, 창 닫기는 빈 결과를 반환한다. 호출 창은 결과를 받으면 문서 버전과 삽입 위치를 다시 확인한다. [대화상자 코드](../src/insert_table_dialog.rs) · [표 명령 계약](jueony.md)

줄 수와 칸 수는 각각 1~256의 정수로 받고 한 번에 4,096칸까지 허용한다. 칸 수 제한은 기존 수동 표 만들기 계약과 같으며, 동기식 엔진 호출의 할당 규모를 제한한다. 입력이나 범위가 잘못되면 모달 안에 원인을 표시하고 수정할 입력란으로 이동한다. [기존 수동 표 경계](../../editor/src/adapters/rhwp/table-create-b067.ts) · [Windows 모달 API](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-dialogboxindirectparamw)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 사용할 표 크기를 정확히 구한다 | 줄·칸 입력을 짧은 UTF-16 입력으로 읽는다. 양 축의 정수 범위와 모든 칸의 수를 확인한다. | `read_axis`, `parse_axis`, `dimensions` |
| 입력 오류에서 수정할 수 있게 한다 | 오류 문구를 표시한 뒤 수정할 입력란의 기존 값을 선택한다. | `accept` |
| 올바른 창에 모달을 연다 | HWND의 프로세스와 스레드를 검증한다. 만들기와 취소를 구분해서 호출 창에 전달한다. | `insert_table_dimensions`, `dialog_proc` |

Windows 모달 검증은 화면으로 전환하지 않는 별도 데스크톱의 소유 창에서 실행한다. 기본값, 잘못된 줄 수, 초과한 총 칸 수, 수정 후 Enter, Esc·취소·닫기, 소유 창의 비활성화와 복귀를 확인한다. [Windows 테스트 데스크톱 API](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-createdesktopw)

**편집 → 표 만들기**에서 현재 본문에 표를 만든다. 생성 후 실제 조판이 반환한 첫 셀에서 입력을 시작한다. 앱에서 2×3 표, 첫 셀 한글 입력, HWP와 HWPX 재열기, 입력과 구조의 차례별 Undo를 확인했다. 편집기 107개가 통과한 `build/rhwp-wrap/test-editor-table-create-workflow.log` SHA-256은 `9ad597416dfcf1b15bee3979b6d807cd32b3c4d355747c0af73d13e00674ac6d`다. 격리 데스크톱에서 별도 실행한 Win32 모달 검사 `build/rhwp-wrap/test-insert-table-dialog-desktop.log` SHA-256은 `1c31dca4d5163edae33a98895057ce24ecbc4eae78f719e824066a42472a92d8`다.

별도 비활성 Windows 데스크톱을 만드는 검사는 `--features native-isolated-desktop-tests`와 테스트 실행 옵션 `--ignored`로 선택한다. 일반 Windows 회귀에서는 이 데스크톱 생성 권한을 요구하지 않는다.
