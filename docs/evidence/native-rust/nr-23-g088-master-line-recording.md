# NR-23/G088 현재 구역의 바탕쪽 한 줄 치환

기준은 `34da67a384aef599de405f884a0db9077d84d7cc`이다. [레거시 반복 작업 계획](../../64-section-repeat-work.md)의 기본 바탕쪽 범위에서 직접 소유한 양쪽 공통 한 줄의 기존 문구를 바꾼다. 기존 편집·Agent 포트가 쓰는 래퍼 setter와 업무 위치 레시피의 원자 저장을 재사용한다.

업무 매크로 창의 문구 기록·실행 버튼은 별도 대화상자에서 기존 ID 1518·1574를 사용한다. 스키마 24에는 형식, 구역, 이전/이후 원문, 원래 위치·색·글자 크기·굵기를 저장한다. 이전 스키마를 읽고 현 기록의 종류는 명시적으로 승인한 문서에서만 실행한다. 레거시 계획의 텍스트 변수는 별도 값 입력 및 치환 후 재검증을 요구한다. 이번 좁은 레시피는 확정된 리터럴 한 줄만 담으며 변수 표현을 평가하지 않는다.

사전 검토는 한 쪽 대상의 저장된 한 줄을 같은 형식의 폐기 사본에서 치환하고 재열기한다. 앞뒤 원문과 정해진 서식, 전체 쪽 수, 대상의 해당 텍스트 런 외 조판, 비대상 쪽의 조판을 네 쪽씩 대조한다. 실제 반영 시 문서 리비전·편집기·캐럿·형식·파일 신원 및 권한·업무와 레시피·TSF 상태를 다시 확인한다. 기록 게시 실패는 기존 트랜잭션으로 원복한다. 줄을 신설하거나 삭제하는 기능, 상속이나 복합 바탕쪽 편집, AI 연결은 이번 범위에 포함하지 않았다.

## 검증

현재 기준의 래퍼와 앱을 기존 오프라인 Windows GNU rustc 1.93.1 캐시로 컴파일했다. 가용 메모리 4,776,792 KiB 및 경쟁 작업 0개를 확인한 뒤 단일 스레드 링커를 사용했다. 하니스 SHA256은 `ba03845a44e5694531952347078078c663ba78ed2784bd31f0c27403ab415970`이다.

`editor-master-line-tests.exe --exact <표적> --include-ignored --test-threads=1 --nocapture`로 아래 네 표적을 각각 실행했고 모두 통과했다. 로그는 전용 worktree의 `build/rhwp-wrap/nr23-g088-columns/master-line-<함수>.log`에 있다.

- `window::window_form_copy_test::master_line_macro_replaces_existing_text_and_publishes_atomically` (6.10초). HWP·HWPX 양쪽에서 기록 및 재생의 별도 검토·취소, 같은 바이트의 원본 교체, 업무 전환, 승인 중 상위 폴더 보호, 기록 잠금에서 문서·기록·Undo 무변경을 확인했다. 정상 적용은 같은 형식 사본을 재열어 서식·원문·이웃 조판을 대조하고 Undo 한 번을 확인했다. 다른 구역, 변경된 위치, 다른 형식, 복합 줄, 직접 정의가 없는 구역을 거절했고, 기존 본문 치환 레시피도 함께 읽었다. HWPX에서 홀수 전용 정의가 있는 구역의 짝수 쪽이 앞 구역 바탕쪽을 실제 상속하는 경우도 화면에 렌더된 문구를 확인한 다음 기록을 거절했다.
- `window::window_form_copy_test::native_master_position_recording_menu_round_trip` (5.54초). 기존 위치 기록 회귀.
- `window::window_master_page_test::master_page_menu_edits_moves_and_removes_one_line_in_both_formats` (0.61초). 기존 수동 편집 회귀.
- `window::window_model_agent_test::window_agent_bookmark_test::line_numbers_winhttp_test::native_openai_a045_master_line_menu` (3.09초). 기존 Agent 경로의 두 형식과 격리 localhost 회귀.

HWP의 실제 짝수 상속 시료, 전체 테스트 모음, 정규 설치본, 실제 공급자 실행은 미검증이다.
