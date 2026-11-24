# NR-23 N039 · 기존 탭 양옆의 한 문자 입력과 명시 녹화 경계

기준은 `dd2b6e79be4f8e855d78541e0b787e6bb6ecafbe`다. 앞서 검증한 탭 양옆 삭제 시료를 그대로 사용한다. 실 Win32 창에서 빈 캐럿을 탭 바로 왼쪽 또는 오른쪽에 두고 `WM_CHAR`로 일반 문자 하나를 입력한다. HWP와 HWPX 사본을 같은 형식으로 저장하고 다시 열어 탭 및 양쪽 표지 문자의 굵게·기울임을 확인한다. 원본 바이트와 단일 Undo를 확인한다.

기존 업무 메뉴의 본문 선택 녹화와 재생에는 비어 있지 않은 선택이 필요하다. 빈 캐럿에서는 승인 창을 열기 전에 요청을 거절하며, 문서나 업무 정의를 변경하지 않는다. 별도로 기존 공용 도메인 `DocumentMacro::record_replace`는 길이가 0인 바이트 범위를 스키마 1에 저장할 수 있고, `DocumentMacro::replay`는 원문 전체가 일치하는 사본에서 해당 위치에 삽입한다. 문단의 다른 한 글자만 바뀌어도 사본 재생을 거절한다. 이 도메인 경로는 Win32 선택 기반 녹화의 빈 캐럿 제약을 바꾸지 않는다. 이번 변경은 테스트와 근거다.

## 재현

정식 준비 엔진 `14adbbf83c779371`의 패치 255개 이름과 SHA-256을 확인하고, 기존 Windows GNU 캐시와 동일한 시험 기능 플래그로 하나의 Win32 하니스를 재빌드한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-tab-input'
foreach ($test in 'native_tab_adjacent_single_delete_keeps_tab_and_character_format',
    'native_workspace_body_recipes_keep_names_templates_and_values_isolated',
    'native_paragraph_tab_dialog_preserves_caret_and_neighbor_in_both_formats') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

첫 표적에 새 입력 경계와 기존 삭제 회귀가 함께 있다. 합성 파일·임시 프로필을 사용한다. 입력 녹화용 새 승인 UI, 복수 문단, 개체, 외부 모델과 한컴 한글 상호운용은 범위 밖이다.

Windows GNU 캐시 빌드 1회와 Win32 표적 3개가 통과했다. 로그는 `build/rhwp-wrap/nr23-n039-tab-input/build.log`와 `run.log`다.
