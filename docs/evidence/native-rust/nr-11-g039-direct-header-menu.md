# NR-11 G039 직속 머리말의 1852 연결

기준 `fe1190dce`. 검증된 머리말 래퍼 시험과 HWP 레코드 정본화의 이식 순서는 `dbd2c1bce`, `3b7cea309`, `8d792dddb`다. 정식 257 준비 엔진은 유지했다.

기존 1852의 본문 검사가 대상 문서 구조를 지원하지 않을 때, 현재 쪽의 유일한 직속 홀수 머리말이 선택한 스타일을 실제 상속하는지 검사한다. 확인 창의 변경 전후 모두 `1구역 홀수 쪽 머리말`과 스타일 이름·ID를 표시한다. 승인 후 기존 서식 범위의 활성 탭·업무·파일 지문·문서 리비전·캐럿 검사에 이어 머리말 페이지·주소·원문과 래퍼의 정확한 모양·소유 조건을 다시 검사한다. 기존 편집 쓰기 정책과 한 번 Undo 기록을 사용한다. 본문 경로와 메뉴 ID는 동일하다.

읽기 전용 257 캐시의 정확 래퍼 표적 4건과 합성 머리말 내보내기 1건이 통과했다. `app-type.ps1`의 `rustc --emit=metadata`로 현재 래퍼·앱 라이브러리·격리 앱 시험 타입을 모두 확인했다(각각 0). 기록은 `build/g039-header-direct/{run.log,export-menu-fixtures.log,*-type.log}`. 새 앱 링크와 HWND 실행은 하지 않았다.

20차의 `JUEONY_G039_SYNTHETIC_FIXTURES` 폴더에 기존 `source.hwp/.hwpx`와 새 `header.hwp/.hwpx`를 모아 각 필터를 별도 프로세스에서 `--exact --ignored --nocapture --test-threads=1`로 실행한다. 새 시료와 지문 목록은 `build/g039-header-direct/header-fixtures`, `export-menu-fixtures-sha256.json`에 있다. 새 머리말 시험은 취소, 늦은 탭·리비전 변경 거절, 한 번 Undo/Redo, 실제 새 이름으로 저장 명령과 같은 형식 재열기, 머리말 직접 굵기와 원본 보존을 검사한다.

- `window::window_body_style::g039_win32::g039_native_header_style_alignment_hwp`
- `window::window_body_style::g039_win32::g039_native_header_style_alignment_hwpx`
- 기존 본문 대조 `window::window_body_style::g039_win32::g039_native_style_alignment_hwp`, `window::window_body_style::g039_win32::g039_native_style_alignment_hwpx`
