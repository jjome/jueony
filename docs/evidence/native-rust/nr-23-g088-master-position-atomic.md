# NR-23 G088 · 바탕쪽 위치 기록의 저장 실패 원복

기준은 `03e358da`다. 위치 변경에는 기존 G057 포트와 엔진 체크포인트를 사용한다. 변경을 준비한 뒤 업무 기록을 원자적으로 게시한다. 게시가 성공하면 문서 버전과 한 번의 Undo를 확정하고 미리보기를 갱신한다. 기록 저장이 실패하면 체크포인트를 복원해 기존 버전, 캐럿 및 Undo/Redo를 보존한다.

새 기록 버튼은 업무별 쓰기 잠금 안에서 이름을 확보한다. 승인 직후 확인을 통과했더라도 같은 이름에 동일한 레시피가 먼저 기록됐으면 후속 쓰기를 거절한다. 저장 스키마와 기존 호출자의 멱등 저장은 유지한다.

## 격리 Windows 재현

준비 엔진 매니페스트의 패치 이름과 SHA-256을 확인하고 기존 Windows GNU 의존성 캐시로 현재 래퍼와 편집기를 다시 빌드한다. 작업 트리 내 임시 프로필에서 다음 표적을 실행한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-g088-record-atomic'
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

HWP·HWPX에서 파일 읽기는 허용하고 교체만 차단하는 Win32 공유 모드로 게시 실패를 만든다. 복구 안내, 캐럿·버전·위치, 파일 바이트와 기존 Undo/Redo를 확인한다. 먼저 기록이 게시된 뒤 후속 승인이 같은 이름으로 게시를 시도하는 순서는 편집기와 실제 저장소에 직접 전달한다. 승인·취소, 새 사본 재열기와 업무 간 격리는 기존 Win32 메뉴에서 확인한다. 프로세스 강제 종료나 재부팅을 수반하는 복구는 범위 밖이다.

Windows GNU 빌드와 위 표적 여섯 개가 통과했다. 작업 트리의 `build/rhwp-wrap/nr23-g088-record-atomic/build.log`와 `win32.log`에 결과를 남겼다.
