# NR-23 G088 · 바탕쪽 위치 검토와 실행 승인 범위

기준은 `57d8006c00e8b16fb3ef9f41297d2090a333b1fd`다. 화면에서 만드는 바탕쪽 위치 승인에 검토 당시의 문서 버전·본문 위치 및 현재 편집 형식을 묶었다. 명령 실행 시 현재 화면과 다시 일치해야 하며, 도메인 승인도 기존처럼 편집기 호스트와 문서 ID·리비전을 검증한다. 사용자가 새 위치를 입력하는 사이 형식이 바뀌면 비교 모달을 만들기 전에 그 요청을 거절한다.

저장된 스키마 8은 계속 구역 번호·문구 지문·이전 위치를 담는다. 동일 문맥의 다른 문서나 형식에도 그 대상에서 새 검토·승인을 만들면 기존과 같이 실행할 수 있다. 승인 객체는 검토 도중 문서나 형식이 교체되는 실수를 막으며, 저장 레시피에 영구 문서 ID나 원본 형식 제한을 추가하지 않는다. 문서별 템플릿 재사용 계약과 기록 저장 실패 원복은 유지한다.

## Windows 재현

준비 엔진 `51a97fdb577378f1`의 패치 이름과 SHA-256을 대조하고, 기존 오프라인 의존성에서 Windows GNU 시험 바이너리를 재빌드한다. 출력과 임시 사용자 프로필을 `build/rhwp-wrap/nr23-g088-approval-format`에 분리한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-g088-approval-format'
foreach ($test in 'master_position_approval_rejects_format_switch_and_other_document',
    'native_master_position_recording_menu_round_trip',
    'master_position_recipe_guards_source_and_approval_in_both_formats') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

새 표적은 HWP↔HWPX를 양방향으로 시험한다. 문서 ID·리비전과 위치를 그대로 두고 편집 형식만 바꾼 상황을 시험 포트에서 만들며, 같은 문구와 위치가 든 별도 문서를 열었을 때도 기존 승인을 거절하고 Undo 이력이 생기지 않는지 확인한다. 이후 다른 형식에서 같은 레시피를 새로 검토하고 승인하면 한 번 적용되고 Undo 한 번으로 복구되는지 검사한다. 기존 메뉴 표적은 저장·재열기, 자식 프로세스, 권한 오류 원복과 업무 격리를 다시 검증한다.

Windows GNU 오프라인 빌드와 위 표적 3개가 통과했다. HWP 및 HWPX 자식 프로세스도 각각 통과했다. 실행 로그는 `build/rhwp-wrap/nr23-g088-approval-format/build.log`와 `run.log`다.
