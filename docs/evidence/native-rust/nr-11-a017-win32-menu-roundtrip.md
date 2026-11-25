# NR-11 A017 Win32 메뉴 종단 검수

제품 기준 `f24cdfbd1840d21a309416bfc6b7248c60b31bc5`. 격리 데스크톱에 연결한 스레드의 Jueony 창에 메뉴 `1676`의 실제 `WM_COMMAND`를 보낸다. 대화상자의 소유 창을 확인하고 테스트 창의 메시지만 조작한다. 프로필과 합성 파일은 폐기 디렉터리에 둔다.

`window::window_agent_paragraph_tabs_test::native_a017_paragraph_tabs_from_menu_to_undo`는 HWP와 HWPX 각각에서 입력 취소, 입력 후 별도 편집 승인 취소, 승인 세 경로를 실행한다. 대화상자의 초기값, 변경 전후, 승인 전 리비전, 취소 시 큐가 비는지 검사한다. 승인 뒤 `AGENT_APPLY_MESSAGE`를 두 번 전달해 단회 편집을 확인하며, 동형식 저장본 재열기의 자동 탭 양쪽과 사용자 탭, 이웃 문단·원본 바이트 보존과 한 번 Undo를 검사한다.

재현 명령은 `& ./build/a017-win32/prepare-check.ps1` 및 `& ./build/a017-win32/link-run.ps1`이다. Windows GNU 1.93.1과 오프라인 기존 엔진·의존성 캐시를 읽어 사용하고, 산출물을 이 작업트리에 둔다. Rust 테스트 실행은 `--ignored --exact window::window_agent_paragraph_tabs_test::native_a017_paragraph_tabs_from_menu_to_undo --test-threads=1 --nocapture`를 사용한다.

**결과** Windows 타입 검사와 표적 링크 종료 0. 종단 테스트 1건 통과, 644건 필터링, 시험 본문 1.12초. HWP와 HWPX의 6개 메뉴 호출이 모두 기대 결과와 일치했다. 변경은 테스트 모듈과 등록 및 근거에 한정되었다. 이전 전용 작업트리의 바이너리는 사라져 기존 의존성으로 표적 바이너리만 링크했다. 첫 타입 검사에서 하니스의 스레드 로컬 접근을 고쳤으며, 이후 최종 타입 검사와 실제 테스트가 통과했다.

- 실행 로그 `build/a017-win32/win32.log` SHA-256 `b3e8d43b138a73f5b6168b0fa599b44b9295e6aaa0bdca534a662d44b21e4d4c`
- 테스트 바이너리 `build/a017-win32/app-win32.exe` SHA-256 `153b4f1d6ec4b279b988561b8577155c3d83cd41e2dfe1168e08fe985f1c4c6c`

설치 키트, 물리 입력 및 실제 공급자는 이번 표적에 포함되지 않는다.
