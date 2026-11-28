# NR-23 R12 업무 기록 목록의 초기 조회

Win32 업무 기록 창의 첫 조회를 `WorkspaceSession`으로 옮겼다. 세션이 현재 업무와 리비전, 선택할 정의와 두 줄 기록을 읽는다. 창은 그 결과를 표시하고, 기존 시점에 선택 항목과 업무를 다시 확인한 뒤 승인·실행·저장을 연결한다. 두 줄 기록 조회 오류의 알림과 빈 목록 처리도 유지한다.

정규 259 `41f7050456583572`의 122차 동결 후보 `5884321dbdbf71406fea9051c0a035c7e946adff`를 승인된 격리 Windows에서 확인했다. 로컬에 적용한 코드의 patch ID `125ba7ff4685c09aff27e568b618d5550d3291ec`는 후보와 같다. 같은 테스트 소스에는 [N038의 새 기록 버튼](nr-23-n038-center-cell-recording.md)도 포함됐다.

- `window::window_tabs_test::native_macro_v1_preview_cancel_approve_and_reopen_both_formats` 1건, 종료 0.
- `window::window_form_copy_test::native_final_two_line_macro_library_records_atomically` 1건, 종료 0.

양형식 기존 v1 취소·승인·재열기와 두 줄 기록의 원자 저장을 실제 창에서 확인했다. 봉인 EXE SHA-256 `51cb0cf7aab4d52e2d0eee786697acf099bb083991c561fde9fc32033fe8d49b`, 원시 `build/nr26/preserved-batch122-stock/stock-hwnd/actual`. R12의 모델 호출과 복구 수명은 별도 검수한다.
