# N019 글상자 문단 보기의 편집 메뉴 상태

편집 메뉴를 열 때 현재 탭의 글상자 문단 보기 대상이 있는지 실제 명령과 같은 조회로 판단한다. 선택이 없거나 선택한 한 문단 글상자가 이 보기를 지원하지 않으면 명령을 비활성화한다. 지원되는 두 문단의 읽기 전용 보기는 업무의 쓰기 보호 상태에서도 열 수 있다.

HWP·HWPX 합성 파일에 두 문단 글상자와 한 문단 글상자를 넣고 실제 HWND에서 `WM_INITMENUPOPUP`을 보냈다. 미선택, 한 문단 선택, 지원되는 두 문단 선택, 쓰기 보호 및 탭 전환과 복귀에서 메뉴 상태를 대조했다. 파일 대화상자가 입력을 점유하는 상태도 시험에서 설정해 비활성화를 확인했다. 활성 탭·문서 리비전·미저장 상태와 원본 파일 바이트도 유지됐다.

표적 `window::window_tabs_test::window_table_caption_test::n019_text_box_paragraph_menu_tracks_supported_owner_and_active_tab`의 부모·자식이 각각 실제 1건, 종료 0이었다. 정규 259의 격리 Win32 빌드이며 후보 `b7b7db9c4158498d72a5ffb7196196f1a3c9aefb`의 두 파일을 통합본과 대조했다. 봉인 EXE SHA-256 `f9cf400636183ac27d83571158d78f5754c54b312db14b3097f5db384bcd8295`, `actual/results.json` SHA-256 `a77eeb6dde75fc04cf2dfe90735ff86fb1df565f1aa18d6fddbdcd1b7afaa5d1`.

원시는 격리 작업 트리 `build/nr26/batch125-r04-sum/n019`에 있다. 이 검증은 해당 편집 메뉴 상태를 다룬다. 독립 한글의 전체 메뉴와 문맥 상태 비교는 남아 있다.
