# NR-23 G088 · 별도 프로세스에서 저장 레시피 재생

기준은 `52d5d8d5`다. 기존 업무 메뉴 시험에서 기록한 스키마 8을 같은 격리 업무 프로필의 별도 시험 프로세스에서 읽는다. 자식 프로세스는 HWP 또는 HWPX 원본을 다시 열고 업무 목록에서 재생을 선택한다. 검토 취소 시 위치와 버전이 같고, 승인하면 버전이 한 번 증가한다. 결과를 원본과 같은 형식의 새 경로에 저장해 다시 열고, 대상 구역만 1200에서 2600 HWPUNIT으로 이동했는지 확인한다. Undo 한 번으로 대상 위치를 되돌린다. 부모는 출발 문서의 바이트와 저장 기록도 대조한다.

기존 시험의 두 구역은 동일한 바탕쪽 문구와 원래 가로 위치를 공유한다. 다른 구역을 선택하거나 기록과 다른 문구를 가진 문서를 열면 재생이 거절된다. 범위를 벗어난 입력, 저장 파일 교체 거부, 동명 기록, 다른 업무, 오래된 승인과 복합 바탕쪽은 기존 표적이 다룬다.

## 식별과 검증 한계

`MasterPositionChange`가 저장하는 것은 구역 번호, 변경 전후 가로 위치, 문구 SHA-256이다. 활성 편집기의 승인에는 문서 버전과 호스트가 포함되지만 이 두 값은 저장 기록에 포함되지 않는다. 쪽 번호, 파일 형식, 문서 고유 식별자와 용지 방향도 기록에 없다. 현재 방향의 용지 너비로 입력 및 적용 범위를 검사한다. 너비 조건을 통과하는 다른 문서·형식이라도 구역·문구·위치가 모두 같으면 기록만으로 구별할 수 없다. 이번 시험의 긍정 경로는 각 기록과 동일 형식·동일 대상이다. 서로 다른 동일 문맥 문서의 강제 격리나 같은 구역 안에서 쪽별로 적용하는 기능은 검증 범위에 포함하지 않았다. 제품·스키마와 G088 저장 실패 체크포인트는 그대로다.

## Windows 재현

준비 엔진 `51a97fdb577378f1`의 패치 이름 및 SHA-256을 대조하고 고정 Windows GNU 캐시로 오프라인 빌드한다. 시험과 격리 프로필은 `build/rhwp-wrap/nr23-g088-process-replay`에 분리한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-g088-process-replay'
foreach ($test in 'native_master_position_recording_menu_round_trip',
    'master_position_recipe_guards_source_and_approval_in_both_formats',
    'native_table_row_break_macro_approves_and_replays') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

Windows GNU 오프라인 빌드와 위 표적 3개가 통과했다. 첫 표적의 HWP 및 HWPX 자식 프로세스도 각각 통과했다. 빌드와 실행 로그는 작업 트리의 `build/rhwp-wrap/nr23-g088-process-replay/build.log`와 `run.log`다.
