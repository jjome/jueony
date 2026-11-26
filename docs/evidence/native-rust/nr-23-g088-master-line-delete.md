# NR-23/G088 직접 보유 바탕쪽 한 줄의 삭제 기록

기준 `fa6d8215fbf1e2f5db930c7cbb6bdfe73d349dcc`. [스키마 24 바탕쪽 치환](nr-23-g088-master-line-recording.md)의 대상 확인, 같은 형식 사본 재열기와 4쪽 단위 조판 검사를 재사용한다. 메뉴 대화상자에서 기존 바탕쪽 편집 기록을 선택하고 입력란을 완전히 비우면 별도의 삭제 확인을 연다. 저장된 기록 실행도 같은 별도의 확인을 거친다. 기존 명령 ID 1518·1574를 사용한다.

스키마 25의 삭제 명령은 문서 형식, 구역, 원래 문구와 위치·색·크기·굵기를 저장한다. 치환의 스키마 24 표현과 기존 AI 허용 목록은 유지한다. 원래 문구가 대상 쪽에 하나만 표시되고 사본 재열기에서 그 텍스트 런을 제외한 대상과 모든 비대상 조판이 완전히 같을 때만 실행할 수 있다. 다른 구역에 상속되던 문구가 달라지는 경우도 거절한다.

승인 뒤 캐럿·편집기·문서 리비전·탭·업무·파일 신원과 권한·TSF·저장 기록을 기존 경계에서 다시 확인한다. 로컬 삭제와 선택된 업무 정의의 기록 저장은 같은 트랜잭션에 있고 게시 실패 시 되돌아간다. 합성 자료만 사용했다.

## 검증 결과

기존 256패치 오프라인 아카이브를 사용해 현재 래퍼와 앱을 Windows GNU rustc 1.93.1로 컴파일했다. 가용 메모리 4,703,528 KiB와 경쟁 작업 0개를 확인한 뒤 단일 스레드 링커를 사용했다. 하니스 SHA256은 `d1479a2f0ae298a341f12d729650f35cae2f0910b3b7385556b13e22d669c635`이다.

`editor-master-delete-tests.exe --exact <표적> --include-ignored --test-threads=1 --nocapture`로 각각 실행했으며 모두 통과했다. 로그는 `build/rhwp-wrap/nr23-g088-columns/master-delete-<함수>.log`에 있다.

- `window::window_form_copy_test::master_line_macro_deletes_owned_text_and_publishes_atomically` (8.64초). HWP·HWPX에서 명시적 기록·재생 승인과 취소, 다른 구역·형식·설정의 거절, 늦은 탭·업무·같은 바이트 원본 교체와 상위 폴더 보호, 게시 잠금 원복을 검사했다. 동형식 재열기에서 대상의 삭제, 이웃 바탕쪽과 조판, 양쪽 본문 및 원본 바이트 보존을 대조했다. Undo와 Redo가 각각 한 번만 생겼고 기존 스키마 1·24 기록을 읽었다. HWPX 실제 상속 시료에서 상속 쪽 자체와 상속 표시를 바꾸는 앞 구역 삭제를 모두 거절했다.
- `window::window_form_copy_test::master_line_macro_replaces_existing_text_and_publishes_atomically` (7.10초). 스키마 24 수동 치환 회귀.
- `window::window_master_page_test::master_page_menu_edits_moves_and_removes_one_line_in_both_formats` (0.83초). 기존 직접 편집 회귀.
- `window::window_model_agent_test::manual_macro_model_test::g088_model_master_line_replays_and_publishes_atomically` (13.13초). 기존 스키마 24 AI 치환 회귀.
- `window::window_model_agent_test::window_agent_bookmark_test::line_numbers_winhttp_test::native_openai_a046_delete_master_line_menu` (2.62초). 기존 A046 모의 localhost 회귀.

HWP의 실제 짝수 쪽 상속 시료와 정규 설치본, 전체 테스트는 미검증이다.
