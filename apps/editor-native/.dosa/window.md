# Win32 창 수명과 메시지

## 자기 계약과 사용 계약

독립 Win32 창은 Direct2D·DirectWrite 렌더러와 보기·문서 미리보기 상태를 UI 스레드에서 소유한다. 쪽 맞춤(`Ctrl+0`), 실제 배율(`Ctrl+1`), `Ctrl+휠` 확대와 휠 이동을 사용한다. 좌우 화살표는 현재 문단의 캐럿을 옮기고 Shift와 함께 범위를 선택한다. `Ctrl+C`·`Ctrl+X`·`Ctrl+V`는 일반 텍스트에 쓰며, `Ctrl+Z`는 실행 취소하고 `Ctrl+Y`와 `Ctrl+Shift+Z`는 다시 실행한다. [창 코드](../src/window.rs) · [문서 미리보기](preview.md) · [Unicode 클립보드](clipboard.md)

본문 클릭은 캐럿을 옮기고, 끌기는 같은 문단에서 시작점부터 마우스 위치까지 선택한다. 창과 종이를 벗어나거나 상태 표시줄과 표를 가리키면 마지막 본문 위치를 유지한다. 진행 중인 한글 조합과 파일 대화상자가 끝나면 마우스로 다시 본문을 선택할 수 있다. [마우스 좌표](pointer.md) · [Win32 마우스 캡처](https://learn.microsoft.com/en-us/windows/win32/inputdev/about-mouse-input#mouse-capture)

`Ctrl+F`는 본문 찾기, `Ctrl+H`는 바꾸기 대화상자를 연다. 찾기에서는 아래나 위 방향을 고를 수 있다. 같은 대화상자가 열려 있으면 활성화하고, 다른 종류를 열 때는 직전에 실행한 검색 문구를 가져온다. 본문 조합 중에는 검색이나 바꾸기를 대기시키고, 파일 명령 시작 시 검색 창을 닫는다. [찾기 대화상자](find_dialog.md)

`Ctrl+Shift+E`는 진행 중인 조합을 반영한 뒤 새 PDF 경로를 선택하고 현재 문서의 전 쪽을 내보낸다. 파일 명령은 TSF 키 처리 전에 식별하며 모달 중에는 문서 변경을 받지 않는다. [파일 대화상자](file_dialog.md)

`Ctrl+P`는 현재 문서의 쪽 범위와 프린터를 선택한다. 취소는 작업을 시작하지 않는다. 사용자가 인쇄를 확정하면 선택 쪽의 PDF와 프린터 설정을 작업 스레드로 넘긴다. 창은 타이머에서 완료된 결과만 읽고 전송 상태를 표시한다. [인쇄 작업 흐름](print_workflow.md)

시작 시 전용 복구 폴더에서 무결성을 확인한 초안이 있으면 사용자가 열기를 선택할 수 있다. 복구 안내를 띄우는 동안 편집 입력을 대기시키며, 복구에 실패해도 빈 문서로 시작한다. [Windows 자동 복구 안내](recovery_prompt.md)

편집한 버전이 타이머에서 3초간 유지되면 확인한 HWP·HWPX 복구 파일을 작업 스레드에서 쓰고 실패를 상태에 반영한다. [자동 복구 타이머](auto_recovery.md)

AI 메뉴에서 OpenAI·Claude·Gemini·HyperCLOVA X를 고른다. `Ctrl+Shift+M`은 마지막으로 사용한 공급자의 요청을 열며, 외부 전송 전에 실제 주소와 입력한 모델·프롬프트를 확인한다. 같은 단축키로 진행 중인 요청의 취소 확인을 열 수 있다. 응답은 작업 스레드가 받은 결과를 읽기 전용 창에 표시한다. 공급자의 API 키를 다음 실행에 쓰려면 별도 저장 확인에서 승인한다. [모델 요청과 응답 창](model_dialog.md) · [비동기 모델 요청](model_job.md)

`Ctrl+Shift+R`은 현재 선택 범위로 수정 제안을 요청한다. 사용자는 편집 가능한 요청 내용을 확인하고 전송을 승인한다. 응답을 받은 뒤 같은 문서 버전인지 확인하고 변경 전후를 별도 화면에 표시한다. 사용자가 적용을 고르면 캡처한 범위의 문맥을 다시 대조해 편집을 한 번 수행한다. [선택 변경 검토](agent_review.md)

`Ctrl+O`는 파일 열기, `Ctrl+S`는 현재 파일 저장, `Ctrl+Shift+S`는 새 파일 이름으로 저장한다. 파일 바인딩이 없는 문서는 `Ctrl+S`로 새 이름을 고른다. 미저장 변경이 있는 문서를 열거나 창을 닫을 때 저장·폐기·취소를 확인한다. 취소와 실패는 현재 문서와 파일 바인딩에 영향을 주지 않는다. [파일 경로 선택](file_dialog.md)

## 코드 위치

[window.rs](../src/window.rs)는 셸이다. 창 클래스 등록과 생성(`run`, `Window::start`, `Window::create`, `draw_initial_frame`), `window_proc`의 메시지 연결, `WindowState` 필드와 조립, 작은 공통 도우미만 둔다. 기능 동작은 `WindowState`(또는 `Window`)에 대한 `impl` 블록을 하위 모듈로 나누어 둔다. 하위 모듈은 `use super::*`로 셸의 항목을 쓰고, 메서드는 `pub(super)`로 `window` 모듈 안에서만 보인다.

| 책임 | 모듈 |
| --- | --- |
| 메시지·메뉴·파일 명령 분배 | [message_dispatch](../src/window_message_dispatch.rs) · [menu_dispatch](../src/window_menu_dispatch.rs) · [file_commands](../src/window_file_commands.rs) |
| 키·마우스·TSF 입력 | [key_input](../src/window_key_input.rs) · [key_routes](../src/window_key_routes.rs) · [body_navigation_keys](../src/window_body_navigation_keys.rs) · [edit_clipboard](../src/window_edit_clipboard.rs) · [read_only_section](../src/window_read_only_section.rs) · [pointer_drag](../src/window_pointer_drag.rs) · [rectangle_caret](../src/window_rectangle_caret.rs) · [group_highlight](../src/window_group_highlight.rs) · [tsf_binding](../src/window_tsf_binding.rs) |
| 그리기와 보기 | [paint](../src/window_paint.rs) · [view_zoom](../src/window_view_zoom.rs) · [view_profile](../src/window_view_profile.rs) |
| 찾기 | [find](../src/window_find.rs) |
| 문서 파일 | [document_open](../src/window_document_open.rs) · [document_save](../src/window_document_save.rs) · [recent_documents](../src/window_recent_documents.rs) · [text_import](../src/window_text_import.rs) · [print_output](../src/window_print_output.rs) · [recovery_session](../src/window_recovery_session.rs) · [new_document_defaults](../src/window_new_document_defaults.rs) |
| 본문·개체·표·구역 명령 | [body_commands](../src/window_body_commands.rs) · [body_notes](../src/window_body_notes.rs) · [body_bookmarks](../src/window_body_bookmarks.rs) · [body_memos](../src/window_body_memos.rs) · [body_input_field](../src/window_body_input_field.rs) · [header_footer](../src/window_header_footer.rs) · [object_commands](../src/window_object_commands.rs) · [object_caption](../src/window_object_caption.rs) · [insert_commands](../src/window_insert_commands.rs) · [table_commands](../src/window_table_commands.rs) · [section_design](../src/window_section_design.rs) · [section_structure](../src/window_section_structure.rs) |
| 업무·매크로·AI | [workspaces](../src/window_workspaces.rs) · [chat_history](../src/window_chat_history.rs) · [document_audit](../src/window_document_audit.rs) · [macro_library](../src/window_macro_library.rs) · [model_keys](../src/window_model_keys.rs) · [model_requests](../src/window_model_requests.rs) · [model_completion](../src/window_model_completion.rs) · [read_requests](../src/window_read_requests.rs) · [reference_requests](../src/window_reference_requests.rs) · [local_model](../src/window_local_model.rs) · [local_audit](../src/window_local_audit.rs) · [header_footer_agent](../src/window_header_footer_agent.rs) · [section_agent](../src/window_section_agent.rs) |
| 소유 대화상자의 활성화와 배치 | [modal_activation](../src/modal_activation.rs) · [screen_fit](../src/screen_fit.rs) |
| 저장소·모델 경계(세션) | [preference_session](../src/preference_session.rs) · [workspace_session](../src/workspace_session.rs) · [credential_session](../src/credential_session.rs) · [model_session](../src/model_session.rs) · [model_launch](../src/model_launch.rs) · [model_port_router](../src/model_port_router.rs) |

위 표는 셸에서 나눈 모듈이다. 이 밖의 `window_*.rs`는 기능별로 따로 만든 모듈이며 같은 방식으로 `WindowState`에 메서드를 더한다.

창 모듈은 보기 설정·업무·매크로·업무 양식·자격 증명 저장소를 직접 열지 않는다. 한 번에 끝나는 읽기와 저장은 세션 함수가 값으로 돌려준다. 예상 개정을 읽고 대화상자를 거쳐 저장하는 흐름은 세션이 연 저장소를 받는다. AI 요청은 `ModelSession::start`가 작업 수명을 맡는다. 창은 그 시작 클로저 안에서 `model_launch`에 하려는 일을 말한다. `model_launch`는 `ModelJob`을 고르고, 공급자 포트는 `model_port_router`가 고른다.

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 유효한 첫 표시부터 시작한다 | DPI를 구성한 후 창을 등록하고 만든다. 첫 창 크기는 96 DPI 기준 크기를 모니터 배율로 키워 작업 영역 안에 둔다. 첫 Direct2D 프레임을 확인한 뒤 Windows 메시지를 계속 처리한다. | [window.rs](../src/window.rs) `run`, `Window::create`, `draw_initial_frame` · [screen_fit.rs](../src/screen_fit.rs) `fit_startup_window` · [window_message_dispatch.rs](../src/window_message_dispatch.rs) `dispatch_message` |
| 창의 보기와 확정 입력을 반영한다 | 크기·포커스·보기 값이 바뀌면 다시 그린다. 키 메시지는 TSF가 먼저 살피고, 조합 외 `WM_CHAR`는 현재 문단으로 전달한다. DPI 변경 시 Windows가 보낸 권장 창 크기를 적용한다. | [window.rs](../src/window.rs) `window_proc`, `WindowState` · [window_key_input.rs](../src/window_key_input.rs) `key`, `character`, `wheel` · [window_paint.rs](../src/window_paint.rs) `paint` |
| 모달이 떠 있는 동안 입력을 그 대화상자로 보낸다 | 비활성 소유 창이 활성화되면 증거를 관찰해 판정한 뒤, 실제 입력을 받는 소유 모달을 한 번 활성화한다. 입력 전마다 증거를 다시 읽고 어긋나면 거절한다. | [modal_activation.rs](../src/modal_activation.rs) `route_owner_message`, `bind_modal`, `BoundModal::send` |
| 창과 소유 대화상자를 작업 영역 안에 둔다 | 창의 최소 크기를 배율에 맞춘다. 작업 영역보다 큰 자체 대화상자는 영역 안으로 줄이고 스크롤과 포커스 따라가기를 붙인다. | [screen_fit.rs](../src/screen_fit.rs) `route_owner_message`, `fit_frame` |
| 본문·셀 끌기 중 마우스를 추적한다 | 유효한 편집 위치 클릭에서 마우스를 캡처하고, 버튼을 놓거나 포커스·캡처를 잃으면 끌기를 끝낸다. 새 선택을 TSF에 동기화한다. | [window_pointer_drag.rs](../src/window_pointer_drag.rs) `begin_text_drag`, `extend_text_drag`, `cancel_text_drag` |
| 검색 창의 명령을 현재 편집기에 전달한다 | 대화상자에 들어온 키를 해당 창에서 처리한다. 알림의 문자열을 검증한 뒤 현재 본문에서 명령을 실행하고 선택을 TSF에 반영한다. 검색 결과가 화면에서 벗어나면 쪽 맞춤으로 표시한다. | [window_find.rs](../src/window_find.rs) `route_find_dialog`, `find_notification`, `reveal_search_match` |
| 표시된 좌표를 운영체제에 알린다 | 렌더러가 실제로 그린 캐럿을 DPI와 창 화면 원점으로 변환한다. 스크롤로 화면에서 벗어난 좌표를 표시하고, 최신 화면을 그리지 못하면 이전 좌표를 지운다. | [window_paint.rs](../src/window_paint.rs) `publish_tsf_viewport` · [window.rs](../src/window.rs) `screen_caret` |
| 조합을 마친 뒤 파일이나 이력을 바꾼다 | 현재 조합을 끝내고 문단 버전을 검증해 적용한다. 파일 창과 이력을 다룬 뒤 현재 문단을 TSF에 동기화한다. | [window_tsf_binding.rs](../src/window_tsf_binding.rs) `drain_tsf` · [window_file_commands.rs](../src/window_file_commands.rs) `run_file_command` |
| 저장 선택과 변경 확인을 마친다 | 대화상자가 메시지를 처리하는 동안 한 파일 명령만 진행한다. 파일 열기 또는 닫기 전에 미저장 변경을 확인한다. 저장이 취소되거나 실패하면 열린 문서를 유지한다. | [window_file_commands.rs](../src/window_file_commands.rs) `run_file_command`, `begin_file_prompt` · [window_document_save.rs](../src/window_document_save.rs) `save_file`, `confirm_document_change` |
| 메시지 수명에 맞게 자원을 정리한다 | 창이 해제될 때 Win32 슬롯을 비운다. 소유자는 마지막 메시지까지 상태를 유지하고 창과 클래스를 정리한다. | [window.rs](../src/window.rs) `WM_NCDESTROY`, `Drop for Window` |

표시, 확정 문자 메시지, 창 크기와 확대율 변경, UI Automation의 최상위 창 탐색, TSF 문단과 캐럿 동기화는 Windows 바탕화면에서 `cargo test -- --ignored`로 확인한다. 접근성의 문서 본문 요소와 실제 다중 모니터 DPI 이동은 별도로 검증한다. [TSF 어댑터](tsf.md) · [Windows DPI 변경 메시지](https://learn.microsoft.com/en-us/windows/win32/hidpi/wm-dpichanged)

`Ctrl+PageUp`과 `Ctrl+PageDown`은 확대를 유지하며 전후 쪽을 표시한다. 보기 쪽을 바꾸는 동안 문서 버전과 캐럿은 그대로 사용한다.

파일·편집·보기·AI 메뉴는 단축키와 같은 창 명령을 실행한다. 새 문서 명령은 현재 편집의 저장 여부를 확인한 뒤 빈 문서를 열고 기존 파일과의 연결을 해제한다. [Win32 메뉴](document_menu.md)

파일 메뉴의 자동 복구본 관리는 사용자가 선택한 복구본을 새 초안으로 열거나 확인 후 폐기한다. 새 초안을 열기 전에 현재 문서의 미저장 변경을 확인한다. [복구본 관리](recovery_manager.md)

업무 메뉴와 `Ctrl+Shift+W`에서 현재 Windows 사용자 업무 상태를 읽어 관리 화면을 연다. 다이얼로그에서 저장한 변경과 선택은 다음에 복원된다. [업무 관리 창](workspace_dialog.md)

일반 본문 한 문단을 선택한 상태에서 `Ctrl+B`, `Ctrl+I`, `Ctrl+U` 또는 편집 메뉴로 글자 서식을 바꾼다. 선택의 시작 문자에서 토글 상태를 읽고 방향과 범위를 유지한다.
