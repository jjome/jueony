# NR-23/G088 고정 구역 단 기록의 AI 재생

기준은 `d5c443364d9175c9190123219ff72df8055af857`다. 기존 업무 매크로의 AI 재생과 별도 기록 저장 버튼으로 스키마 23의 고정 구역 단 기록을 선택할 수 있다. 기존 형식, 수동 경로, 메뉴 ID를 유지한다.

전송 입력은 `{"steps":[{"command":"set_section_columns","slot":1}]}`이다. 값, 간격, 문서 형식, 경로, 구역, 본문, 정의 이름을 담지 않는다. 응답의 명령과 슬롯은 승인한 계획과 정확히 일치해야 하며 추가 키를 허용하지 않는다. 로컬 편집 승인 화면에서 현재 구역, 형식, 단 수와 간격의 전후 값을 보여준다.

기존 수동 스키마 23 포트로 동일 형식 폐기 사본을 재열고, 전체 쪽 수 및 대상 이외 쪽 조판을 최대 네 쪽씩 비교한다. 전송과 편집 승인은 분리되어 있고, 편집 전 업무·탭·본문 캐럿·리비전·파일 신원·편집 가능 상태·TSF를 다시 대조한다. 선택적 저장은 문서 편집과 하나의 트랜잭션을 사용한다.

## 검증

현재 소스에서 기존 오프라인 엔진 아카이브를 읽어 래퍼와 앱 라이브러리를 Windows GNU rustc 1.93.1로 컴파일했다. 테스트 메타데이터 검사도 종료 코드 0이었다. 4,793,684 KiB 가용 및 실시간 경쟁 컴파일·링크 0개를 확인한 뒤 단일 스레드 링커로 하니스를 만들었다. 하니스 SHA256은 `b957c63f0eca4e4d8ed61b557abf6656ec040ee304a161ac979879e1dfdb0f45`이다.

`editor-fixed-ai-tests.exe --exact <표적> --include-ignored --test-threads=1 --nocapture`로 실행했다. 각 로그는 worktree 내 `build/rhwp-wrap/nr23-g088-columns/fixed-ai-<함수>.log`에 있다.

- `window::window_model_agent_test::manual_macro_model_test::g088_model_fixed_columns_replays_and_publishes_atomically` 통과 (19.45초). 격리 Win32 HWND와 모의 OpenAI localhost에서 HWP 1→2단 및 HWPX 2→1단 적용을 확인했다. 전송 거절, 편집 취소, 모델의 추가 값 거절, 선택·구역·리비전·탭·업무·레시피 변경, 같은 바이트의 파일 교체, 상위 폴더 보호, TSF 조합, 게시 잠금과 무기록 재생을 각각 검사했다. 승인한 별도 저장은 원래 레시피와 일치했고, 실패나 무기록 재생에서는 기록 바이트가 유지됐다. 동형식 재열기에서 원문·용지·비대상 조판과 단 설정을 대조했다. 한 번의 Undo로 복원됐고 두 번째 Undo는 무변경이었다.
- `window::window_model_agent_test::manual_macro_model_test::g088_model_line_numbers_replays_and_publishes_atomically` 통과 (4.27초).
- `window::window_form_copy_test::fixed_columns_macro_replays_both_directions_and_formats` 통과 (8.00초). 두 형식 양방향과 대상 뒤 여섯 쪽의 조판 보존을 재확인했다.

전체 테스트, 정규 설치본 및 실제 공급자 실행은 수행하지 않았다.
