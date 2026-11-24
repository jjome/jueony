# G098 병합 행 경계 보호

기준 `336f26e5`, ref `codex/jueony-02-g098-row-heights`. 현재 행 삽입과 행·열 삭제는 공통 `supports_simple_table_grid`에서 모든 셀의 span을 1로 제한한다. G068 관련 기존 행 삭제 호출 역시 이 경계를 사용한다. 독립 셀에서 두 행의 개별 높이를 읽을 수 있어도 현행 래퍼는 병합 표의 행 편집을 거절한다.

합성 루트 2×2 표의 가로 및 세로 병합을 각각 HWP/HWPX로 저장해 다시 열었다. 각 행의 독립 셀 높이가 양수임을 확인했으며 병합 경계의 행 삽입·삭제와 존재하지 않는 표 주소를 거절한 뒤 저장 바이트가 같았다. 초기 시료에서 행 높이 합을 공통 높이와 같다고 가정했으나 포맷 재열기에서 달라 그 가정을 제거했다. 독립 합이 공통 높이와 정확히 맞는 병합 편집 성공은 검증하지 못했다. 저장 가능한 병합 행 편집을 새로 열거나 높이 계산 제품 코드를 변경하지 않았다.

Windows GNU Rust 1.93.1과 기존 준비 엔진 `51a97fdb577378f1`의 오프라인 캐시를 재사용했다. 합성 자료와 별도 작업 경로만 사용했다.
- `build/rhwp-wrap/g098/run.ps1` — `wrapper.exe table_rows::tests --nocapture --test-threads=1`, 4건 통과. 병합/보호 거절, 크기 초과 원복, 일반 행 삽입 높이와 양형식 재열기. 로그 `final.log`.
- `build/rhwp-wrap/g098/run-flow.ps1` — `table-flow.exe --test-threads=1 --nocapture`, 2건 통과. 일반 행 삽입의 한 단계 Undo/Redo와 양형식 재열기. 로그 `flow.log`.

병합 행 편집의 성공·높이 동기화와 그 Undo/Redo, 다른 유효 표로 전환하는 HWND 경계, G042는 남아 있다.
