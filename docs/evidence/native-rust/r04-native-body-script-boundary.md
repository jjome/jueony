# R04 본문 첨자 타입 소유

기준 `8aeb238af667770508e45f3e3fd18cffcb2103f9`. 앱 공개 `BodyScript`를 네이티브 도메인에 정의했다. 보통·윗첨자·아랫첨자의 이름과 의미를 유지하며, 읽기와 쓰기의 래퍼 변환은 rhwp 어댑터에서만 처리한다. 기존 본문 직접 서식과 키, 페이지 텍스트 투영과 렌더러는 수정하지 않았다. 셀의 기존 직접 서식은 굵기·크기·색상을 지원하며 셀 첨자 포트는 없다.

기존 검수 표적은 `window::window_body_size::tests::g110_body_size_keys_repeat_and_save_in_both_formats`다. HWP/HWPX의 세 첨자 값, 한글·보조 평면 문자, 선택 범위 밖, Undo/Redo와 실제 키를 검사했다. [본문 양형식 실행 근거](nr-04-g110-direct-script-font-d3f010bb.md)

셀 대조는 `window::window_model_agent_test::window_agent_bookmark_test::subdivision_test::cell_bold_test::native_a033_local_cell_bold_menu_round_trip`이다. 이 기존 HWND 시험은 양형식 셀 직접 서식, 이웃과 원본 보존, 한 Undo를 확인했다. [셀 실행 근거](nr-12-a033-local-cell-bold.md)

새 후보는 참조 경계 조사와 `git diff --cached --check`만 검증했다. Cargo·링크·HWND는 실행하지 않았다.
