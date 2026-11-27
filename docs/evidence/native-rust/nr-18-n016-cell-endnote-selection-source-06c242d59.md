# NR-18 N016 셀 미주 선택의 확인 포트

기준 06c242d5927dd7165eec91d4585345973ad25ab9. 부모 56차의 읽기/동일 바이트 다른 신원 거절에 이어 기존 문자열 전용 래퍼 조회는 유지하고 DirectCellEndnoteText를 추가했다. 주소의 셀은 엔진 endnoteSource의 실제 경로를 대조한 값이고, 미주 컨트롤 및 내부 문단은 같은 응답에서 읽는다. 반환 값은 렌더 접두 번호가 아닌 원본 평문이며 UTF-8 양 끝점 검증을 제공한다.

정상 읽기 창은 읽기 전용 단일 행 EDIT와 닫기·범위 확인을 분리한다. 닫기/취소는 추적한 범위를 돌려주지 않는다. 명시 확인은 현재 문자열과 UTF-16 양 끝점을 대조해 UTF-8 방향 범위로 반환한다. 확인 후 탭, 문서·업무 리비전, 쪽, 같은 원본 지문, 엔진의 셀 미주 주소 및 평문을 다시 확인한다. 이 단계에서는 확인 결과만 표시한다. 세션·재시작 선택 파일과 문서 편집에는 쓰지 않는다.

합성 범위 검증은 n016_page_items_bind_rendered_endnote_only_to_its_exact_cell에서 HWP/HWPX의 정확 주소, 접힌 위치, 역범위, UTF-8 문자 내부 거절을 확인한다. 입력 생성을 위해 빈 전용 폴더를 JUEONY_N016_CELL_ENDNOTE_FIXTURES로 지정한다. HWND exact는 window::window_cell_endnote_read_test::n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources다. 기존 동일값 이웃·다른 업무/탭·동명 교체·동일바이트 신원 보호와 원본 바이트 및 문서 버전 보존을 유지한다. 읽기 전용 EDIT에서 역선택을 만든 뒤 Tab에 대응하는 WM_NEXTDLGCTL로 확인 버튼에 이동한다. 확인과 닫기의 다른 응답을 검사한다.

Rust 구문 검사와 git diff --cached --check만 이번에 실행했다. #17과 겹치는 Cargo·타입 검사·링크 및 HWND 실행은 보류했다. 이 단계에서 영구 저장, 재시작 복원, 원본 또는 패치 변경은 없다.
