# NR-23 N039 · 문단 가운데 정렬의 명시 녹화 경계

기준은 `60d80fcdb9aec65e1b85d319c18617d4e5c1bb2e`다. 기존 문단 가운데 정렬 한 가지를 선택했다. 편집 메뉴의 수동 정렬은 활성 문단을 한 번 편집한다. 같은 작업을 업무 매크로 메뉴에서 녹화하는 경우에는 검토를 승인한 뒤 스키마 7로 기록되며, 녹화 자체는 활성 문서의 버전을 바꾸지 않는다. 임의 편집 명령을 수집하는 경로를 추가하지 않았다.

격리 Win32 시험은 합성 HWP와 HWPX에서 수동 가운데 정렬 직후 업무 기록이 없는지 확인한다. 이후 명시 녹화 취소와 승인, 동일 이름을 등록한 별도 업무에서의 기록 미노출과 재생 거절, 다른 문단·탭·오래된 리비전 거절을 검증한다. 정상 재생 후 같은 형식의 새 사본을 열어 정렬을 읽는다. 한 번의 Undo만 생기며 원본과 저장된 기록의 바이트를 대조한다. 새 사본 경로는 시험에서 저장 API로 지정한다.

## 재현

준비 엔진 `51a97fdb577378f1`과 체크아웃의 패치 이름 및 SHA-256을 비교한 뒤 고정 Windows GNU 캐시에서 앱 및 시험을 오프라인 빌드한다. 출력은 `build/rhwp-wrap/nr23-n039-explicit-center`에 분리하고 작업 트리의 임시 프로필에서 실행한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-explicit-center'
foreach ($test in 'native_center_paragraph_recipe_replays_with_one_undo',
    'native_png_resize_macro_menu_preserves_picture_and_history',
    'native_table_row_break_macro_approves_and_replays',
    'native_master_position_recording_menu_round_trip') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

표·PNG 레시피와 G088 기록 실패 원복은 기존 Win32 시험으로 확인한다. 제품 코드와 공용 스키마 변경 없이 경계 회귀를 추가했다. 정규 설치 프로필과 한컴 한글 상호운용은 검사 범위 밖이다.

Windows GNU 오프라인 빌드와 위 표적 4개가 통과했다. 로그는 작업 트리의 `build/rhwp-wrap/nr23-n039-explicit-center/build.log` 및 `run.log`에 남겼다.
