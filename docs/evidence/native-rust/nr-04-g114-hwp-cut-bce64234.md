# G114 HWP 전체 2×2 표 잘라내기

기준 `bce64234814c2c6d2bb094d7b1fc86dfa8feaa89`. 일반 본문에 직접 놓인 표 전체 2×2 블록을 선택한 상태에서 Ctrl+X를 사용한다. 열린 HWP 파일의 한 쪽·단일 구역과 독립 표 호스트만 지원한다. 기존 구조 조각의 범위·잠금·캡션·병합·서식 검사를 재사용한다. HWPX 전체 표는 삭제 전에 거절하고 양형식 복사·붙이기는 기존 경로를 사용한다.

지원 조각을 추출하고 별도 모델에서 표만 삭제한 뒤 HWP 저장·재열기를 수행한다. 표를 제외한 예상 구역 및 리소스 지문이 일치해야 등록 클립보드 게시를 시작한다. 기존 등록 포맷의 핸들과 페이로드 확인이 끝난 뒤 동일 선택·문서 리비전·물리 파일 신원을 확인한다. 편집 이력은 쓰기 정책을 다시 확보한 상태에서 조각 및 사본 검수를 통과한 경우에만 한 단계 추가한다.

릴리스 의존성은 완료된 `release-3316c2aa/receipt.json`과 일치하는 고정 엔진 `2d33cc40da36477e`, 256패치다. 새 Cargo/정규 릴리스 대신 기존 오프라인 의존성을 사용했다. 로컬 `build/g114-hwp-cut`의 `wrapper.exe g114_ --nocapture --test-threads=1`에서 독립 래퍼 표적 2개가 통과했다. 위조 봉인·재호출·HWPX 차단은 원본과 체크포인트를 보존했고 기존 양형식 구조 복원도 통과했다. `build-app.ps1`의 일반 Windows 앱 메타데이터 검사는 종료 0을 확인했다. 로그는 `wrapper-run.log`, `normal.log`다.


`build/g114-hwp-cut/link-window.ps1`은 `native-isolated-desktop-tests,model-loopback-tests`를 적용하고 종료 0이었다. `run-window.ps1`이 임시 프로필과 분리 데스크톱에서 아래 정확 표적을 실행했다.

| 표적 | 결과 |
| --- | --- |
| `window::window_tabs_test::g114_whole_table_clipboard_roundtrip_with_one_undo` | 3.46초, 종료 0. HWP 전체 선택, 부분 선택 및 메뉴 거절, 게시 실패, 게시 전·중 물리 파일 교체, 성공 후 재호출, HWPX 삭제 거절, 양형식 복사·편집 가능한 붙이기 및 재열기, HWP 삭제의 단일 Undo/Redo가 통과했다. 이전 리비전과 나중에 생긴 쓰기 보호는 같은 표적의 앱 포트에서 거절했다. |
| `window::window_tabs_test::window_table_caption_test::native_inline_png_cut_requires_confirmed_publication_in_both_formats` | 0.51초, 종료 0. |

로그는 같은 폴더의 `window-final-build.log`, `Table-run.log`, `Table-exit.log`, `PNG-run.log`, `PNG-exit.log`다. 등록 포맷 게시 실패와 성공 확인은 합성 운반기로 검증했다. 실제 시스템 클립보드, 출시 설치 키트, 게시 중 탭 전환 또는 선택의 강제 변경은 실행하지 않았다. 다중 구역, HWPX 삭제, 사각형은 지원 범위 밖이다.
