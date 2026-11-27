# NR-21 N032 · 오래된 기록 승인과 기존 편집 결과

기준 `36671ebb39d349ca2e0b75a4680bfb581863984b`. 55차 `46643f79`의 합성 Win32 `native_agent_candidate_activity_save_dialog`는 HWP의 업무 왕복 사례에서 실패했다. 기록 승인 재검증이 저장 전에 중단됐는데도 실패 안내가 기존 “AI 제안 적용을 취소했습니다.”를 덮었다. 동일 차수의 `native_agent_candidate_record_busy_does_not_replay_applied_edit`는 통과했다.

기록 승인 재검증 단계가 실패하면 편집이 적용된 경우에만 기존 적용·저장 실패 결합 안내를 낸다. 편집 미적용 또는 적용 실패는 기존 편집 안내를 유지한다. 재검증을 통과한 뒤 실제 append가 반환한 오류 안내와, 적용 뒤 사용자가 저장을 취소한 안내는 유지한다.

55차 실패 stderr는 감독 작업트리의 `build/nr26/batch55-viewport-fix/approved-hwnd/native_agent_candidate_activity_save_dialog.stderr.log`이며 SHA-256은 `300612dcb9ea4e9e4a77854d3de8fa5ef131acdf32a409af00d0e7f8105864d0`이다.

기존 `native-isolated-desktop-tests,model-loopback-tests` 테스트 바이너리의 두 표적을 재실행한다. HWP/HWPX 원본, 한 번 Undo, 완료·적용 메시지 재전달과 저장 행 수 단언을 그대로 사용한다.

```powershell
& $testExe --exact window::window_model_agent_test::window_agent_candidates_test::wire_test::native_agent_candidate_activity_save_dialog --include-ignored --test-threads=1 --nocapture
& $testExe --exact window::window_model_agent_test::window_agent_candidates_test::wire_test::native_agent_candidate_record_busy_does_not_replay_applied_edit --include-ignored --test-threads=1 --nocapture
```

이 후보에서 `git diff --check`를 통과했다. 순번 분리로 Cargo, 링크 및 수정 후 Windows 표적 실행은 보류했다.
