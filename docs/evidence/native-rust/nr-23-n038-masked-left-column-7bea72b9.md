# NR-23 N038 · 고정 왼쪽 빈 열 기록의 마스킹 AI 재생

기준 `7bea72b9ac7a0f3347ed37d2bbe90c51aa7f88fb`. 기존 업무 기록의 스키마 30 `InsertLeftTableColumn`을 기존 AI 기록 선택·승인 경로에 연결한다. 마스킹 payload는 오른쪽 삽입과 같은 `insert_empty_column` 및 슬롯 1이다. 실제 방향·셀·파일과 게시 이름은 로컬 기록·검토에서 결정한다. 모델이 방향 필드나 다른 작업을 반환하면 기존 exact 계획 검증에서 거절한다.

사전 검토, 적용과 별도 기록 게시가 모두 기존 스키마 30의 셀·파일 지문·동형식 사본 검사를 호출한다. 편집기에 표시하는 로컬 검토에는 왼쪽 삽입과 결과 격자가 포함되며 성공 뒤 캐럿은 오른쪽으로 이동한 원래 셀을 유지한다. 기존 업무·탭·리비전·파일·편집 잠금 및 게시 실패 롤백을 재사용한다. 스키마 16/17/30 직렬화는 그대로다.

신규 HWP/HWPX 파일 표적은 정확한 마스킹 payload, 방향 주입·다른 셀·승인 없는 기록 게시 거절, 편집 승인 전 무변경, 양형식 재열기에서 실제 빈 첫 열과 이동한 원문, 한 번 Undo 및 기존 기록·원본 바이트를 대조한다. 기존 로컬 왼쪽·오른쪽 표적은 게시 실패 롤백의 대조군이다.

```powershell
& $columnTestExe --exact masked_left_column_replay_keeps_direction_and_publication_local --nocapture
& $columnTestExe --exact left_column_recording_replays_and_preserves_legacy_shape --nocapture
& $columnTestExe --exact column_publication_rollback_preserves_grid_text_and_undo --nocapture
```

`git diff --check` 통과. 기본 파일 실행기의 Cargo 타깃은 `manual_simple_table_column`이다. 새 Cargo·링크·HWND 및 실제 계정·외부 호출은 실행하지 않았다. AI 메뉴의 캐럿 이동과 별도 게시 확인은 제품 코드 대조 범위다.
