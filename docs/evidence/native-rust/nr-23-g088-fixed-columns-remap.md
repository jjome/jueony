# NR-23/G088 스키마 23 고정 단의 명시적 구역 재매핑

기준 `554d5df37170370db9de0cd362b040a3e4ab2fd1`. [레거시 구역 반복 작업](../../64-section-repeat-work.md)의 직접 대상 선택 원칙을 따른다. 기존 업무 매크로에서 단 기록을 실행한다. 다른 구역에 적용하려면 현재 표시 중인 해당 구역의 일반 본문에 선택 영역 없이 캐럿을 둔다. 별도 모달에 기록된 구역과 선택한 구역, 현재와 제안된 단 수·간격을 표시한다. 같은 구역 재생은 기존 검토를 사용하며 AI의 기존 구역 일치 조건을 유지한다.

기록의 형식과 기존 단 수·간격이 현재 선택한 구역과 일치해야 한다. 같은 형식 사본을 재열어 한 쪽에 머무는지 확인하고 대상 밖 조판을 4쪽씩 대조한다. 적용 직전 캐럿과 실제 표시 쪽, 문서 개정·편집기·탭·업무·정의·기록·파일·쓰기 권한과 TSF를 다시 확인한다. 적용은 기존 저장 형식·레시피 바이트나 기록 구역을 바꾸지 않는다. 승인한 재매핑의 결과를 기존 정의에 게시할 수도 없다.

## 검사

기존 256패치 오프라인 아카이브와 Windows GNU rustc 1.93.1로 현재 래퍼와 앱을 컴파일했다. 가용 3,451,064 KiB와 경쟁 컴파일·링크 0개를 확인하고 단일 스레드로 링크했다. 하니스 SHA256은 `23617e8ddeebc8a21e63bc87fc56095a71138734feec1047228b343985c2364c`이다. 링크 시작 후 테스트 파일의 미사용 import 한 줄을 정리했다. 실행 로직에는 차이가 없다.

`editor-column-remap-tests.exe --exact <표적> --include-ignored --test-threads=1 --nocapture`로 아래 3개가 통과했다. 로그 위치는 `build/rhwp-wrap/nr23-g088-columns/column-remap-<함수>.log`다.

- `window::window_form_copy_test::fixed_columns_macro_remaps_only_after_local_approval` (5.46초). HWP·HWPX 합성 세 구역에서 기록 구역 1을 명시 선택 구역 2로 적용했다. 확인 모달 내용과 취소, 모호한 텍스트 선택, 늦은 캐럿·원본 파일·업무·상위 폴더 권한 변경, 다른 형식 및 이미 목표 상태인 단 수 거절을 확인했다. 같은 형식 사본 재열기 후 구역 2 조판만 달라졌고 구역 1·3 조판과 세 구역 본문, 원본 및 레시피 바이트가 유지됐다. Undo는 한 번이었다.
- `window::window_form_copy_test::fixed_columns_macro_replays_both_directions_and_formats` (8.98초). 기존 같은 구역과 양방향·다중 조판 배치 회귀.
- `window::window_model_agent_test::manual_macro_model_test::g088_model_fixed_columns_replays_and_publishes_atomically` (15.02초). 기존 같은 구역 AI 실행 회귀.

정규 설치본, 전체 테스트, 실제 공급자 실행은 미검증이다.
