# NR-23 N038 · 제목 행 반복의 Win32 업무 메뉴

기준은 `5859b1ee`다. 업무 정의에서 제목 행 반복을 기록하거나 재생한다. 현재 표의 선택 셀, 쪽 나눔 방식, 제목 행 수 및 변경 전후 반복 여부를 비교 창에 표시한다. 승인 뒤 현재 업무, 정의와 저장 기록, 문서 탭·형식·버전 및 셀을 다시 확인한다. 기존 제목 행이 있고 행 단위 쪽 나눔을 사용하며 반복이 꺼진 표에서만 스키마 12를 새로 기록할 수 있다. 스키마 9의 표 쪽 나눔과 11의 문단 스타일은 기존 경로를 사용한다. 기록 파일 게시 실패는 기존 체크포인트에서 편집을 복구한다.

## 격리 Windows 재현

공식 준비 엔진 `14adbbf83c779371`의 255개 패치와 체크아웃의 SHA-256을 대조했다. 기존 Windows GNU 엔진·의존성 캐시를 사용하고 현재 래퍼·편집기 시험 바이너리만 다시 컴파일한다. 작업 트리 안에 출력과 임시 프로필을 둔다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n038-heading-menu'
foreach ($test in 'native_heading_repeat_macro_menu_preserves_table_and_history',
    'native_table_row_break_macro_approves_and_replays',
    'native_paragraph_style_macro_menu_reviews_and_replays',
    'native_master_position_recording_menu_round_trip') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

합성 HWP·HWPX에서 직접 Win32 메뉴와 검토 모달을 구동한다. 전후 표시, 기록·재생 취소, 다른 셀·제목 행 개수 변경 거절, 파일 교체 거부에 따른 기록·편집 원복, 단일 Undo, 같은 형식 별도 사본 재열기를 검증한다. 새 경로는 저장 API에서 지정하며 설치 패키지와 한컴 한글은 실행 범위 밖이다.

공식 엔진 캐시로 Windows GNU 표적을 빌드했고 위 격리 Win32 표적 4개가 모두 통과했다. 전체 Cargo 빌드는 실행하지 않았다. 결과는 `build/rhwp-wrap/nr23-n038-heading-menu/build.log`와 `run.log`에 있다.
