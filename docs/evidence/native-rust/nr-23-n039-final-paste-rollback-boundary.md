# NR-23 N039 · 두 줄 붙여넣기 결과 불일치와 원복 경계

기준은 `2ed35d81fa52a1a9eabf9a7c2a52a42aa5cf96b3`다. 기존 마지막 문단 붙여넣기 시험에 별도 편집기의 사본 검증을 추가했다. 합성 HWP·HWPX를 각각 열어 두 줄을 삽입하고, 두 결과 문단의 원문과 기존 문자의 기본 굵기·기울임을 읽는다. 같은 형식으로 인코딩해 다시 열고 둘째 문단의 예상값 불일치를 주입한다. 거절된 사본은 저장하지 않으며 원본 바이트·활성 편집기의 문단과 Undo 이력이 그대로인지 확인한다. 일반 붙여넣기의 단일 Undo와 스키마 1 줄바꿈 거절은 같은 시험의 기존 부분에서 검증한다.

G088의 기록 게시 실패 원복은 별도 기존 시험으로 점검한다. `publish_recorded_edit`의 체크포인트는 게시 오류에는 복원하지만 편집 콜백 오류에는 복원하지 않는다. 따라서 구조 편집이 성공한 뒤 결과 검증이 실패하는 경로를 활성 편집기에 연결하려면, 결과 검증을 포함하는 원자 단위에서 별도 복원이 필요하다. 두 결과 문단 방향과 승인 지문을 비교하는 공용 포트도 확인되지 않았다. 이번 검증은 격리 사본을 폐기하는 경계를 증명한다. 활성 문서의 편집 후 실패 시 기존 기록·Redo까지 복원하는 새 승인 레시피는 보류했다. 제품 코드와 기존 스키마는 그대로다.

## 재현

공식 준비 엔진 `14adbbf83c779371`의 255개 패치를 대조하고 기존 Windows GNU 엔진 캐시로 표적 하니스를 빌드한다. 합성 파일과 작업 트리 안 임시 프로필을 사용한다.

~~~powershell
$out = 'build/rhwp-wrap/nr23-n039-paste-rollback'
foreach ($test in 'native_final_paragraph_two_line_paste_is_not_a_single_range_recording',
    'native_reverse_body_span_paste_and_focus_loss_roundtrip_both_formats',
    'native_master_position_recording_menu_round_trip') {
    & "$out/editor.exe" $test --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw "Failed: $test" }
}
~~~

공식 Windows GNU 캐시 빌드와 위 표적 세 개가 통과했다. 로그는 `build/rhwp-wrap/nr23-n039-paste-rollback/build.log`와 `run.log`다. 전체 Cargo 빌드는 실행하지 않았다.
