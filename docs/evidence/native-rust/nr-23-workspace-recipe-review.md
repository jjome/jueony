# G087 업무 메뉴 교차 검수

기준은 f7568482다. 제품 코드는 그대로 두고 격리 프로필의 Win32 시험을 추가했다. 서로 다른 두 업무에 같은 이름의 상이한 본문 치환 정의를 저장하고, 한 업무에 다른 이름으로 치환 템플릿을 복제한다. 실제 메뉴에서 이름이 같은 정의를 업무별로 실행하고, 복제한 정의의 일치 대상이 이미 바뀐 경우를 검사한다.

합성 HWP·HWPX에서 필수 변수 누락과 검토 취소, 치환 결과 0건, 잘못된 원문 범위, 동일 업무 동명 충돌이 편집이나 정의 변경을 일으키지 않는지 확인한다. 승인된 정상 실행의 Undo·Redo, 별도 결과 저장·재열기, 원본과 두 업무 정의 파일 및 이전 기록 스냅샷의 바이트 보존을 대조한다.

## Windows GNU 표적

```powershell
$out = 'build/rhwp-wrap/nr23-g087-review'
foreach ($filter in 'native_workspace_body_recipes_keep_names_templates_and_values_isolated',
    'native_cell_recording_replays_in_both_formats_and_rejects_complex_cell',
    'native_blank_table_recipe_creates_one_undoable_table', 'nr23_win32',
    'native_background_recording_menu_round_trip', 'native_center_paragraph_recipe_replays_with_one_undo') {
    & "$out/window-tests.exe" $filter --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $filter" }
}
```

같은 바이너리에서 기존 본문·구역·셀·표 메뉴 표적을 구동한다. 빌드 및 실행 로그는 같은 폴더의 build.log와 desktop.log다. 합성 데이터와 임시 프로필을 사용한다. 설치 패키지 및 기관 자료는 검사하지 않는다.
Windows GNU 빌드와 위 표적 6개가 모두 통과했다.
