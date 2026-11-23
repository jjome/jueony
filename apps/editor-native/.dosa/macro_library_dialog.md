# Windows 저장된 반복 치환 선택

## 자기 계약과 사용 계약

`show_macro_library`는 호출 창의 Windows UI 스레드에서 현재 업무 이름과 저장된 `MacroDefinition`의 목록을 표시한다. 목록은 호출자가 전달한 순서를 유지한다. 항목을 선택하면 정의 이름과 두 템플릿을 읽기 전용으로 표시한다. 한글과 공백을 포함한 표시 문자열을 실제 컨트롤에서 읽어 확인한다. [대화상자 코드](../src/macro_library_dialog.rs) · [정의 저장소](macro_store.md)

처음에는 항목을 선택하지 않은 상태와 기본 취소가 적용된다. 저장된 정의가 없는 업무에서도 새 정의를 선택할 수 있다. Esc, 취소, 창 닫기는 빈 결과를 반환한다.

| 선택 | 반환 |
| --- | --- |
| 새 정의 | `MacroLibraryAction::NewDefinition` |
| 실행 준비 | 같은 목록에서 표시한 정의의 인덱스를 담은 `MacroLibraryAction::Run` |
| 삭제 요청 | 같은 목록에서 표시한 정의의 인덱스를 담은 `MacroLibraryAction::Delete` |

호출 창은 인덱스를 구성할 때 사용했던 같은 목록에서 항목을 가져온다. 실행에서는 변수를 새로 받고 현재 버전의 미리보기를 만든다. 삭제에서는 정확한 정의와 업무를 사용자에게 따로 확인하고 저장소의 조건부 제거를 사용한다. [치환 템플릿 입력](macro_dialog.md)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 현재 업무의 정확한 항목을 표시한다 | 정의를 받은 순서대로 단일 선택 목록에 넣는다. 선택한 이름과 두 템플릿을 UTF-16 원문과 대조한다. | `initialize`, `refresh_selection`, `verify_text` |
| 사용자가 본 항목의 의도를 받는다 | 현재 선택과 표시했던 인덱스를 확인한다. 둘이 다르면 화면을 갱신하고 사용자가 버튼을 다시 선택할 때까지 기다린다. | `selected_index`, `choose_displayed` |
| 현재 창과 모달의 수명을 맞춘다 | 소유 HWND의 프로세스와 스레드를 확인한다. 사용자에게 받은 의도 또는 취소를 호출 창에 넘긴다. | `show_macro_library`, `dialog_proc` |

[Windows 목록 선택](https://learn.microsoft.com/en-us/windows/win32/controls/lb-getcursel) · [Windows 편집기 스타일](https://learn.microsoft.com/en-us/windows/win32/controls/edit-control-styles)

전용 Windows 데스크톱의 실제 모달로 빈 목록과 새 정의, 기본 취소, Esc와 닫기, 목록 인덱스와 실행·삭제 의도를 대조했다. 한글·이모지·공백을 포함한 긴 템플릿의 읽기 전용 표시와 화면 갱신 중 다른 인덱스로 전환하는 경우도 검사했다. 시험 전후에 합성 정의의 저장 파일 바이트를 비교했다.

**업무 → 업무 반복 치환 정의**에서 현재 업무의 정의를 고른다. 새 정의에는 이름과 두 템플릿만 저장한다. 재실행은 그 값을 입력창에 채우고 변수 값은 새로 받으며, 실제 변경 전에 문서 원문과 건수를 검토한다. 삭제는 선택 결과와 현재 업무 상태를 다시 확인하고 별도 확인에서 예를 눌러야 한다. Windows 격리 모달 테스트 2개에서 빈 목록, 기본 취소, 한글·이모지·공백과 긴 템플릿의 읽기 전용 표시, 엇갈린 표시의 실행·삭제 방지와 디스크 보존을 검사했다. `build/rhwp-wrap/test-macro-library-desktop.log` SHA-256은 `2d185f51682b9a1e40414b31c13ae9a2dee2b0092a2ed10702d19d2bbbccb9eb`다. 메뉴를 포함한 Windows 편집기 테스트 113개가 통과했으며 `build/rhwp-wrap/test-editor-macro-library-workflow.log`는 `1b2216b7ecb9daa102cac693e4ae618b43bd46dd22090c87cb708a13430976de`다.
