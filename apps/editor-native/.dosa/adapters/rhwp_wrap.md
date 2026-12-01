# rhwp-wrap 기반 문서 엔진 어댑터

이 문서는 `apps/editor-native/src/adapters/rhwp_wrap.rs`와 대응한다. Jueony 문서 서비스의 소비자 계약 `DocumentEngine`을 구현하고 독립 라이브러리 `rhwp-wrap`의 공개 API를 사용한다. [래퍼 공개 계약](../../../../engine/rhwp-wrap/.dosa/lib.md)

## 자기 계약과 사용 계약

Jueony의 문서 수명에는 문서 ID와 버전, 선택 및 이력이 있다. 어댑터는 그 참조를 래퍼의 문서 핸들과 연결해 대상 영역·범위와 편집, 결과·오류를 번역한다. Jueony가 정하는 버전과 파일 바인딩은 그대로 유지한다. 두 경계의 값에 의미 차이가 없는 경우 불필요한 변환 타입과 별도 복사를 추가하지 않는다. 각 서비스는 `DocumentEngine`의 완료·실패를 사용한다. `rhwp-wrap`의 값·오류는 서비스 구현이나 공개 Jueony 타입까지 이어지지 않는다.

## 로컬 IPR · 엔진 호출

1. 소비자 계약의 문서와 영역을 찾는다. 없으면 계약에서 정한 대상 오류를 반환한다.
2. 래퍼 호출에 맞게 대상과 편집을 필요한 만큼 번역한다. 래퍼의 동기 결과를 받는다.
3. 성공은 변경된 문서 영역과 조판·형식 정보를 보존해 반환한다. 실패는 소비자가 처리할 수 있는 범위·지원·실행 오류로 반환한다.

실제 선언·호출과 양방향 번역 본문을 `src/adapters/rhwp_wrap.rs`에 연결한다. 엔진 위치 단위, HWP 오류 표현과 공급자 리소스의 번역은 래퍼 쪽의 소유다. [rhwp 번역 어댑터](../../../../engine/rhwp-wrap/.dosa/rhwp.md)

앱이 소유한 표·셀 주소는 래퍼 주소로 변환한다. 바뀐 범위에서 래퍼가 반환한 셀 캐럿과 변경 여부를 편집 서비스에 돌려준다. 엔진의 보호·병합·주소 거절은 문서 오류로 번역한다. [어댑터 구현](../../src/adapters/rhwp_wrap.rs) · [표 명령 통합 테스트](../../tests/native_table_flow.rs)

열 삽입은 래퍼가 확인한 삽입 열 번호와 표 크기를 반환한다. 너비 초과와 배치 변경은 `TableColumnWouldChangeLayout`으로 전달하고, 없는 표나 열은 `InvalidRange`로 전달한다. [열 삽입 검증](../native_table_columns.md)

명시 너비 표 생성은 앱과 래퍼의 `PageLength` 값을 같은 단위로 전달한다. 래퍼가 확인한 표의 주소·치수·폭을 반환한다. 범위를 벗어난 너비는 `InvalidTableWidth`, 조판에 맞지 않는 결과는 `TableCreationWouldChangeLayout`으로 전달한다. [표 너비 통합 검증](../native_table_width.md)

## 자기 계약과 사용 계약 · 표 치수와 호환 분할·결합

[G042 어댑터 메서드](../../src/adapters/rhwp_wrap.rs#L852)는 앱의 표 주소와 축 범위를 바꾸어 래퍼의 `equal_*_pending` 및 `equalize_*`에 넘긴다. [A048/A049 메서드](../../src/adapters/rhwp_wrap.rs#L743)는 앞뒤 표 주소를 개별 변환하고 분할의 뒤 표 주소를 앱 주소로 돌려준다. 지원·범위·엔진 실패는 공통 `edit_error`로 번역한다.

## 로컬 IPR · G063의 특화 호출

G063 쪽 단위 포트는 일반 `DocumentEngine`의 PNG 삽입과 별개다. [Host 식별](../../src/host.rs#L565)이 현재 버전의 래퍼 문서에서 소유자를 확인하고, [RhwpWrap 특화 편집 서비스](../../src/domain/services/editing.rs#L2347)가 공개 래퍼에 직접 연결한다. 대상 위치와 결과 캐럿을 양방향 변환하며 지원 밖·범위 오류·엔진 실패를 구분한다. [양형식 검증](../../../../docs/evidence/native-rust/nr-13-g063-png-body-page-append.md)

### R04 오류 번역과 엔진 타입 격리 시험

어댑터가 받는 래퍼 오류는 모두 하나의 `DocumentError`가 된다. 없는 대상은 잘못된 범위나 쪽, 이 빌드가 다루지 않는 내용은 `Unsupported`, 실패한 갱신·복구는 `EngineFailure`다. `every_wrapper_error_translates_to_its_jueony_error`가 열기·인코딩·배치·읽기·편집·그림·각주·필드·책갈피·메모·머리말·셀 위치·표 날짜·표 계산·글자 모양 조회·용지·표 구조·PDF 내보내기의 모든 갈래를 고정한다. 열기와 인코딩 번역은 이 시험을 위해 이름 있는 함수(`open_error`, `encode_error`)로 꺼냈고, 암호 보호 형식 어댑터도 같은 `encode_error`를 쓴다. `the_engine_contract_opens_its_own_bytes_and_translates_invalid_input`은 계약으로 자기 양형식 바이트를 다시 열고, 빈 바이트·알 수 없는 바이트·빈 복합 파일 머리·범위 밖 쪽이 각각 `InvalidDocument`·`Unsupported`·`InvalidDocument`·`InvalidPageRange`인지 본다. 앱 쪽 제품 코드가 래퍼 크레이트 이름을 쓰지 않는지는 [격리 시험](../../tests/native_r04_engine_isolation.rs)이 소스를 훑어 확인한다.
