# 네이티브 표 열 삽입 통합 검증

`Jueony::insert_table_column`은 `TableColumnSide::Left` 또는 `Right`와 현재 버전을 받는다. 성공한 삽입은 새 버전, 표 주소, 삽입 열, 표 행·열 수가 포함된 `TableColumnReceipt` 한 건과 Undo 한 건을 만든다. 결과를 거절하면 현재 버전과 Undo/Redo 이력, HWP·HWPX 바이트가 유지된다. [통합 테스트](../tests/native_table_columns.rs) · [래퍼 열 삽입](../../../engine/rhwp-wrap/.dosa/table_columns.md)

검증용 `narrow-table.hwpx`는 고정 rhwp의 A4 기본 문서에서 생성한 합성 자료다. 첫 문단에 `표 앞`을 입력하고 `create_table_with_options_native`로 2행 2열, 너비 9,000 및 12,500 HWPUNIT를 설정했다. 마지막 본문은 `표 뒤😀`다. 행 우선 순서로 `ㄱ🙂 왼쪽`, `오른쪽`, `둘째 왼쪽`, `표😀서식`을 넣고 마지막 셀에 굵게·기울임·15pt를 적용했다. `export_hwpx_native_with_report`에서 내용 손실이 없음을 확인하고 저장했다. HWP 테스트 입력은 HWPX를 앱에서 열어 메모리에서 변환한 뒤 다시 연다. [합성 자료](../tests/fixtures/narrow-table.hwpx)

양쪽 삽입 후 실측 폭, 한글과 보조 평면 문자, 기존 서식, 앞뒤 본문을 확인한다. Undo와 Redo에서 각각 두 형식의 바이트와 버전 증가를 확인하고 저장한 HWP·HWPX를 다시 연다. 별도 기본 너비 표의 부적합한 범위, 오래된 버전, 폭 초과를 확인한다. 이미 존재하는 Redo로 셀 편집을 다시 적용하고 Undo에서 여분의 이력이 없는지 확인한다.

잠금 파일과 캐시를 사용한 Windows 앱 라이브러리 테스트 90개와 표 열·행 통합 테스트 4개가 통과했다. `build/rhwp-wrap/native-column-bridge-qa/cargo-test.log` SHA-256은 `707636531f8b06edd8ea030d468574a31fcd0753c98b5ccf438010777f6a7562`다.

**편집 → 표 왼쪽에 열 넣기 / 표 오른쪽에 열 넣기**에 연결했다. 실제 HWND에서 `ㄱ🙂 왼쪽` 셀을 클릭하고 양쪽 메뉴를 각각 실행했다. 새 열이 들어가도 같은 셀의 텍스트·캐럿과 TSF 입력 컨텍스트를 유지한다. 구조 변경의 Undo/Redo 뒤에는 위치가 다른 셀로 잘못 연결되지 않도록 구조가 바뀐 셀 선택을 해제한다. 본문 폭을 채운 기본 표에서 공간이 부족하다는 안내와 버전 유지, 합성 HWPX 원본의 바이트 보존도 확인했다. `build/rhwp-wrap/test-editor-columns-menu.log` SHA-256은 `dc1a029faa657f09b92b52504e01ddc53161ee69b2171f4d28f16830d5575a69`다.
