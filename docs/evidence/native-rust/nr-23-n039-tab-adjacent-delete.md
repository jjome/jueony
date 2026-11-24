# NR-23 N039 · 기존 본문 탭의 양옆 한 문자 삭제

기준은 `895a9c00291170a6191ed9154c033e648a58ac09`다. 현재 업무 메뉴의 본문 선택 치환에서 기존 탭 왼쪽 또는 오른쪽의 일반 문자 한 개를 선택하고 빈 값으로 바꾸는 명시 기록을 검증한다. 정확한 문단 주소·바이트 범위·이전 문단 원문을 확인하는 기존 스키마 1 기록을 사용한다. 템플릿에 탭을 입력하거나 탭 자체를 선택해 지우는 경로, 빈 캐럿에서의 입력 녹화와 여러 문단은 본 시험 범위 밖이다.

합성 HWPX에 탭을 작성하고 각각 HWP·HWPX로 저장한 뒤 격리 Win32에서 실제 매크로 목록을 통해 기록과 재생을 실행한다. 기존 원문이 바뀌면 승인 없이 거절한다. 사본에서 탭 문자와 양옆에 남은 굵게·기울임 서식을 대조한다. 기존 탭 문자가 있는 문단에 대한 탭 설정 편집 포트는 조회에서 Unsupported를 반환할 수 있다. 이 경우 전후 조회 결과의 일치만 확인하며 설정 값 자체의 일치를 주장하지 않는다. 한 번의 Undo, 원본과 기존 레시피 보존, 업무별 동명 정의 경계를 확인한다. 제품 코드에는 변경이 없다.

## 재현

공식 준비 엔진 `14adbbf83c779371`의 255개 패치 이름과 SHA-256을 체크아웃과 대조한다. 기존 Windows GNU 캐시로 편집기 시험 바이너리만 빌드한다. 시험은 합성 문서와 작업 트리 임시 프로필을 사용한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-tab-adjacent'
foreach ($test in 'native_tab_adjacent_single_delete_keeps_tab_and_character_format',
    'native_workspace_body_recipes_keep_names_templates_and_values_isolated',
    'native_paragraph_tab_dialog_preserves_caret_and_neighbor_in_both_formats') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

공식 엔진 캐시의 Windows GNU 표적을 사용했고, 마지막 실행에서 위 Win32 시험 3개가 모두 통과했다. 기존 탭을 가진 시료는 검색 위치 확인에서 지원 제한이 있어, 다른 시험과 같은 본문 캐럿·선택 경로로 해당 바이트 한 글자를 선택했다. 최초 시도와 최종 실행은 각각 `build/rhwp-wrap/nr23-n039-tab-adjacent/run.log`·`rerun.log`와 `final.log`에 있다. 최종 빌드 기록은 `final-build.log`다. 전체 Cargo 또는 정규 릴리스 빌드는 시작하지 않았다.
