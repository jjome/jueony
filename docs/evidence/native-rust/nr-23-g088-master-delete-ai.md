# NR-23/G088 스키마 25 바탕쪽 삭제의 AI 승인 재생

기준 `96cb43d975915a5ed8a6b82b5fa40ac7cea64356`. [수동 삭제](nr-23-g088-master-line-delete.md)의 직접 소유·문구·서식·형식 결속과 같은 형식 재열기·4쪽 단위 조판 검증, 편집과 기록의 원자 게시를 재사용한다. 기존 업무 매크로 창에서 AI 재생과 별도 기록 저장을 선택할 수 있다.

모델 요청은 `{"steps":[{"command":"delete_master_line","slot":1}]}`이다. 응답도 정확히 같은 명령과 슬롯만 받는다. 파일, 구역, 형식, 원문, 글자 서식 및 기록 이름은 기존 로컬 편집 승인에서만 사용한다. 스키마 24 치환은 종전 명령과 형식을 유지한다. 문서·탭·업무·정의·디스크 파일 및 TSF·쓰기 권한 확인은 기존 승인 경로와 같다. 새 메뉴 ID 및 저장 포맷 변경은 없다.

## 검사

현재 래퍼와 앱을 기존 256패치 오프라인 아카이브 및 Windows GNU rustc 1.93.1로 컴파일했다. 4,685,520 KiB 가용과 경쟁 컴파일·링크 0개를 확인한 뒤 단일 스레드로 링크했다. 하니스 SHA256은 `440f690569c27184c8003168b97d2c087d810780cbe3b9f28776ace090b8b8ea`이다.

`editor-master-delete-ai-tests.exe --exact <표적> --include-ignored --test-threads=1 --nocapture`로 아래 네 표적을 각각 실행했고 모두 통과했다. 로그는 `build/rhwp-wrap/nr23-g088-columns/master-delete-ai-<함수>.log`에 있다.

- `window::window_model_agent_test::manual_macro_model_test::g088_model_master_delete_replays_and_publishes_atomically` (16.30초). HWP·HWPX 격리 HWND와 모의 WinHTTP localhost에서 실제 고정 명령과 슬롯, 서버 저장 비활성화, 치환 응답 거절, 로컬 모달 내용, 전송·편집 취소를 확인했다. 선택·구역·리비전·탭·업무·레시피·동일 바이트 파일 교체, 상위 폴더 보호, TSF 조합, 게시 잠금은 승인 편집을 남기지 않았다. 무기록 재생과 별도 이름에 같은 레시피 저장, 원본 바이트 보존, 같은 형식 재열기, 대상에서 바탕쪽 한 줄만 제거 및 비대상 조판 보존, Undo 한 번을 확인했다. HWPX 활성 상속 시료는 로컬 사전 검사에서 거절됐고 loopback 연결이 없었다.
- `window::window_model_agent_test::manual_macro_model_test::g088_model_master_line_replays_and_publishes_atomically` (13.84초). 스키마 24 AI 치환 회귀.
- `window::window_form_copy_test::master_line_macro_deletes_owned_text_and_publishes_atomically` (9.05초). 스키마 25 수동 삭제 및 이전 스키마 읽기 회귀.
- `window::window_form_copy_test::master_line_macro_replaces_existing_text_and_publishes_atomically` (7.93초). 스키마 24 수동 치환 회귀.

실제 공급자, 정규 설치본, 전체 테스트는 실행하지 않았다.
