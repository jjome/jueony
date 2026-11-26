# NR-23/G088 바탕쪽 한 줄 치환의 AI 재생

기준 `2fc7c1f7ac61ec24e36bf9507109a738b888b996`. [스키마 24 수동 기록 근거](nr-23-g088-master-line-recording.md)의 기존 직접 소유·원문·서식 검증, 동일 형식 재열기 및 4쪽 단위 비교를 재사용한다. 기존 업무 매크로의 AI 재생과 별도 기록 저장 버튼에서 사용한다.

모델 입력은 `{"steps":[{"command":"replace_master_line","slot":1}]}` 한 개다. 응답은 같은 명령과 슬롯만 허용한다. 문구·형식·파일 경로·구역·서식과 기록 이름은 전송하지 않는다. 편집 승인에는 실제 파일과 구역, 형식, 문구 전후 값, 위치, 크기, 색, 굵기를 로컬로 표시한다. 업무·탭·캐럿·개정·원본 파일 신원과 편집 가능 여부 및 TSF를 적용 직전에 다시 확인한다. 별도 기록 저장은 편집과 같은 트랜잭션으로 처리한다.

실행 전 #16 receipt의 출처 `8390895be8a2cb1ae6f4980a1035227191140029`, 준비 엔진 ID `2d33cc40da36477e`, 256패치 및 receipt SHA256 `e87cd7d9d6f5eecc1d8fbf0373a0c9b9e3a581a6dbf3e3a8e2c60e888a875e51`을 확인했다. 기준 대비 오프라인 아카이브 기준의 엔진 패치 파일 차이가 없음을 대조하고 현재 래퍼 및 앱을 Windows GNU rustc 1.93.1로 컴파일했다.

## 검증 결과

가용 메모리 4,217,432 KiB 및 경쟁 컴파일·링크 0개를 확인한 뒤 단일 스레드 Windows 하니스를 링크했다. 하니스 SHA256은 `2447217269931f4c96b545e8f4984460d99a4daa5468f2f1ed7bf978a755fed4`이다. 아래 표적은 각각 `editor-master-line-ai-tests.exe --exact <표적> --include-ignored --test-threads=1 --nocapture`로 실행해 통과했다. 로그 디렉터리는 `build/rhwp-wrap/nr23-g088-columns/`이다.

- `window::window_model_agent_test::manual_macro_model_test::g088_model_master_line_replays_and_publishes_atomically` (11.15초). 두 형식 격리 HWND와 모의 WinHTTP localhost에서 정확한 명령·슬롯과 서버 저장 비활성화를 확인했다. 추가 문구가 있는 응답을 거절했고, 별도 편집 모달의 파일명·구역·형식·전후 문구·위치·크기·색을 읽었다. 전송·편집 취소, 늦은 선택·리비전·구역·탭·업무·레시피·파일 변경, 상위 폴더 보호, TSF 조합, 게시 잠금, 무기록 적용, 정상 적용·별도 게시, 같은 형식 재열기, 인접 쪽과 본문 및 단일 Undo를 검사했다.
- `window::window_form_copy_test::master_line_macro_replaces_existing_text_and_publishes_atomically` (7.30초). 기존 스키마 24 수동 기록 및 직접 소유/상속 거절 회귀.
- `window::window_model_agent_test::manual_macro_model_test::g088_model_master_position_replays_and_publishes_atomically` (11.02초). 기존 바탕쪽 위치 AI 회귀.
- `window::window_model_agent_test::manual_macro_model_test::g088_model_fixed_columns_replays_and_publishes_atomically` (13.96초). 기존 구역 단 AI 회귀.
- `window::window_form_copy_test::fixed_columns_macro_replays_both_directions_and_formats` (10.16초). 기존 7쪽 구역 단 비교 회귀. 별도 로그 `master-line-ai-fixed_columns_batch_control.log`.

바탕쪽 AI 표적은 두 쪽의 조판을 대조했다. 4쪽 배치의 기존 소스는 그대로 재사용했고, 바탕쪽 자체의 다중 배치 보강 표적은 3GiB 이상과 경쟁 빌드 없음이 동시에 확보되지 않아 실행하지 않았다. 정식 설치본, 전체 테스트, 실제 공급자는 미검증이다.
