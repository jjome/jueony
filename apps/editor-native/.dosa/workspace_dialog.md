# Windows 업무와 채팅 선택

## 자기 계약과 사용 계약

`show_workspace_dialog`는 편집기 창을 소유자로 사용하고, 호출자가 연 업무 저장소에서 마지막 업무와 채팅을 다시 읽는다. 사용자는 업무와 채팅을 만들거나 이름을 바꿀 수 있다. 목록에서 대상을 고른 뒤 전환을 누르면 저장한 활성 위치가 바뀐다. 채팅 목록에는 현재 업무의 채팅만 표시한다. 한 업무를 다시 열면 마지막 채팅이 함께 표시된다. [대화상자 코드](../src/workspace_dialog.rs) · [업무 상태 모델](workspaces/model.md)

이름이 같은 항목도 목록의 ID에 따라 처리한다. 변경은 버튼을 누를 때마다 저장하며, 닫기는 저장한 변경을 유지한다. 저장소에 다른 창의 변경이 있으면 해당 명령은 중단되고 새로 고침으로 최신 목록을 불러올 수 있다. 이름 변경, 저장 및 읽기 오류는 대화상자에 표시한다. [파일 저장소](workspaces/store.md)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 소유 창에 Windows 모달을 표시한다 | 소유 프로세스와 스레드를 확인한 뒤 Unicode 템플릿과 상태를 동기 모달에 전달한다. | `show_workspace_dialog`, `native_template`, `dialog_proc` |
| 표시 이름과 선택 대상을 분리한다 | 목록 순서와 같은 순서로 고유 ID를 보관한다. 전환하려면 현재 선택 줄의 ID를 저장소에 넘긴다. | `Rows`, `populate`, `run_command` |
| 저장한 변경을 화면에 반영한다 | 저장이 성공하면 현재 업무와 채팅 목록을 다시 만든다. 저장에 실패하면 목록을 유지하고 상태를 표시한다. | `run_command`, `WorkspaceStore::apply` |

네이티브 검증은 테스트 전용 소유 창에 대화상자를 열고, 중복된 이름을 가진 업무 전환과 한국어·이모지 이름 변경을 확인한다. 닫은 뒤에는 임시 저장소를 다시 열어 선택과 입력을 비교한다. [Windows 모달 API](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-dialogboxindirectparamw)
