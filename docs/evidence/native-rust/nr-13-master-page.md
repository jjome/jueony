# NR-13 · A045, A046, G057 기본 텍스트 바탕쪽

`section_master_text(section)`은 양쪽에 공통 적용되는 기본 텍스트 바탕쪽의 문구, 위치, 글자 크기, RGB 색과 굵게를 읽는다. `set_section_master_text(section, Some(&master))`는 생성 또는 수정하고 `None`은 삭제한다. 좌표 단위는 HWPUNIT이며 글자 크기는 1/100pt이다. 기존 텍스트 바탕쪽을 수정할 때 지정된 속성 외의 글자·문단 스타일을 이어받는다.

HWP와 HWPX 각 입력에서 생성 → 저장·재열기 → 수정 → 저장·재열기 → 삭제 → 저장·재열기를 확인했다. 여러 줄, 보조 평면 문자, 따옴표와 역슬래시를 포함한 문구 및 위치와 스타일이 재열기에 유지됐다. 변경된 쪽에서 문구와 굵게를 확인했고 뒤따르는 구역의 SVG가 유지됐다. [쪽 나누기 검증](nr-13-page-break.md)의 Windows GNU 직접 빌드 방식에서 `shared_master` 테스트가 통과했다. 로그는 `build/rhwp-wrap/nr-13-master-cache.log`에 있다.

홀짝 전용 및 복합 바탕쪽, Agent 연결과 독립 한글 비교는 후속 범위다.

## Win32 한 줄 문구 후보

`837175fd` 기준 파일 메뉴의 **양쪽 공통 바탕쪽 문구...**는 ID 1518이다. 현재 본문 구역의 양쪽 공통 바탕쪽에서 한 줄 문구를 설정하거나 바꾼다. 빈 입력은 기존 한 줄 바탕쪽을 삭제한다. 기존 문구를 바꾸면 위치와 스타일을 이어받고, 새 문구는 X 1,200 및 Y 3,000 HWPUNIT에 검은색 10pt로 만든다. 창을 열 때의 문서 리비전과 구역·캐럿을 적용 직전에 다시 확인한다.

격리 데스크톱 창의 실제 파일 메뉴로 취소, 생성, 수정, 삭제, Undo/Redo를 실행한다. HWP와 HWPX에서 별도 저장본을 열어 현재 구역 문구와 인접 가로 용지·조판을 비교하고 원본 바이트가 유지되는지 검사한다. 대상은 한 줄 기본 바탕쪽이다.

Windows GNU `native-isolated-desktop-tests` 빌드의 테스트 바이너리에서 `master_page_menu --test-threads=1`과 `document_menu::tests`를 실행해 각각 1개가 통과했다. 로그는 `build/rhwp-wrap/nr-13-master-page-menu.log`, `build/rhwp-wrap/nr-13-master-page-menu-ids.log`에 있다.

01 합류 기준 `06ab0b6c`에서 그림 크기 1516, 구역 단 설정 1517, 바탕쪽 문구 1518을 확인했다. 격리 데스크톱의 HWP·HWPX 바탕쪽 테스트와 메뉴 ID 회귀가 각각 통과했다. 로그는 `build/rhwp-wrap/nr-13-master-join-master_page_menu.log`, `build/rhwp-wrap/nr-13-master-join-document_menu-tests.log`에 있다.
