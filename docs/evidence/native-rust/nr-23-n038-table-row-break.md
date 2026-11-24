# NR-23 N038 · 표의 행 단위 쪽 나눔

기준은 `a9741abaf109d03f29804e6949d8295a74478a87`다. 업무 매크로 목록에서 일반 표의 셀 첫 문단을 선택하고, 표 쪽 나눔을 행 단위로 바꾸는 명령 하나를 기록·재생한다. 기존 쪽 나눔 설정과 적용할 행 단위 모드를 모달에서 비교한 뒤 승인한다. 제목 행 수와 반복 제목 설정은 유지한다. 이미 행 단위인 표에서는 새 기록을 만들지 않는다.

기록은 앵커의 단일 표 및 셀 주소, 앵커·셀 원문, 표 기하, 변경 전 쪽 나눔과 제목 행 상태에 묶인다. 승인 후 문서 버전과 업무·정의·기록도 다시 확인한다. G088의 체크포인트를 재사용하여 업무 기록 게시에 실패하면 편집·버전·이력을 원복한다. 스키마 9는 새 명령에만 적용한다. 기존 셀 여백 편집 포트가 HWP를 지원하지 않는 것을 첫 합성 시험에서 확인하여, 두 형식의 기존 표 쪽 나눔 포트로 범위를 결정했다.

## 재현

준비 엔진 `51a97fdb577378f1`의 패치 이름과 SHA-256을 확인한다. Windows GNU 오프라인 의존성으로 래퍼, 앱과 라이브러리를 다시 빌드하고 출력과 임시 프로필을 `build/rhwp-wrap/nr23-n038-row-break`에 분리한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n038-row-break'
& "$out/lib-tests.exe" n038_table_row_break --test-threads=1
if ($LASTEXITCODE -ne 0) { throw 'Failed: n038_table_row_break' }
foreach ($test in 'native_table_row_break_macro_approves_and_replays',
    'native_table_pagination_menu_cancels_applies_and_reopens_both_formats',
    'native_master_position_recording_menu_round_trip',
    'native_cell_recording_replays_in_both_formats_and_rejects_complex_cell') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

라이브러리는 HWP·HWPX 사본 재열기, 단일 Undo, 다른 셀 거절, 파일 교체 거부·동명 기록 원복, 원본·다른 업무·이전 기록 보존을 검사한다. 격리 Win32는 업무 메뉴의 승인·취소·Undo·재생과 기존 표 쪽 나눔·G088·셀 치환 회귀를 검사한다.

Windows GNU 빌드와 위 표적 5개가 통과했다. 실행 기록은 작업 트리의 `build/rhwp-wrap/nr23-n038-row-break/build.log` 및 `run.log`다. 신규 메뉴 시험은 HWPX, 저장·재열기와 원복은 라이브러리 시험에서 HWP·HWPX를 모두 사용했다. 한컴 한글 상호운용은 실행하지 않았다.
