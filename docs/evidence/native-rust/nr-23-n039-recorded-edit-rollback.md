# NR-23 N039 · 두 줄 붙여넣기 편집 오류 원복

기준은 `4aa5ec852bf71b413365c82cd7752783603e024d`다. G088의 기록 편집은 콜백 오류가 발생해도 기록 게시 실패에 쓰는 기존 체크포인트를 복원한다. 원래 콜백 오류를 반환하며 기록 게시 콜백은 실행하지 않는다.

Windows GNU 라이브러리 표적은 준비 엔진 `14adbbf83c779371`의 기존 오프라인 캐시로 링크했다. 시험은 메모리의 합성 HWP·HWPX 입력에서 유니코드 마지막 문단에 두 줄을 붙인 직후 오류를 주입한다. 활성 문서의 직렬화 바이트, 첫 페이지 레이아웃, 리비전과 기존 Undo/Redo를 검사한다. 성공 분기는 한 번의 리비전 증가, 정확히 한 번의 Undo 및 Redo를 검사한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-atomic-rollback'
& "$out/lib-tests.exe" recorded_edit_rolls_back_post_paste_validation_error --test-threads=1
& "$out/lib-tests.exe" macro_store::tests --test-threads=1
& "$out/lib-tests.exe" body_paste_replaces_a_reverse_selection_and_round_trips_history --test-threads=1
~~~

차례로 1 통과, 14 통과와 Windows junction 권한이 필요한 시험 1 제외, 1 통과였다. 격리 작업트리의 위 경로에 `build.ps1`, `build.log`, `run.log`를 남겼다.

이번 표적은 성공 결과의 스타일·문단 방향이나 새 프로세스 재열기를 명시적으로 대조하지 않는다. 실패 시험은 기록 게시 콜백의 미호출을 확인하며 실제 기록 파일을 생성하지 않는다. 일반 승인 메뉴와 스키마는 변경하지 않았다.
