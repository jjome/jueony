# NR-23 N038 · Rectangle 글상자 단색 채우기 의존성 검수

기준은 `1dc5f9e9`다. 고정 기준의 Win32 메뉴와 편집 명령, `Jueony`, `DocumentEngine` 및 `rhwp-wrap` 호출을 대조했다. Win32 `EditTextBox`는 선택한 글상자의 마지막 문단 텍스트를 편집한다. `PageBasicRectangle.fill`은 렌더링에 사용하는 읽기 값이다. `objects.rs`가 레이아웃에서 ID·경계·채움·윤곽을 투영하며, 이 값으로 문서 채움을 변경하는 공용 메서드는 없다. 문단 단색 채움과 구역 배경은 다른 대상의 기능이다.

요청한 레시피의 선행 조건은 회전 없는 직접 root Rectangle 글상자의 단색 채움을 바꾸는 수동 메뉴와 공용 편집 포트다. 이 기준에서는 해당 포트를 찾지 못했다. 기존 포트를 재사용하는 범위를 유지해 제품 코드, 엔진 및 스키마를 변경하지 않았다. 수동 포트가 합류한 뒤 개체의 주소와 쪽, 정확한 내용·서식·기존 채움의 대조 및 저장 실패 원복을 추가 검증해야 한다.

## 고정 입력과 Windows 범위

공식 준비 엔진 `14adbbf83c779371`의 255개 패치를 사용한다. 검증 로그의 출력 위치는 `build/rhwp-wrap/nr23-n038-textbox-fill-audit`다. 기존 Rectangle 화면 투영, 글상자 텍스트 편집, G088 업무 기록 원복은 독립 회귀다. 이 시험으로 Rectangle 채우기 기록·재생의 동작을 입증할 수는 없다.

## 대체 범위 · 기존 제목 행 반복 켜기

공식 엔진의 범용 set_shape_properties_native는 fillType·fillBgColor를 받는다. 그러나 채움 키만 보내도 Rectangle의 x_coords와 y_coords를 현재 너비·높이로 무조건 다시 쓰며, 일반 편집용 rhwp-wrap 경로에서 이 메서드를 호출하는 기존 제한 포트도 없다. 채움만 바꾸는 계약을 충족하려면 좌표·변환·원시 레코드를 보존하는 별도 경계와 양형식 증거가 필요해 표 쪽 나눔 포트로 전환했다. 행 단위로 이미 나뉘며 제목 행이 지정된 일반 표에서 반복 플래그 한 개만 켠다. 스키마 12는 이 명령에만 사용한다. 기존 N038 행 나눔과 같은 표·셀, 문구·기하 및 기존 설정을 비교하고, G088과 같은 승인 및 기록 오류 체크포인트를 사용한다. 다른 셀과 오래된 승인, 제목 행이 없는 표를 거절한다. 새 UI나 엔진 변경은 없다.

`n038_heading_repeat_records_only_existing_headings_and_rolls_back`은 합성 HWP/HWPX에서 승인 취소, 기록 파일 교체 거부, 업무 격리, 한 Undo와 같은 형식의 승인 사본 재열기를 검증한다. 제목 행 수·쪽 나눔 모드와 원본 바이트 및 기존 기록을 대조한다. 공식 준비 입력과의 대조는 `pin.log`, `engine.log`에 남긴다.

~~~powershell
pwsh -NoProfile -File build/rhwp-wrap/nr23-n038-textbox-fill-audit/test-recipes.ps1
~~~

## 실제 실행 결과

공식 255패치 릴리스의 기존 의존성 캐시로 현재 래퍼·에디터·라이브러리 표적을 Windows GNU에서 재빌드했다. 새 Cargo 타깃의 중복 빌드는 중단했다. 준비 입력 비교는 패치 255개와 엔진 파일 2,117개가 일치했다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n038-textbox-fill-audit'
& "$out/lib-tests.exe" n038_heading_repeat_records_only_existing_headings --test-threads=1
& "$out/lib-tests.exe" n038_table_row_break_records_and_replays_atomically --test-threads=1
foreach ($test in 'native_basic_rectangle_paints_owner_bounds_in_both_formats',
    'native_selected_textbox_modal_recovers_both_formats',
    'native_master_position_recording_menu_round_trip',
    'native_table_pagination_menu_cancels_applies_and_reopens_both_formats') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

위 표적 6개가 통과했다. 실행 로그는 `build-exact-cache.log`, `recipe.log`, `run.log`다. 새 제목 행 반복은 라이브러리와 승인 사본에서 검증했고, 기존 표 쪽 나눔은 실제 Win32 메뉴에서 검증했다.
