# NR-23 N039 · 두 문단 붙여넣기 승인 증거 대조

기준은 `47baa048922e73b448acf3af8d35a5b032a16133`이다. 기존 마지막 문단 Win32 회귀에서 합성 HWP·HWPX의 폐기 사본을 각각 편집하고 같은 형식으로 다시 연다. 두 결과 문단의 원문, 저장된 기본 문단 스타일과 첫 글자 굵기·기울임을 검토 증거로 읽는다. 실제 일반 붙여넣기 사본에서도 같은 결과를 대조한다. 테스트는 별도 편집기에서 원문을 유지한 채 첫 문자의 굵기를 바꾸고 재열어, 서식 불일치가 있는 사본이 게시되지 않는 것을 확인한다.

`stored_paragraph_style_basics`는 이름·ID·정렬·글자 크기·굵기·기울임을 읽는다. `match_paragraph_style_basics`는 같은 이름·속성·글꼴을 찾는 검증 조회다. 두 포트 모두 문단 방향이나 결과 문단 전체의 서식 검증을 제공하지 않는다. G088의 체크포인트는 기록 게시 콜백 오류에 복원한다. 구조 편집 직후 검증 오류를 편집 콜백에서 반환했을 때 비교·복원까지 보장하는 공개 적용 경로는 확인되지 않았다. 따라서 활성 문서의 원문·기록·Undo/Redo 원복을 주장할 수 없으며 새 레시피를 보류했다. 기존 스키마 1과 일반 붙여넣기는 그대로다.

## 재현

공식 255패치 엔진 `14adbbf83c779371`과 Windows GNU 캐시로 격리 하니스만 빌드한다. 합성 문서와 작업 트리 안 임시 프로필을 사용한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-atomic-paste'
foreach ($test in 'native_final_paragraph_two_line_paste_is_not_a_single_range_recording',
    'native_reverse_body_span_paste_and_focus_loss_roundtrip_both_formats',
    'native_master_position_recording_menu_round_trip') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

기존 캐시로 Windows GNU 표적 바이너리를 빌드했고 위 세 시험이 통과했다. 로그는 `build/rhwp-wrap/nr23-n039-atomic-paste/build.log`와 `run.log`다. 전체 Cargo 빌드는 실행하지 않았다.
