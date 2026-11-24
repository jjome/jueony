# NR-23 N038 · 단일 인라인 PNG 크기의 Win32 업무 메뉴

기준은 `ed408191`이다. 업무 매크로 목록의 `PNG 크기 기록`과 `PNG 크기 기록 실행`이 통합된 스키마 10 레시피를 사용한다. 한 쪽에서 선택한 단일 인라인 PNG만 지원한다. 검토 화면은 실제 너비와 높이의 변경 전후를 HWPUNIT으로 표시한다. 승인 직후 현재 탭·형식·선택 그림·문서 버전과 업무 정의 및 저장 레시피를 다시 확인한다. 업무 기록을 게시하지 못하면 기존 체크포인트로 원복한다. 기존 표 행 나눔과 G088 메뉴 및 스키마 번호는 유지한다.

준비 엔진 `51a97fdb577378f1`의 패치 이름과 SHA-256을 대조한 뒤 Windows GNU 캐시로 현재 래퍼와 시험 바이너리를 오프라인 빌드한다. 합성 HWP와 HWPX, 작업 트리의 임시 프로필에서 실행한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n038-png-menu'
foreach ($test in 'native_png_resize_macro_menu_preserves_picture_and_history',
    'native_table_row_break_macro_approves_and_replays',
    'native_master_position_recording_menu_round_trip') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

격리 Win32 메뉴에서 기록·실행 각각의 승인 취소, 변경 전후 표시, 파일 교체가 거부될 때의 기록 바이트와 편집 버전 보존, 저장 승인, 같은 형식의 별도 사본 재열기, 그림·원본 바이트 보존 및 한 번의 Undo를 확인한다. 사본 경로는 시험에서 저장 API에 전달한다. 정규 설치의 프로필 게시 조건과 한컴 한글 상호운용은 재검사하지 않는다.

Windows GNU 오프라인 빌드와 위 Win32 표적 3개가 통과했다. 로그는 `build/rhwp-wrap/nr23-n038-png-menu/build.log`와 `run.log`다.
