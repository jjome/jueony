# NR-21 N032/R10 · 편집 확정 뒤 작업 기록 쓰기 실패

기준 `775e375e293884f5682fc463823bf07988fbf219`. N032 읽기 메뉴는 첫 HTTP 503 이후 별도 승인으로 읽기를 한 번 재계획한다. 이미 게시된 초안의 별도 파일 저장 실패에 대해서는 기존 회귀가 완료 메시지 재전달 뒤 초안과 저장 대상을 보존하는지 검사한다. 이번 후보는 별개의 작업 기록 실패를 다룬다.

HWP·HWPX에서 기존 후보 메뉴와 합성 localhost 응답을 사용한다. 사용자가 본문 교체를 승인하고, 실제 소유 HWND의 **실행 요약 저장** 창이 나타났을 때 격리 업무 저장소의 writer 잠금을 다른 파일 핸들에 잡은 뒤 저장에 동의한다. 제품의 append 단계가 실패했다는 안내와 기존 활동 행 수 보존을 확인한다. 잠금을 해제한 뒤 같은 편집 메시지와 작업 완료 타이머를 다시 전달해 새 연결·편집·요약 창·활동 행이 생기지 않고 리비전이 유지되는지 검사한다. 동형식 사본 재열기, 원본 바이트, 단일 Undo 및 추가 Undo 무효는 기존 하니스 검사를 재사용한다. 대조군에서는 같은 메뉴와 실제 창이 적용 완료 기록을 한 번 추가한다.

제품 소스상 편집 확인과 기록 동의는 별개이며, 기록의 업무·채팅·스냅샷 검증과 append-only 저장 경계를 유지한다. 실패한 요약을 자동 재개하는 동작이나 쓰기 재계획을 추가하지 않았다.

## 정확 표적

기존 격리 Windows 테스트 바이너리에서 같은 빌드의 세 경로를 각각 단독 실행한다.

```powershell
$targets = @(
  'window::window_model_agent_test::window_agent_candidates_test::wire_test::native_agent_candidate_record_busy_does_not_replay_applied_edit',
  'window::window_model_agent_test::window_agent_candidates_test::wire_test::native_agent_candidate_activity_save_dialog',
  'window::window_model_agent_test::n032_model_replan_test::n032_regular_menu_reads_and_replans_without_document_edits'
)
foreach ($test in $targets) {
  & $testExe --exact $test --include-ignored --test-threads=1 --nocapture
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
```

바이너리의 기능은 `native-isolated-desktop-tests,model-loopback-tests`이다. 이 후보에서는 `git diff --check`를 통과했다. #17과 순서를 분리해 Cargo와 Windows 테스트는 실행하지 않았다. 실제 공급자, 자격증명, 운영 프로필이나 문서는 사용하지 않았다.

## 후속 사용자 안내와 저장소 대조

기존 안내는 기록 실패가 편집 적용 안내를 덮었고, 적용 후 기록 동의를 거절할 때는 저장 취소를 알리지 않았다. 이제 적용 후 거절은 편집 적용과 기록 취소를, 저장 실패는 편집 적용과 실패 원인을 함께 알린다. 확인 중 업무 스냅샷이 바뀌면 기존 검증으로 거절하고 저장 실패를 알린다. 대상 창·탭·문서 리비전이 달라진 경우에는 그 대상에 상태를 표시하지 않는다.

같은 완료 신호는 이미 소비한 확인을 다시 열지 않는다. 기존 저장소 대조군 `g086_activity_restart_and_single_write`는 동일 token의 이전 승인 재사용을 stale로 거절하고, 새 승인으로 같은 기록을 제출하면 `Unchanged`, 같은 token의 다른 내용은 충돌로 처리하며 파일 바이트가 그대로임을 확인한다.

저장소 단독 대조군은 `cargo test --locked --offline --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_g086_activity_store -- g086_activity_restart_and_single_write --exact`로 실행한다.
