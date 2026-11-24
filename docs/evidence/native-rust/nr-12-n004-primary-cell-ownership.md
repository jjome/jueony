# N004 대표 셀 소유와 형상 변경

기준 9ca6fbed에 N006 동일 바이트 원본 교체 근거가 이미 포함됨을 확인했다. N004의 기존 merged_primary_paragraph 및 ReplacePrimaryTarget 계약을 조사했다. 포트는 현재 쪽의 지원되는 루트 표에서 가로 병합의 정확한 대표 좌표와 일반 단일 서식 문단을 사용한다. 일반 셀은 기존 일반 셀 읽기에 남고, 숨겨진 종속 좌표는 일반 읽기와 대표 셀 제안에서 모두 거절한다. 승인된 제안의 seal은 버전과 현재 셀·형식·원본을 대조한다. 메뉴·창 레지스트리와 제품 계약은 유지했다.

공식 255패치 엔진 14adbbf83c779371의 오프라인 캐시와 Windows GNU Rust 1.93.1로 build/rhwp-wrap/g098/build-n004-cell-contract.ps1 표적 빌드를 실행했다. 폐기 프로필에서 n004-cell-contract.exe n004_replace_primary split_primary_copy_failure --test-threads=1 --nocapture 2건 통과(n004-cell-contract-final.log). 합성 HWP/HWPX에서 일반 셀·대표 셀·숨은 좌표의 렌더와 읽기를 비교했다. 승인 캡처 뒤 병합 해제 시 이전 제안 거절 및 바이트 보존, 새 대표 제안의 정확한 적용·재열기, 이웃 보존·한 번 Undo를 확인했다. 복제본 실패 원복 기존 검사도 통과했다. 세로·중첩·복합 병합, 실제 HWND/외부 모델 및 한컴은 이 표적의 범위 밖이다.
