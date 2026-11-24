# NR-23 R11 · Native v1 업무 정의 및 레시피 검수

기준은 `1fd5fe4f`다. 테스트가 직접 작성한 두 종류의 Native v1 JSON을 사용하는 회귀다. 업무 정의 파일은 실제 v1 가져오기 포트에서 미리 검토하고 업무에 가져온다. 기록 파일은 저장소에서 다시 열어 v1의 `replace`와 `replace_all`을 실행한다. 알 수 없는 명령과 스키마 5에 도입된 배경 명령은 v1에서 거절되는지 확인한다.

선택 치환은 동일 문자열이 같은 문단에 두 개 있어도 기록의 정확한 문단과 바이트 범위만 허용한다. 템플릿 치환은 입력별 0·1·2건을 검토에 표시한다. 명시적으로 승인된 다중 치환은 한 Undo로 복원되며, 변경 전 승인으로 나중 버전을 편집할 수 없다. 업무 양식은 별도 편집기에서 레시피를 준비한다. 필수값 누락, 대상 0건, 두 번째 명령의 기존 문구 불일치 및 미리보기 취소는 사본을 생성하지 않는다. 정상 승인 사본은 HWP·HWPX에서 각각 열어 확인하고 원본과 v1 파일 바이트를 대조한다.

## 편집 경계

`MacroStore`는 파일 읽기·검증·업무별 저장을 담당한다. `BodyReplacementRecipe`와 `DocumentMacro`는 검토·대상 검사 후 `Jueony`의 문서 편집 API를 사용한다. `BusinessForm`은 별도 `Jueony` 인스턴스로 검토하고 승인 뒤 `FileBinding`으로 새 파일에 저장한다. 검수한 모듈에서 엔진 내부를 직접 조작하는 호출은 없었다. 엔진 접근은 앱의 `DocumentEngine` 구현과 `engine/rhwp-wrap`을 통한다. 통합된 G088 저장 실패 원복은 기존 Win32 회귀를 다시 실행한다. 이번 fixture는 Native v1 파일을 다룬다. 브라우저 저장소 전체 이전 및 한컴 한글 상호운용은 별도 범위다.

## Windows 재현

준비 매니페스트의 패치 이름·SHA-256을 확인하고 Windows GNU 캐시로 현재 래퍼·라이브러리·Win32 시험을 빌드한다. 격리 프로필에서 실행한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-r11-v1'
foreach ($filter in 'r11_legacy_v1_reopens_through_macro_and_form_ports_in_both_formats',
    'legacy_definition_preview_is_read_only_and_import_is_workspace_scoped',
    'nr23_file_template_requires_approval_and_protects_the_bound_source_and_destination') {
    & "$out/lib-tests.exe" $filter --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $filter" }
}
foreach ($filter in 'native_master_position_recording_menu_round_trip',
    'native_workspace_body_recipes_keep_names_templates_and_values_isolated',
    'native_business_form_menu_saves_only_approved_new_paths') {
    & "$out/editor.exe" $filter --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $filter" }
}
~~~

Windows GNU 빌드와 라이브러리 표적 3개, Win32 표적 3개가 통과했다. 로그는 작업 트리의 `build/rhwp-wrap/nr23-r11-v1/build.log`, `lib-rerun.log`, `win32.log`에 있다. 제품 소스와 스키마 변경 없이 회귀와 근거를 추가했다.
