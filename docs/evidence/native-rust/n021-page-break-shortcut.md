# NR-16 N021 Ctrl+Enter 쪽 나누기

기준 005ee8fe0. 기존 메뉴의 쪽 나누기 처리기에 Ctrl+Enter를 연결했다. Shift·Alt 및 키 반복은 해당 동작의 적용 범위가 아니다. 창 메시지 루프는 이 조합을 문자 메시지로 번역하기 전에 디스패치한다. 기존 처리기의 TSF 조합, 모달, 대상·보호 검사를 재사용한다. 한컴 독립 키 호환은 실측하지 않았다.

window::window_tabs_test::native_page_break_updates_caret_and_round_trips_both_formats는 두 형식 중간 쪽 나누기에 실제 키 디스패치를 사용하고 합성 TSF 조합 중 무변경을 단언한다. 기존 캐럿, Undo/Redo, 같은 형식 재열기 검증을 유지한다. 기존 양형식 표 시험에서 셀 포커스의 키 거절과 원본 바이트·리비전 보존을 단언한다. git diff --check 통과. #17 슬롯 보호를 위해 컴파일·링크·Win32 실행을 보류했다.
