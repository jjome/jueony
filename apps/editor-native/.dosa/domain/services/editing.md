# 문서 편집 서비스

이 문서는 예정된 `apps/editor-native/src/domain/services/editing.rs`와 대응한다. 키보드·메뉴·Agent가 같은 버전과 영역에서 같은 편집 규칙을 사용하도록 한다. [공개 파사드](../../jueony.md)

## 자기 계약과 사용 계약

`edit_document(EditRequest)`는 활성 문서와 기준 버전, 영역, 범위, 변경을 받는다. 변경이 반영된 새 버전과 영향 영역을 반환한다. 오류가 나면 원래 문서·선택·이력을 유지한다. 도메인 모델로 문서와 버전·범위를 판정하고 `DocumentEngine`의 현재 문서에 변경을 요청한다. 이력과 선택의 적용은 문서 편집 서비스에서 조율한다. 조판은 새 버전을 사용하고 결과를 반영할 때 현재 버전을 확인한다. [문서 엔진 어댑터](../../adapters/rhwp_wrap.md)

현재 `Editing::replace`는 문서 버전과 UTF-8 범위를 검증한다. 엔진 체크포인트를 확보한 뒤 `replace` 계약을 호출하고 성공한 변경만 이력과 새 버전에 반영한다. `restore`는 요청 버전과 이력 항목을 확인하고, 현재 상태를 확보한 뒤 엔진 복원이 끝난 경우에만 반대 방향의 스택과 새 버전을 기록한다. 선택과 조판 범위 통지는 후속 작업이다. [편집 서비스 구현](../../../src/domain/services/editing.rs) · [편집 이력](history.md)

문단 나누기·합치기는 버전을 먼저 비교하고, 입력 위치가 있는 경우 UTF-8 경계를 확인한다. `record_change`에서 체크포인트와 구조 편집 결과를 함께 사용해 성공한 경우의 버전과 캐럿을 반환한다. [문단 편집 테스트](../../../tests/native_paragraph_flow.rs)

빈 열 삽입도 기준 버전을 먼저 검증하고 `record_change`에 연결한다. 래퍼의 삽입 위치를 새 버전과 이력 한 건으로 기록한다. 범위·배치 오류가 나면 현재 버전과 Undo/Redo 스택이 유지된다. [열 삽입 검증](../../native_table_columns.md)

명시 너비로 표를 만들 때도 현재 버전과 체크포인트를 확인한 뒤 엔진을 호출한다. 성공하면 엔진이 확인한 표 주소·치수·폭과 새 버전을 함께 반환한다. 실패한 생성은 새 이력 항목을 만들거나 이미 존재하는 Redo를 지우지 않는다. [표 너비 통합 검증](../../native_table_width.md)

## 로컬 IPR · 본문 범위 교체

| 의도 | 의사 코드 | 예정 구현 위치 |
| --- | --- | --- |
| 사용자가 본 범위에만 적용한다 | 문서·버전·범위와 편집 가능한 영역인지 판정한다. 오래된 대상이면 종료한다. | `src/domain/services/editing.rs` 모델 호출 |
| 변경을 한 번 완료한다 | 엔진 계약으로 범위를 교체한다. 범위·엔진 오류를 요청 오류로 변환한다. Jueony의 이력과 선택을 같은 명령 결과에 반영할 준비를 마친 뒤 변경을 공개한다. | `src/domain/services/editing.rs` 엔진 호출과 반영 |
| 실행 취소와 표시가 같은 결과를 따른다 | 변경 버전과 실행 취소를 한 번 기록한다. 영향 범위로 조판을 요청한다. 전 버전의 화면 결과는 버전으로 걸러낸다. | `src/domain/services/editing.rs` 반환과 변경 알림 |

## 자기 계약과 사용 계약 · 표 변경과 PNG 쪽 승인

[균등 행·열](../../../src/domain/services/editing.rs#L1204)은 대상 리비전을 확인하고 변경이 필요한 경우에만 `record_change`를 사용한다. [A048/A049](../../../src/domain/services/editing.rs#L1061)는 대상 리비전을 확인하고, 호환 분할·결합 성공을 각각 하나의 편집 이력으로 기록한다. 분할은 뒤 표의 앱 주소를 반환한다. [HWP 치수 검증](../../../../../docs/evidence/native-rust/nr-15-g042-prepared-engine-40319052.md) · [분할 Win32](../../../../../docs/evidence/native-rust/nr-12-a048-win32-menu.md) · [결합 Win32](../../../../../docs/evidence/native-rust/nr-12-a049-win32-menu.md)

## 로컬 IPR · G063 승인과 Undo

[Jueony의 미리 보기와 적용](../../../src/jueony.rs#L725)이 인스턴스·리비전, 원본 쪽과 PNG 소유자 및 마지막 문단 끝 위치를 캡처한다. 다른 인스턴스 또는 오래된 문서는 적용 전에 거절한다. [특화 서비스](../../../src/domain/services/editing.rs#L2347)는 래퍼가 성공한 경우에만 버전과 캐럿을 반환하고 Undo 한 건을 기록한다. [양형식 저장·재열기와 실패 검증](../../../../../docs/evidence/native-rust/nr-13-g063-png-body-page-append.md)

## 로컬 IPR · G068 쪽과 함께 기록하는 변경

[`record_projected_change`](../../../src/domain/services/editing.rs)는 수동 편집과 같이 문서의 편집 정책을 잡고 체크포인트를 만든 뒤 변경을 실행한다. 바뀐 문서로 투영(승인된 Agent 편집이 보일 쪽)을 만든 다음에만 이력 한 건과 새 개정을 기록한다. 변경이나 투영이 실패하면 체크포인트로 되돌린다. 그러면 새 개정도 이력 항목도 생기지 않고 두 이력 더미가 그대로라, 이전에 보이던 쪽을 거절된 변경과 대조하지 않는다. 구역 기본 탭은 `set_section_default_tab_spacing_projected`가 이를 쓴다.
