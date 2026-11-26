# NR-11 G113 대표 글꼴의 HWPX 단일 슬롯 메뉴 후보

기준 `918e37dd4d331430f79c3a9c44ad7dd303576f18`. 기존 대표 글꼴 적용 메뉴가 현재 설정과 선택 검증을 거친 뒤, 열린 HWPX에서 이름이 없고 v2에서 단순 TTF로 확인된 슬롯 하나만 추가하도록 앱 포트를 연결했다. 이미 있는 참조는 언어별 기존 ID를 재사용한다. 증표가 있는 슬롯의 같은 이름 다른 종류와 중복 이름, 두 슬롯 누락, 테이블 한도·HWP 원시 데이터·지원 밖 범위는 기존 쓰기 전에 거절한다. v1은 기존 이름 적용만 사용하고, HWP의 누락 이름은 그대로 거절한다.

선언 추가와 선택의 글꼴 참조 변경은 편집 서비스의 한 변경 기록과 래퍼 원복 경계에서 실행한다. HWPX를 메모리에서 직렬화하고 내용 손실이 없어야 하며, 재열기 뒤 본문과 얼굴 테이블 지문, 선택 시작의 참조가 기대값과 달라지면 전체 작업을 원복한다. 기존 글자 편집과 다른 여섯 테이블의 raw/모델 지문 대조는 유지한다. 시스템 설치, 폰트 임베딩, upstream 및 HWP 저장 지원 확대는 없다.

## 실행 대기 표적

- 래퍼 `g113_single_hwpx_slot_transfer_is_checkpointed_and_hwp_is_rejected`는 앞선 41차 대상과 동일하며, 이 후보의 새 포트도 내부적으로 호출한다.
- `window::window_body_font::tests::g113_representative_menu_only_adds_one_verified_hwpx_slot`은 합성 A에서 정규 메뉴로 TTF 증표를 저장한 뒤 B에서 v1 누락 이름, HWP 누락 이름, 같은 이름 REP, HWPX 단일 슬롯 양성을 각각 구동한다. 양성은 같은 형식 재열기·A/B 원본·기존 선언·인접 참조 유지 및 한 Undo로 선언과 참조 복원을 단언한다.
- `window::window_body_font::tests::representative_fonts_win32_preserve_selection_and_round_trip_both_formats`는 기존 양형식·혼합 글꼴·오래된 현재 설정 회귀로 함께 실행한다.

`git diff --check` 통과. 이 후속 커밋의 Rust 및 HWND 실행은 새 대형 링크 순번까지 보류했다. 앞선 고정 래퍼와 이 후보의 런타임 결과는 따로 기록한다.
