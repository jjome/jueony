# NR-23 G088 · 업무 매크로 메뉴의 바탕쪽 위치

기준은 `3e351ad4`다. 업무의 저장된 반복 치환 목록에 바탕쪽 위치 기록과 기록 실행을 연결한다. 기존 업무 정의의 이름으로 기록하며 스키마 8의 기존 레시피를 그대로 사용한다. 입력과 재생은 기존 G057이 허용하는 양쪽 공통 한 줄 바탕쪽을 현재 구역에서 선택한다. 승인 창은 구역과 가로 위치의 변경 전후를 HWPUNIT으로 표시한다.

취소하면 편집과 기록 저장을 하지 않는다. 이름에 기존 기록이 있으면 새 기록을 거절한다. 재생 시 선택한 이름에 기록이 없거나 현재 구역·원문·위치가 기록과 다르면 승인을 열지 않는다. 승인 직후 업무, 선택한 정의, 저장 기록과 문서 선택을 다시 검사한다. 기록 도중 저장소 오류나 재검사 이후의 경합으로 저장이 실패하면 적용된 위치와 저장 실패를 알린다. 이 경우 편집은 Undo로 복구할 수 있다.

## 격리 Windows 재현

Rust 1.93.1 Windows GNU와 준비된 엔진·의존성 캐시를 사용한다. 출력은 `build/rhwp-wrap/nr23-g088-master-menu`에 분리한다. 합성 HWP·HWPX와 격리 업무 프로필에서 다음 표적을 실행한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-g088-master-menu'
foreach ($filter in 'native_master_position_recording_menu_round_trip',
    'master_position_recipe_guards_source_and_approval_in_both_formats',
    'master_page_menu_edits_moves_and_removes_one_line_in_both_formats',
    'native_background_recording_menu_round_trip',
    'native_blank_table_recipe_creates_one_undoable_table',
    'native_cell_recording_replays_in_both_formats_and_rejects_complex_cell') {
    & "$out/editor.exe" $filter --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $filter" }
}
~~~

실제 Win32 업무 목록 및 모달에서 입력, 전후 표시, 승인 취소, 범위·구역·이름·원문 거절 및 업무 격리를 검수한다. 승인 결과는 별도 경로에 저장해 재열고, 단일 Undo 및 원본·기록 바이트 보존을 확인한다. 저장 경로는 시험에서 편집기 저장 API로 지정한다.

Windows GNU 캐시 빌드와 위 표적 6개가 통과했다. 작업 트리의 `build/rhwp-wrap/nr23-g088-master-menu/build.log` 및 `win32.log`에 결과를 남겼다.
