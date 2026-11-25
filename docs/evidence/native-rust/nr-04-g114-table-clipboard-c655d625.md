# G114 2×2 구조 표 복사와 붙이기

기준 `c655d62525554f336fac6929567d5494c325f5c5`. 일반 본문에 직접 놓인 완전한 2×2 블록을 선택한 뒤 Ctrl+C를 호출한다. 부분 선택, 다른 크기 표, 중첩 표는 기존 검증에서 거절한다. Ctrl+V는 사각형·셀·특수 선택이 없고 캐럿이 빈 본문 문단 시작에 있을 때 같은 형식·호환 리소스의 조각을 기존 단일 편집 이력으로 삽입한다. 일반 텍스트·HTML·PNG 및 G110 텍스트 골라 붙이기를 분리해 유지한다. 잘라내기와 삭제 경로를 수정하지 않는다.

전용 Windows 포맷 `Jueony.PlainTable.v1`에는 길이 4바이트와 최대 8192바이트의 정규 JSON을 저장한다. 등록 값을 신뢰하지 않는다. 버전과 형식, 필수 키·배열·값 범위, 알 수 없는 키, 정규 재직렬화와 크기를 검사한다. 모델 봉인은 출처 인증으로 쓰지 않는다. 읽은 후보는 사본의 공개 삽입·저장·재열기 모델과 리소스를 다시 검사한 뒤에만 실제 문서에 반영한다. OS 게시도 같은 클립보드 잠금에서 핸들과 게시 바이트를 다시 비교하도록 구현했다.

기존 고정 엔진과 오프라인 캐시를 사용하는 `build/list-agent/prepare.ps1`, `types.ps1`, `link.ps1`, `run-g114-table-clipboard.ps1`을 사용한다. Win32 정확 표적은 `window::window_tabs_test::g114_whole_table_clipboard_roundtrip_with_one_undo`이다. 격리 HWND에서 합성 게시/운반과 테스트 문서만 사용한다. 사용자 OS 클립보드, 사용자 파일·설정을 열지 않는다. 로그는 `build/list-agent/G114-TableClipboard-Win32/run.log`, `G114-TableClipboard-PNG/run.log`, `G114-TableClipboard-PasteChoice/run.log`, `normal.log`, `r10.log`, `link.log`에 있다.

최종 일반 앱/R10 타입, 링크, Win32 격리 하니스 및 독립 래퍼 종료 0. HWP·HWPX에서 전체 블록과 부분 선택, 합성 게시 실패, 잘못된 페이로드, 같은 형식 복원·배경·재열기·한 번 Undo/Redo 및 양쪽 원본 보존을 검증했다. 1.51초 Win32 표적과 기존 PNG 및 일반 Ctrl+V·골라 붙이기 회귀가 통과했다. 독립 래퍼 `run-g114-table-port.ps1`은 1.99초에 정규 직렬화·한도 초과·알 수 없는 키·위조 봉인·다른 리소스 거절을 통과했다. 실제 OS 등록 포맷·HGLOBAL 게시와 수신 및 설치 키트는 실행하지 않았다.
