# NR-23 N038 · 왼쪽 빈 열의 마스킹 AI 메뉴

기준 `78d35c94698d9b59b80e9ba4bf74d9609ab71409`의 시험 전용 후속이다. 기존 표 행·오른쪽 열 대조의 격리 Win32 메뉴와 localhost 하니스를 재사용한다. 양형식에서 스키마 30의 왼쪽 기록을 기존 버튼으로 선택하고 실제 전송·편집 확인을 거친다. 요청의 마스킹 작업과 슬롯을 정확히 비교하며 문서·셀 원문 및 기록 이름의 노출을 거절한다.

좌우가 뒤바뀌면 재열기한 빈 첫 열과 표시 문자열이 있는 두 번째 열, 이동한 원래 셀의 캐럿 단언이 실패한다. 적용 후 별도 저장한 기록은 원래 왼쪽 기록과 같아야 한다. 전송 취소, 편집 취소, 모델이 넣은 방향 필드, 저장 잠금에서 문서 개정·원본과 새 기록의 부재를 대조한다. 재열기를 거친 결과에서 한 번 Undo로 네 셀로 돌아가고 추가 Undo는 무효여야 한다.

```powershell
& $testExe --exact window::window_model_agent_test::manual_macro_model_test::n038_model_left_column_ui_replays_and_preserves_original_cell --include-ignored --test-threads=1 --nocapture
& $testExe --exact window::window_model_agent_test::manual_macro_model_test::n038_model_table_save_ui_publishes_edit_and_recording_together --include-ignored --test-threads=1 --nocapture
```

필요한 격리 기능은 `native-isolated-desktop-tests,model-loopback-tests`다. `git diff --check` 통과. 새 Cargo·링크·HWND 및 실제 모델은 실행하지 않았다.
