# 네이티브 표 너비 통합 검증

`Jueony::insert_table_with_width`는 현재 문서 버전과 본문 위치, 행·열 및 `PageLength` 너비로 빈 표를 만든다. 너비는 1/7200인치 단위의 열 합계다. `TableCreationReceipt`에는 새 버전과 표 주소, 행·열 수, 정확한 폭이 담긴다. 기존 `insert_table`은 기본 너비로 표를 만든다. [명시 너비 래퍼](../../../engine/rhwp-wrap/.dosa/table_creation.md)

이력은 성공한 표 생성 한 번을 기록한다. 엔진이 열을 담을 수 없는 너비는 `InvalidTableWidth`, 표 전체가 한 쪽 본문에 들어가지 않는 결과는 `TableCreationWouldChangeLayout`이다. 두 오류 모두 문서 버전, HWP·HWPX 직렬화 바이트와 기존 Undo/Redo를 유지한다.

통합 테스트는 별도 사용자 파일 없이 A4 본문과 폭 21,501의 2×2 표를 만든다. 양형식 입력과 출력에서 열 폭 10,751·10,750, 정확한 표 및 첫 셀 주소와 앞뒤 한글·보조 평면 문자를 확인한다. 한 번의 Undo/Redo로 두 형식의 바이트가 정확히 복구되는지, 같은 위치의 기본 생성이 기본 폭을 사용하는지, 명시 폭 표에 기존 열 너비를 유지한 채 새 열을 넣을 수 있는지 확인한다. 너비 오류와 쪽 경계 초과 뒤에는 기존 Redo의 본문 편집을 다시 실행한다. [통합 테스트](../tests/native_table_width.rs)

Windows Cargo에서 앱 라이브러리 90개와 표 너비·열·행 및 셀 통합 테스트 6개가 통과했다. 라이브러리의 기존 조건부 테스트 2개가 제외됐다. `build/rhwp-wrap/native-table-width-qa/cargo-test.log` SHA-256은 `6705c88ddbc81449147b333391eeecb71bc5b4376951050c207f9f06dd4769dd`다.
