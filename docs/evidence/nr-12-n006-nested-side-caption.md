# NR-12 N006 중첩 표 왼쪽·오른쪽 캡션 수동 편집

기준 `194cfcdd5`. 고정 엔진 `2d33cc40da36477e`(256패치). 메뉴 1839는 한 쪽 문서의 깊이 1 중첩 표에서 선택 셀의 소유자를 확인하고, 전체가 보이는 좌우 한 줄 캡션에서 실제 방향을 입력창과 승인창에 표시한다. 위·아래 메뉴와 AI 도구는 기존 방향 계약을 사용한다.

글자 모양 하나와 스칼라별 동일 UTF-16 폭으로 한정한다. 기존 공개 모델 경로의 소유권, 캡션·셀·쪽 박스, 본문·리소스, 원자적 저장·동형식 재열기 대조를 사용한다. 길이는 같아도 글줄 박스나 이웃 배치가 바뀌는 치환은 원복한다. 기존 셀·탭·업무 및 원본 파일 결속을 승인 직전에 다시 검사한다.

## 재현

- 고정 엔진 준비 후 `cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --jobs 1 table_projection::paper_boundary_tests -- --test-threads=1 --nocapture`. 동일 Windows 래퍼 표적 5개가 통과했다. HWP·HWPX의 네 방향, 좌우 글줄 박스와 복합·잘림 보호, 잠긴 표·길이·폭·방향 거절, 동명 이웃을 그대로 두는 좌우 편집과 같은 형식 재열기를 확인했다.
- `native-isolated-desktop-tests`와 `model-loopback-tests`를 켠 격리 Windows 러너의 `native_n006_ native_openai_n006_ --test-threads=1` 표적 4개가 통과했다. HWP·HWPX에서 메뉴 1839의 실제 좌우 표시, 취소, 동일 바이트 원본 교체 거절, 승인 뒤 한 번 Undo·Redo와 각 상태의 동형식 재열기를 확인했다. 원본 바이트와 위·아래 수동 메뉴 및 AI 도구·방향·고정 슬롯 회귀도 확인했다. 가용 메모리 3GiB 이상에서 순차 링크했다. 스크립트와 원시 출력은 작업트리의 `build/nr12-n006-side`에 있다.
