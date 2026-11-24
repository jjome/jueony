# NR-23 N039 · 한 일반 문단의 명시 스타일 기록

기준은 `75bf17b0`이다. 기존 문단 스타일 적용 포트로 일반 본문 문단 한 개의 스타일을 적용한다. 시험에는 기본 `본문` 스타일을 선택한다. 후보의 명시 ID·이름과 대상 문단 주소·원문, 이전 스타일 ID·이름 및 정렬을 대조한다. 승인은 편집기·문서·리비전에 묶는다. 바뀐 문단, 일치하지 않는 이름, 같은 스타일 및 오래된 승인은 거절한다. 동일 ID와 이름의 스타일이 다른 내부 리소스를 참조하는지까지는 검사하지 않는다.

새 명령만 스키마 11을 사용한다. 기존 G088 편집 체크포인트와 업무별 원자 저장으로, 기록 파일 교체가 거부되면 변경과 이력을 원복한다. 사본은 기존 업무 양식 포트가 명시 승인 후 원본과 같은 형식의 새 경로에 저장한다. 키 입력 감시, N013 단축키 설정 및 새 Win32 메뉴는 범위에 포함하지 않았다.

## Windows 재현

고정 준비 엔진 `51a97fdb577378f1`의 패치 이름과 SHA-256을 대조하고, Windows GNU 의존성 캐시로 오프라인 빌드한다. 합성 HWP·HWPX와 임시 프로필을 사용한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-style'
foreach ($test in 'n039_explicit_paragraph_style_recording',
    'n038_table_row_break_records_and_replays_atomically',
    'n038_single_inline_png_resize_recipe') {
    & "$out/lib-tests.exe" $test --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
& "$out/editor.exe" native_master_position_recording_menu_round_trip --include-ignored --test-threads=1
~~~

문단 시험은 양형식에서 승인 취소, 업무 격리, 이름과 주소 불일치, 저장 파일 교체 거부와 이력 보존, 승인 후 단일 Undo, 기존 스키마 기록의 로딩, 원본과 별도 승인 사본 재열기를 확인한다. N038 표·PNG 및 기존 G088 원복은 별도 회귀에서 실행한다. 정규 설치 및 한컴 한글은 검사 범위 밖이다.

Windows GNU 오프라인 빌드와 위 표적 4개가 통과했다. 빌드 및 실행 로그는 `build/rhwp-wrap/nr23-n039-style/build.log`와 `run.log`다.
