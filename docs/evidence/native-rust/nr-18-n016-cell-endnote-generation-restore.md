# NR-18 N016 셀 미주 선택의 파일 세대 결속 복원

부모 818ad99f4d422e554e86a9a0144bbea1de42e067. 현재 업무에 속한 저장된 한 쪽 문서의 직접 셀 미주만 지원한다. 읽기 후보의 정확한 표·셀·endpoint 소유 검사를 거친 현재 값에만 이전 범위를 적용한다. 범위 기억을 승인한 뒤 같은 탭·개정·쪽·업무 및 원본 파일 세대와 현재 미주 주소·값을 다시 대조한다. 취소, 현재 소유 불일치, 보호/검증 실패 또는 저장 충돌은 기존 기록과 문서를 그대로 유지한다.

별도 cell-endnote-selection.json scoped record에는 업무/경로/저장 바이트 지문, typed 파일 세대, 셀과 미주 내부 문단, 원본 평문 지문, UTF-8 방향 범위만 저장한다. 좌표나 가상 문단 번호는 저장하지 않는다. scoped schema 1을 재사용하며 전역 v9 및 N015의 v10 확대·fallback에는 관여하지 않는다. N015와 공유 가능한 값은 세대 증표 타입뿐이다. 다른 파일에 일치하는 기록이 없으면 기본 캐럿으로 읽는다.

합성 입력은 래퍼 n016_page_items_bind_rendered_endnote_only_to_its_exact_cell에서 배출한 JUEONY_N016_CELL_ENDNOTE_FIXTURES를 사용한다. --test native_cell_endnote_selection의 n016_cell_endnote_selection_restarts_with_exact_file_generation --exact --ignored는 양형식의 역방향 범위와 접힌 캐럿을 새 프로세스에서 대조하며 같은 값 이웃 및 동일 바이트 다른 파일 ID에는 복원하지 않고 기록·파일 바이트를 보존한다. HWND window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources는 같은 소유자의 모달을 다시 열 때 실제 EDIT 범위, 닫기 취소, 기존 원본/업무/이웃 보호를 검사한다.

Rust 구문 검사와 git diff --cached --check 통과. #17과 경합하지 않도록 Cargo·링크·정규 타입 및 실제 양형식 HWND/재시작 실행은 보류했다. 제품 문서나 실제 설정은 사용하지 않았다.
