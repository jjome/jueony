# NR-18 N016 직접 셀 미주 읽기 UI 후보

부모 후보 9f70c5a30a4b06cc1dc3bb779301a2718c78bc46을 보존했다. 현재 업무의 저장된 문서에서 메뉴 1862 표 셀 미주 읽기 → 유일하게 보이는 표 셀 클릭 → 해당 미주 본문 클릭 순이다. 문서 탭, 리비전, 표시 쪽, 업무 리비전, 검증된 경로 및 파일 지문을 다시 확인한다. 정확 셀과 본문 좌표는 부모 래퍼의 엔진 소유 검사를 그대로 거친다. 기존 읽기 전용 팝업을 사용하며 편집, 선택 저장·복원 및 Undo 변경 경로는 없다.

합성 입력은 빈 전용 폴더를 JUEONY_N016_CELL_ENDNOTE_FIXTURES로 지정하고 래퍼의 n016_page_items_bind_rendered_endnote_only_to_its_exact_cell부터 실행해 생성한다. 양형식 각 셀의 좌표를 래퍼에서 확인한 소유자별로 기록한다. 이후 격리 HWND 필터 window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources를 실행한다. ignored 자식이 건너뛰지 않도록 기존 워커 데스크톱 자식 모드와 --exact --ignored --nocapture를 사용하고 실제 메뉴/좌표/모달 단언 출력을 확인한다.

HWND 후보는 같은 값의 이웃 미주 클릭과 업무·탭·원본 교체를 거절하고, 두 소유자의 정상 읽기 창이 ES_READONLY이며 문서 리비전과 원본 바이트가 유지되는지 검증한다. Windows GNU Rust 1.93.1 구문 검사 및 git diff --check 통과. #17과 경합하지 않도록 링크/제품 타입 검사/실제 HWND 실행은 보류했다. 부모 래퍼의 정확 런타임 검증이 먼저다.
