# 56차 stage3 G091 정적 준비

stage2 da857c2ef6199834eba218cd3338f52ee7c8e0da를 부모로 보존했다. 유일한 소스 후보 294d3f0719979d6f7ee151914d16f17c3ea0daa1을 446ec09fda4bd7856ae1a33ed9d87f63435039e4로 적용했다. 자동 병합된 window.rs를 포함해 stable patch ID는 양쪽 모두 78d677758eba8a75e554a9996d33614a50a60b28이다.

## Windows 표적

앱 격리 기능 native-isolated-desktop-tests에서 아래 등록 이름을 각각 별도 합성 프로세스로 --exact --test-threads=1 --nocapture 실행한다.

- window::window_tabs_test::window_table_caption_test::g091_drawn_rectangle_committed_hangul_wm_char_roundtrip
- window::window_tabs_test::window_table_caption_test::g091_drawn_rectangle_story_run_utf16_caret_roundtrip

양형식 같은 합성 경로에 한/ASCII X를 각각 주입한다. 후보는 WM_CHAR 단일 UTF-16 코드 단위 중 기존 ASCII 영숫자와 U+AC00–U+D7A3을 허용한다. 자모·서로게이트·범위 밖·문장부호의 무변경 단언을 두 실행이 공유한다. 기존 소유자·리비전·탭·프레임·쓰기 보호·페인트 선행 및 재확인 가드를 보존하며, 시험은 합성 TSF 조합 중 거절과 종료 뒤 1회 변경, 두 번째 문자 차단, 렌더링된 UTF-16과 재열기, Undo·이웃 보존을 대조한다. 실제 IME 입력은 범위 밖이다.

## 55차 승인 기준과 다시 대조할 파일

- N016 196dd2437과는 window.rs만 직접 공유한다. N016 읽기 전용 메뉴 라우팅과 window_document_view.rs의 f6bc62aed 활성 프로필 포트를 유지한다. 포커스 패치는 이 ref에서 재적용하지 않았다.
- B079 2aa514ff9 및 03a4cf9f2와는 window.rs와 window_table_caption_test.rs를 공유한다. 캡션 메뉴 및 캡션 소유자·보존 단언과 G091 문자 라우팅·두 exact의 등록을 다시 대조한다.
- stage2 G038 Rectangle 27ba14a07은 window_body_style.rs 및 rhwp/objects.rs를 변경했다. stage3와 직접 공통 변경 파일은 없다. window.rs에서 이미 등록한 스타일 모듈과 동일 Rectangle을 쓰되 G038은 스타일 이동, G091은 캔버스 캐럿 입력이다. 승인된 기준에서 stage2에 기록한 양형식 HWND 표적과 JUEONY_G038_RECTANGLE_FIXTURES 조건을 별도로 유지한다.

Git diff, stable patch ID, 시험 등록과 단언을 정적으로 대조했다. Cargo·링크·Win32 실행은 검수 대기다.
