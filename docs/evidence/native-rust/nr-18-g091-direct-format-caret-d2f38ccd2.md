# NR-18 G091 직접 서식 Rectangle의 재시작 캐럿

기준은 `d2f38ccd2c1093756d23ed0f7972d5c8965728cf`다. 기존 양형식 강제 재시작 시험은 선택 범위와 캐럿 위치를 UTF-16 인덱스로 대조한다. 같은 업무의 두 미저장 탭 시험은 별도 초안의 본문, 글상자 소유자와 원본 바이트를 확인한다. 직접 서식과 실제 Win32 캐럿 사각형이 함께 있는 강제 재시작 조합을 추가 대상으로 골랐다.

합성 단일 루트 Rectangle 글상자의 한 문단에 기본값과 다른 16pt 글자 모양을 지정한다. 기존 미저장 작성·자동 복구 게시·자식 강제 종료·시작 복원 하니스에서 HWP와 HWPX를 각각 연다. 복원한 동일 소유 주소의 편집 글자 조판 크기를 확인한다. P 창에서 이모지 뒤 UTF-16 위치 3의 접힌 범위를 읽고, `GetGUIThreadInfo`가 보고하는 EDIT의 양수 크기 캐럿 사각형을 같은 위치의 `EM_POSFROMCHAR` 좌표와 비교한다. 기존 검사로 Undo 비생성, 원본 파일의 SHA-256, 원본을 다시 열 때 초안 캐럿이 적용되지 않는 경계도 대조한다.

제품 코드는 그대로 두었다. 이번 실험은 단일 균일 직접 서식이고, 혼합 서식·회전 캐럿과 문서 판면 안의 인플레이스 글상자 캐럿은 검증 범위 밖이다. 기존 두 미저장 탭·양형식 시험의 동작은 바꾸지 않았다.

정확 필터는 `window::window_tabs_test::window_table_caption_test::g091_directly_formatted_rectangle_restores_edit_caret_after_restart`이다. 기존 격리 하니스와 같은 `--features native-isolated-desktop-tests`로 등록하며, 폐기 프로필에서 `--exact --test-threads=1 --nocapture`를 전달한다. `git diff --check`와 합성 HWPX 원본의 글상자 대상 및 16pt 자원 존재를 대조했다. 신규 앱 링크·실행은 #16/#17 이후 검증 슬롯에 남겼다.
