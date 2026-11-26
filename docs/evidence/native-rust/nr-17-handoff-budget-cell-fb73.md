# NR-17 / NR-26 · 결재 제출본에서 장비비 셀로 이동

기준 `fb73396d0b8abf9e767f4045cfd7878100ad51ba`. 인수인계 코퍼스의 1구역 1쪽 평면 2×2 표, 2행 2열 장비비 `12,000,000원 → 14,500,000원`을 기존 이력 Win32 구동기로 한 흐름에서 검사한다. [입력 좌표 근거](nr-26-a5accd68-workspace-corpus.md) · [선행 18차 실제 실행](nr-17-handoff-history-win32-39d3.md)

새 표적은 HWP와 HWPX마다 같은 폐기 업무 루트 안의 합성 파일을 편집기 저장 명령으로 저장한다. 왼쪽 이력 버튼에서 해당 Git 버전에 `결재 제출본`을 붙인 뒤, 장비비 셀만 합성 클립보드 포트 한 번으로 바꾸어 다시 저장한다. 각 디스크 스냅샷 SHA-256을 해당 Git 버전과 대조하고 이웃 장비비 이름 셀을 재열어 확인한다. 시스템 클립보드는 사용하지 않는다.

이력 UI에서 같은 이름을 골라 뜬 현재↔과거 비교에 정확한 두 금액과 2행 2열이 함께 표시되는지 단언한다. 이어 그 비교의 우측 `현재 표 셀로 이동` 버튼(1732)을 클릭하고, 프리뷰의 1구역 1쪽 2행 2열 주소·셀 포커스·셀 시작 캐럿의 페이지 좌표를 저장본에서 읽은 좌표와 대조한다. 업무 전환 뒤 같은 버튼을 다시 누르면 제거되며, 활성 탭·리비전·본문 위치가 보존되어야 한다. 한 번 Undo로 장비비 이전값, 한 번 Redo로 현재값을 확인한 뒤 두 Git 지문과 현재 디스크 지문을 재확인한다. 이 시나리오의 평면 셀 위치 표시는 기존 프리뷰의 포커스와 캐럿으로 판정한다.

Windows GNU Rust 1.93.1에서 19차 R03의 257패치 기능 활성 라이브러리와 의존성을 읽기 전용으로 참조해 현재 후보 시험 소스를 `rustc --test --emit=metadata`로 검사했다. 종료 0, 오류 0, 경고 44. 기준과 캐시 사이 일부 비관련 시험 및 래퍼 코드가 달라 이 검사를 정확 기준 제품 실행으로 집계하지 않는다. `build/nr17-budget-history-fb73/editor-type.log` SHA-256 `08EE5428493E15B74209AC8727D4063132DDF6E3864CCD41751870D9846F8736`. 새 링크와 실제 HWND 실행은 다음 슬롯 대기이며, 장비비 파일 해시는 시험 실행 시 stdout에 기록된다. 제품 코드·설치·사용자 파일은 변경하지 않았다.

    cargo test --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests window::history_comparison::tests::approval_submission_history_jumps_to_exact_budget_cell_in_both_formats -- --exact --include-ignored --test-threads=1 --nocapture
