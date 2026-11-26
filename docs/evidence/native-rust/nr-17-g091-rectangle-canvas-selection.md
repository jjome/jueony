# NR-17 G091 · Rectangle 캔버스 선택과 재시작

기준 `dfd31c67c`. 직선형 본문 Rectangle의 바운드를 캔버스에서 클릭하면 `Preview::begin_text_drag`는 본문 앵커를 설정하고 버전·쪽·개체 주소를 `text_box_focus`에 둔다. 드래그 대상은 본문 텍스트 범위가 아니라 개체 선택이다. 무결성을 확인한 초안에서 복원한 주소와 본문 지문이 일치하면 `Preview::restore_untitled`가 개체 선택을 복구한다.

현재 `WM_CHAR`와 `Preview::replace`는 본문 또는 셀 입력을 처리한다. `tsf_text_snapshot`에도 본문과 셀만 있다. 글상자 내부의 UTF-16 커서·선택은 별도 소유 EDIT 창과 `draft_text_box_range`에만 존재하며, 개체를 선택한 사실이 인라인 편집이나 범위 복원을 의미하지 않는다. 일반 캔버스 입력을 글상자에 연결하지 않았다.

새 표적 `window::window_tabs_test::window_table_caption_test::g091_rectangle_canvas_selection_returns_after_forced_restart`는 기존 격리 자식 프로세스에서 실제 캔버스 클릭 후 EDIT를 사용해 미저장 상태를 만들고 자동 복구 게시 뒤 그 자식만 종료한다. 새 프로세스는 정규 복구 창에서 초안을 승인한다. 복원된 Rectangle 주소와 본문, 미저장 상태 및 캔버스 HWND 포커스를 확인하고, 본문 클릭으로 선택이 해제된 뒤 다시 개체를 선택한다. 새 프로세스에서 글상자 EDIT는 열지 않는다. HWP/HWPX 원본 파일과 복구 ID를 확인한다. HWND 포커스는 복구 창을 열기 전에 하니스가 캔버스에 부여한다. 전역 활성화나 실제 IME 조합은 시험 범위 밖이다.

후속 인라인 편집의 선행 조건은 버전·개체·문단에 결속된 별도 캔버스 입력 대상과 엔진의 글상자 텍스트 hit-test·caret/selection 좌표다. 이 상태를 본문/셀 TSF 범위와 분리한 뒤 클릭, 선택 방향, 한글 조합, Undo, 재시작 복원 및 인접 본문 무변경을 같은 초안에서 대조할 수 있다. 현재 추가한 표적은 그중 개체 선택 복원만 검증한다.

이번에는 소스 대조와 `git diff --check`를 실행했다. 제품 코드 변경과 새 타입 검사·링크·HWND 실행은 없다.
