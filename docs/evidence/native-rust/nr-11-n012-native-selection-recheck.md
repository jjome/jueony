# NR-11 N012 — 저장 글자 스타일의 선택 범위 재확인

기준 제품 `a5accd6818c1192a895b07d2a7edf018080821b1`. 기존 팝업의 창·탭·리비전 검사를 유지하면서 편집 호출 직전에 현재 본문 또는 중첩 셀의 선택이 팝업을 열 때와 같은지 비교한다. 선택 주소와 양 끝의 방향을 대조하고 중첩 셀에서도 빈 범위와 UTF-8 경계 밖 범위를 캡처 단계에서 거절한다.

기존 Win32 회귀 표적 `window::window_body_style::tests::native_character_style_menu_round_trips_body_and_nested_reverse_ranges`를 확장했다. HWP·HWPX 각각에서 역선택을 변경한 뒤 기존 선택으로 직접 적용을 시도해 오류와 리비전 불변을 검사한다. 같은 테스트는 이후 정상 선택을 복원해 저장 스타일 적용, 범위 밖 글자 모양과 원본 바이트 보존, 같은 형식 사본 재열기, 한 번 Undo와 추가 Undo 없음까지 대조한다. 테스트 스레드는 창을 만들기 전 새 데스크톱에 연결된다.

- 고정 엔진 검사 `Test-NativePreparedEngine.ps1` 통과. `2d33cc40da36477e`, 256패치, 2,117파일 대조. 로그 `build/n012/engine.log`.
- 기존 256패치 릴리스 의존성에서 앱 라이브러리를 로컬로 컴파일하고 `rustc --test --emit=metadata`로 Windows 앱 테스트를 검사했다. `native-isolated-desktop-tests` 및 `model-loopback-tests`를 사용했으며 모델 호출은 없었다. 종료 0. 로그 `build/n012/probe-lib.log`, `build/n012/probe-final-metadata.log`, 재현 스크립트 `build/n012/reproduce-metadata.ps1`.
- 독립 Cargo 검사 첫 시도는 MinGW 런타임 라이브러리 경로 누락으로 종료 101. 런타임 경로를 보완한 재시도는 다른 빌드와 메모리 경합이 발생해 이 작업의 Cargo만 중단했다. 로그 `build/n012/check.log`, `build/n012/check-with-runtime.log`.

- Windows 전용 데스크톱 표적 실행 통과. `build/n012/app-test.exe --exact window::window_body_style::tests::native_character_style_menu_round_trips_body_and_nested_reverse_ranges --test-threads=1 --nocapture` 종료 0, 1개 테스트 통과, HWP와 HWPX 두 조합 모두 로그에 표시됐다. 로그 `build/n012/target-test.log`, 로컬 재현 스크립트 `build/n012/reproduce-target.ps1`.

실제 한글과의 비교, 패키지 설치 이후 검수, 다른 특수 영역과 영구 글자 스타일 정의 연결은 이번 표적에 포함되지 않는다.
