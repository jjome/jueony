# NR-23 N038 셀 가운데 정렬의 기록과 재생

업무 기록 창에서 직접 선택한 셀의 가운데 정렬을 검토한 뒤 저장하거나 재생할 수 있다. 한 쪽 2×2 평면 표의 단일 문단을 검증한 A033 사본 경로를 사용한다. 같은 형식, 표·셀 소유, 텍스트와 격자, 변경 전 서식을 확인한다. 기록은 기존 업무 기록 동작에서 선택하며, 재생은 별도 승인 뒤 모델 추가 호출 없이 적용한다. 스키마 31의 단일 기록을 추가했고 기존 기록을 읽는 경로를 보존했다.

정규 엔진 259 `41f7050456583572`와 기준 `19a0fcfbcf737b3d2b34d231c8c6f49bcc2e0645`의 격리 후보에서 Windows GNU locked/offline/jobs 1로 두 표적을 실행했다. 제품과 시험 변경의 patch ID `af300d5020fae5b5c46a15243e002a1f5cd787a5`는 로컬 적용과 일치한다. 같은 동결 앱에는 별도 R12 업무 목록 조회 후보가 포함돼 있었다.

| 실제 표적 | 결과 | 봉인 EXE SHA-256 |
| --- | --- | --- |
| `macro_replay::cell_center_recording::n038_cell_center_recording_replays_only_the_reviewed_cell_in_both_formats` | 1건, 종료 0 | `147bb507b815a66c9f96207fdb08e69b15541a4e171fb27c53f4479bd6e9a538` |
| `window::window_model_agent_test::manual_macro_model_test::n038_cell_center_library_button_records_and_replays_both_formats` | 1건, 종료 0 | `51cb0cf7aab4d52e2d0eee786697acf099bb083991c561fde9fc32033fe8d49b` |

양형식 라이브러리 시험은 승인 취소, 선택 이동과 기존 정렬 불일치 거절, 기록 게시 실패 뒤 원복, 같은 형식 재열기와 한 번 Undo를 확인했다. 실제 업무 기록 창에서 셀 클릭, 승인·취소, 다른 사본에서 재생, 재열기 뒤 대상과 이웃 셀의 정렬, 한 번 Undo를 각각 확인했다. 원본·재생 입력과 업무 기록의 바이트는 대조 전후 유지됐다.

원시와 실행 파일은 `build/nr26/preserved-batch122-stock`에 있다. 다양한 표 구조와 복합 서식은 N038의 후속 범위다.
