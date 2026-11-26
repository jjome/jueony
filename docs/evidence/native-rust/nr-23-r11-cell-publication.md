# NR-23/R11 수동 셀 기록 원자 게시

기준 `e87bc9c73`. R11 계획의 이름 변경 실증은 Chrome 경로다. Native 업무 목록에서는 정의 저장·목록·삭제는 제공하지만 이름 변경 진입점은 확인되지 않았다. 목록은 업무별 JSON을 검증해 열고 삭제는 선택 정의의 업무 및 값 일치를 요구한다. Native 정의 삭제는 정의 목록을 대상으로 하며 별도 기록 파일의 이름 수명까지 확인한 것으로 간주하지 않는다. 이전 R11 v1 호환 보고의 범위는 Native v1 정의 가져오기, `replace`/`replace_all` 실행, 일반 업무 양식 사본과 한 번 Undo다.

실제 업무 목록의 수동 셀 치환은 편집을 적용한 뒤 기록을 저장했다. 이 순서에서는 저장 잠금이나 기존 기록 충돌 후에도 셀에 편집이 남았다. 대상 셀과 기하를 검증하는 기존 로직과 도메인 편집·게시 트랜잭션을 연결했다. 게시에는 검토한 현재 정의 및 기존 기록 상태를 요구한다. 기존과 동일한 기록은 멱등 저장을 허용하고, 다른 내용에는 기존 기록을 보존하며 편집을 원복한다. UI는 성공 뒤에만 캐럿과 문서 보기를 게시한다. 업무 리비전, 탭, 원본 파일 바인딩, 보호와 입력 상태를 적용 전에 확인한다. 레시피 스키마 및 양식 저장 포트는 수정하지 않았다.

신규 독립 표적은 `r11_cell_recording_rolls_back_and_retries_without_crossing_workspaces`다. 기존 HWND 표적 `window::window_form_copy_test::native_cell_recording_replays_in_both_formats_and_rejects_complex_cell`에도 저장 잠금 이후 무변경과 재시도를 추가했다. 재검수할 기존 범위의 필터는 `r11_legacy_v1_reopens_through_macro_and_form_ports_in_both_formats`, `legacy_definition_preview_is_read_only_and_import_is_workspace_scoped`, `native_business_form_menu_saves_only_approved_new_paths`다. 이 후보에서 전체 앱·GUI 링크는 시작하지 않았다.

공식 Windows GNU 257패치 `ccf528d99a449241`의 기존 엔진 및 의존성 캐시를 읽기 전용으로 사용했다. 기준 래퍼와 앱 라이브러리만 격리 출력에 컴파일했다. 첫 시도는 캐시 엔진 파일 이름이 해시 없는 `librhwp.rlib`인 것을 반영한 뒤 해결했다. 기존 v1 표적은 공개 API와 같은 합성 입력을 사용하도록 읽기 테스트의 비공개 경로 헬퍼만 대체해 신규 표적과 하나의 독립 실행 파일에 링크했다. `r11-cell-publication.exe r11_ --test-threads=1 --nocapture`는 종료 0, 2건 통과, 0건 실패였다. 양형식의 공유 잠금 실패, 기존 기록 바이트 보존, 잠금 해제 후 재시도, 다른 업무 격리, 승인과 한 번 Undo, v1 및 일반 업무 양식 재열기를 포함한다. 원시 로그는 `build/r11-cell-publication/targets-final.log`다. 새 HWND 표적은 이번에 컴파일·실행하지 않았다.
