# NR-11 N011 스타일 가져오기 원본 형식 안내

기준 `d436c6ad571d77c339f51ce514f4b943c115e34b`. 실제 가져오기 메뉴는 확장자와 원본의 실제 형식이 다른 파일을 공용 파일 포트에서 이미 거절했지만, 다른 열기 실패와 같은 상태줄 문구를 표시했다. 기존 `FileError::FormatMismatch`에 전용 안내를 연결했다. 정상적인 HWP/HWPX 및 교차 형식 가져오기, 이름 중복, 원본 지문의 판정은 기존 경로를 사용한다.

기존 `import_body_style_menu_preserves_source_and_target_history` Win32 표적에 확장자를 바꾼 HWP/HWPX 합성 원본을 추가했다. 거절 안내, 선택·리비전·Undo·원본 바이트를 점검한다. 해당 HWND 실행은 보류했다.

기존 `888b4e2b` 앱 라이브러리 캐시를 사용한 소형 파일 포트 검사는 양형식 정상 열기와 반대 확장자 거절, 바이트 보존을 통과했다. 후보 Rust 소스의 구문 검사와 `git diff --check`도 통과했다. 실행기는 `build/n011-source-format/probe.rs`, 결과는 `run.log`에 있다. 전체 앱 링크는 실행하지 않았다.
