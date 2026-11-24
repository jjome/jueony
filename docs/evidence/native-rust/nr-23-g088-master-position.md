# NR-23 G088 · 한 줄 바탕쪽 가로 위치 레시피

기준 `f12901ef`의 G057 편집 포트를 재사용한다. 기본 양쪽 공통 바탕쪽 한 줄의 HWPUNIT 가로 위치를 한 구역에 적용한다. 실행 전 구역 인덱스, 원래 위치와 문구의 SHA-256을 대조한다. 여러 줄 또는 지원 밖 바탕쪽의 판정과 실제 적용·원복은 G057 포트가 담당한다. 이 레시피는 승인 시 확정된 정수 위치를 기록한다. 부호 없는 값 중 현재 방향의 용지 너비 미만과 엔진 정수 범위만 허용한다. 기존 위치와 같은 값은 기록하지 않는다.

`MasterPositionProposal`에서 변경 전후를 검토한 후 명시 승인을 생성한다. 승인 시 문서 버전과 호스트를 고정한다. 저장된 레시피의 활성 편집기 적용에는 다시 승인해야 한다. 기존 일반 레시피의 사본용 스테이징은 별도 편집기에서 실행한다. 스키마 8은 가로 위치 명령에만 필요하다. 기존 1–7의 명령별 버전과 스키마 매핑은 유지한다. 공유 Window 및 매크로 메뉴 등록은 변경하지 않았다.

## Windows 표적

고정 엔진 준비 매니페스트와 체크아웃의 패치 SHA-256을 대조한 뒤 기존 Windows GNU 의존성 캐시에서 래퍼와 테스트 바이너리를 worktree 출력에 다시 빌드한다. 합성 문서와 임시 프로필을 사용한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-g088-master'
foreach ($filter in 'master_position_recipe_guards_source_and_approval_in_both_formats',
    'master_page_menu_edits_moves_and_removes_one_line_in_both_formats',
    'native_background_recording_menu_round_trip',
    'native_blank_table_recipe_creates_one_undoable_table',
    'native_cell_recording_replays_in_both_formats_and_rejects_complex_cell') {
    & "$out/editor.exe" $filter --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $filter" }
}
~~~

G088 표적은 명시 승인, 다른 구역·문구·기존 위치·오래된 요청·복합 바탕쪽 거절과 양형식 저장 재열기, 한 번의 Undo/Redo, 원본 바이트와 이전 기록 값 보존을 검수한다. G057에서 제공하는 편집 메뉴 흐름은 기존 별도 표적으로 실행한다.

Rust 1.93.1 Windows GNU 빌드와 위 5개 표적이 통과했다. 준비 매니페스트는 base `1a76570e833917d15817415a53c09ad61ab3203f`, source `51a97fdb577378f1`로 254개 패치가 일치했다. 작업 트리의 `build/rhwp-wrap/nr23-g088-master/build.log`와 `win32.log`에 실행 결과를 남겼다. 새 레시피 소비자 메뉴와 한컴 한글 상호운용은 실행 범위에 포함하지 않았다.
