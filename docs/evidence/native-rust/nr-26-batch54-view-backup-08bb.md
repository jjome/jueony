# 54차 R14 시작 보기 백업 거절 시험

기존 `08bbb34b220d296c74f961c207d089add98f557b`를 보존하고 새 ref에 `ea9404c8` → `9614e3d2f`만 적용했다. stable patch ID가 같다. `1846a3a28`은 54차 임시 기준 `090df56e6`의 조상이므로 G111을 다시 적용하지 않았다. 실제 통합 순서는 승인된 53차 main → 54차 G035·N044 → N032/R10 → R14다. 실제 기준에서 G111의 ancestry 또는 동등 패치를 다시 확인한다.

53차 임시 ref `a644d1b5`와 공통 조상 이후 파일을 대조했다. 현재 54차 추가 diff와 겹치는 파일은 없다. 새로운 R14 변경은 `window_tabs_test.rs`의 기존 G111 부모·자식 시험과 기존 근거 문서뿐이다.

격리 앱 `--features native-isolated-desktop-tests`에서 `--exact window::window_tabs_test::startup_view_modes_preserve_open_tabs_and_restart_after_backup --include-ignored --test-threads=1 --nocapture`를 사용한다. 실제 보기 백업 가져오기 메뉴와 승인 후크를 거친 미래 버전 거절 및 재시작을 확인한다. 업무·채팅 스냅샷과 매크로 바이트, 활성 탭·원본 경로·개정·현재 보기 단언을 유지한다. 합성 폐기 프로필만 쓰고 자격증명 슬롯을 사용하지 않는다.

소스 등록, ancestry, patch ID 및 `git diff --check`만 확인했다. Cargo, 링크 및 실행은 하지 않았다.
