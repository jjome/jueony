# NR-23/G088 스키마 23의 명시적 AI 구역 재매핑

기준 `b52b406910730a201696f0e929219dbcd369de65`. [수동 구역 재매핑](nr-23-g088-fixed-columns-remap.md)의 대상과 사본 검사를 재사용한다. 기존 업무 매크로 창의 별도 ‘다른 구역 단 재생(AI)’ 버튼을 사용한다. 이 버튼의 대화상자 내부 ID는 기존 1690이다. 일반 AI 재생과 AI 재생 후 별도 기록 저장은 종전의 같은 구역 일치를 요구한다.

현재 표시 도중인 일반 본문의 빈 캐럿이 가리키는 구역만 사용한다. 다른 구역인지 확인하고 기록 구역, 선택한 구역, 현재와 변경 뒤 단 수·간격을 첫 로컬 모달에 표시한다. 이 승인에 이어 기존 전송 동의를 받는다. 전송하는 매크로 계획은 `{"steps":[{"command":"set_section_columns","slot":1}]}`이다. 구역 번호, 본문, 경로, 기록 이름 및 실제 설정값은 전송하지 않는다. 정확한 모델 응답 후 최종 편집 승인에서 로컬 경로와 구역을 다시 표시한다.

형식, 현재 단 수·간격, 같은 형식의 사본 재열기, 비대상 쪽의 4쪽 단위 조판 비교를 재사용한다. 편집기·캐럿·표시 쪽·문서 버전·탭·업무·레시피·원본 신원·쓰기 권한·TSF를 기존 승인 단계에서 재확인한다. 재매핑 적용은 기존 레시피 바이트를 보존하며 별도 기록을 게시하지 않는다.

## 검사

현재 래퍼와 앱을 256패치 오프라인 아카이브 및 Windows GNU rustc 1.93.1로 컴파일했다. #17의 R10 링크 완료 확인 이후 가용 메모리 4,306,872 KiB와 경쟁 컴파일·링크 0개 상태에서 단일 스레드로 링크했다. 첫 테스트 타입 오류는 합성 시료에서 캐럿 선택의 타입을 잘못 사용한 경우로, 수정 후 링크 없는 메타데이터 검사와 최종 하니스 링크가 모두 종료 코드 0이었다. 최종 하니스 SHA256은 `ba817043d7cb62ce32226fbb663fe049baf08b17492d5deefe142434df7bccb0`이다.

아래는 각각 `editor-column-remap-ai-tests.exe --exact <표적> --include-ignored --test-threads=1 --nocapture`로 실행했다. 4개 모두 통과했다. 로그는 `build/rhwp-wrap/nr23-g088-columns/column-remap-ai-<함수>.log`에 있다.

- `window::window_model_agent_test::manual_macro_model_test::g088_model_columns_remap_requires_explicit_local_approval` (11.56초). HWP 1→2단과 HWPX 2→1단에서 구역 1 기록을 명시적으로 선택한 구역 2에 적용했다. 기본 버튼의 다른 구역 거절, 명시 버튼의 같은 구역 거절, 재매핑 확인 취소 시 무전송, 전송·편집 취소, 정확한 localhost 요청과 틀린 응답 거절을 확인했다. 로컬 모달에서 구역 번호와 파일을 읽었고 늦은 선택·버전·구역·탭·업무·레시피·같은 바이트의 파일 교체·쓰기 보호·TSF 조합을 거절했다. 같은 형식 재열기 후 원래 구역의 단 설정과 조판, 본문, 원본 파일 및 원래 레시피가 유지됐다. Undo는 한 번이었다.
- `window::window_model_agent_test::manual_macro_model_test::g088_model_fixed_columns_replays_and_publishes_atomically` (12.94초). 기존 같은 구역 AI 실행·기록 회귀.
- `window::window_form_copy_test::fixed_columns_macro_remaps_only_after_local_approval` (4.68초). 기존 수동 재매핑 회귀.
- `window::window_model_agent_test::manual_macro_model_test::g088_model_master_delete_replays_and_publishes_atomically` (14.18초). 기존 HWPX 활성 상속 거절 포함.

정규 설치본, 전체 테스트와 실제 공급자는 미검증이다.
