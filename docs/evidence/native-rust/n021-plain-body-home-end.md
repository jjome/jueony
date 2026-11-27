# NR-11 N021 일반 본문 Home/End

기준 `6c441c350`. Shift+Home/End의 기존 시각 줄 계산을 사용해, 포커스를 가진 단일 일반 본문에서 무수정 Home/End가 선택을 해제하고 해당 줄 경계로 이동하도록 연결했다. 줄바꿈 위치의 화면 캐럿은 앵커 없는 상태도 기억하므로 같은 줄에서 End를 반복하거나 Home으로 돌아갈 수 있다.

키는 활성 편집 창, 조합 없음, 모달 없음, 일반 본문 소유 조건에서만 앱 이동으로 라우팅한다. 기존 Shift/Alt/Ctrl 처리, 셀·글상자·각주 대화상자, 다중 문단 및 읽기 전용 본문 범위는 기존 동작을 사용한다. 새 이동은 문서나 Undo에 기록하지 않으며, 업무 보호 문서에서도 읽기 탐색은 허용한다.

기존 Win32 정확 표적에 합성 HWP/HWPX의 여러 쪽과 자동 줄바꿈, 한글과 보조 평면 문자, 무수정/Shift, 조합 중 무변경, 업무 루트 보호 중 읽기 탐색, 리비전과 원본 바이트 보존을 포함했다. Cargo와 HWND 실행은 공유 슬롯 조율에 따라 하지 않았다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::word_delete_test::native_g110_shift_line_edges_preserve_body_selection_and_sources -- --exact --nocapture --test-threads=1
```

## 59차 HWND 대조 보정

기준 `b5cd26131`. 59차 HWP는 보호 상태의 무수정 Home/End, 한글·보조 평면 문자, 긴 줄의 무수정 및 Shift 경계와 표시 캐럿, TSF 종료 후 재선택까지 도달했다. 이후 `window_word_delete_test.rs:866`의 탭 전환에서 멈춰 그 시험의 HWPX는 실행되지 않았다. 선택이 활성화된 시점에 Ctrl+T는 기존 본문 선택 삭제 단축키가 먼저 처리하므로 탭을 여는 검수 입력에 맞지 않는다. 후속은 TSF 종료와 선택 소유를 확인하고 실제 New Tab 메뉴 WM_COMMAND를 보낸다. 탭 복귀 뒤 affinity 무효화와 기존 원본·Undo 단언은 유지한다.

직접 셀 표적은 `window_g019_test.rs:36`에서 초기 GetFocus가 null이어서 실제 입력을 보내기 전에 끝났다. 실제 파일/탭 검수에 쓰는 격리 worker로 옮겨 HWND를 활성화한 후 기존 포커스 단언을 유지한다. 직접 셀에서는 무수정 End가 새 본문 이동을 일으키지 않는 대조도 추가했다.

59차 원시 stderr SHA-256은 본문 `524e32d9bcfc7d8056e3df210f0538d72977824ce6605e64dba55d74d3bb4e83`, 직접 셀 `a69fce396bf5c0232e85f4a9af5f4e79e9cf3f57e787c5e67860ea34b7092b0b`이다. 기존 교차 구역 읽기 전용 HWP/HWPX는 각각 종료 0이었다. 후속 후보는 Cargo/Win32를 실행하지 않았다.

```powershell
cargo test --offline --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests window::g019_test::n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats -- --exact --nocapture --test-threads=1
```
