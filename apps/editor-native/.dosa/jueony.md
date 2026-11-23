# Jueony 공개 계약

이 문서는 예정된 `apps/editor-native/src/jueony.rs`와 대응한다. Windows 앱과 도구 호출자는 문서의 생성·열기·편집·저장·출력을 요청한다. 파일 형식, 문서·버전 ID, 선택 범위, 편집이 끝났는지와 파일 저장이 확인됐는지가 공개 약속이다. [전체 설계](../../../docs/148-native-rust-architecture.md)

## 자기 계약과 사용 계약

| 호출 목적 | 정상 결과 | 실패와 효과 |
| --- | --- | --- |
| `open(Config)` | 준비 완료된 불투명 `Jueony` 반환 | 준비 실패 시 자원 정리와 실행 가능 여부 반환. |
| `create_document(NewDocument)` · `open_document(OpenDocument)` | 편집 가능한 문서 ID와 첫 버전 반환 | 손상·형식·읽기 권한·취소를 구별. 실패한 요청의 세션을 열지 않음. |
| `edit_document(EditRequest)` | 변경 결과와 새 문서 버전 반환 | 오래된 버전·범위·미지원·실행 실패를 구별. 요청 단위로 원문과 선택을 보존. |
| `save_document(SaveDocument)` | 실제 파일의 쓰기·재열기 검증을 마친 `SaveReceipt` 반환 | 외부 수정·권한·취소·갱신 이후 결과 불확실을 구별. 확인된 결과로만 바인딩과 변경 상태를 갱신. |
| `export_document(ExportDocument)` | 요청한 문서 버전의 출력 결과 반환 | 출력 경로 및 배치를 확인하고 출력 실패를 반환. 인쇄는 Windows 큐 제출 결과를 물리 인쇄 완료와 구별. |

이름은 첫 구현의 후보안이다. 파일 대화상자, TSF, 요청 wire 형식은 호출 앱의 경계에서 해석한다. 공개 계약에 Win32 핸들, `rhwp-wrap` 문서, 저장소 객체, provider getter를 노출하지 않는다. UI 이벤트 루프는 시간이 걸리는 요청을 비동기로 실행할 수 있다. 파사드 결과에 기록한 단계에서 완료를 판단한다. 작업 접수나 화면 상태 갱신만으로 저장·출력 완료를 표시하지 않는다.

현재 Rust 파사드는 기본 `open()`과 빈 문서 생성, 바이트 열기, 문단 조회·교체, 쪽 배치 조회, 바이트 인코딩, 문서 닫기를 제공한다. `encode_document`는 메모리의 형식 바이트를 반환한다. `open_file`, `save_document`, `save_new_file`은 선택 경로 및 현재 바인딩을 사용하고 실제 파일 검증에서 성공한 저장만 반환한다. 파일 대화상자와 출력은 후속 작업이다. [파사드 구현](../src/jueony.rs) · [실제 문서 왕복 테스트](../tests/native_document_flow.rs) · [파일 흐름 테스트](../tests/native_file_flow.rs)

`undo`와 `redo`는 같은 문서의 현재 버전을 요청받아 복원된 문서에 새 버전을 붙인다. 대상이 없거나 오래된 버전의 요청은 효과 없이 실패한다. 새 편집은 그 문서의 다시 실행 분기를 비운다. [이력 복원 테스트](../tests/native_history.rs)

`split_paragraph`와 `join_paragraphs`는 지원되는 같은 구역의 본문 문단을 편집하고 새 버전과 캐럿 위치를 반환한다. 한 번의 문서 이력으로 기록한다. 창 키보드 연결은 별도 작업이다. [문단 편집 테스트](../tests/native_paragraph_flow.rs)

`insert_table`과 `tables`는 본문에 직속 표를 넣고 현재 버전의 표 주소를 조회한다. `cell_paragraph`와 `replace_cell_text`는 표·행·열·문단 주소를 사용해 지원되는 셀의 텍스트를 읽거나 바꾼다. 변경 성공에서만 새 버전을 만든다. 셀 주소는 조회한 버전의 구조 안에서 유효하다. 마우스 위치를 셀에 연결하는 화면 편집은 후속 작업이다. [표 명령 통합 테스트](../tests/native_table_flow.rs)

`pdf_bytes`는 현재 문서 버전에서 지정한 쪽의 PDF 바이트를 반환한다. `export_new_pdf`는 새 PDF 경로에 쓰고 읽기 검증을 마치면 출력 버전과 경로를 반환한다. HWP·HWPX 편집 문서와 저장 바인딩은 계속 같은 버전을 사용한다. [PDF 저장 어댑터](adapters/pdf_file.md) · [출력 통합 테스트](../tests/native_pdf_flow.rs)

`caret_rect`는 지정한 버전과 본문 UTF-8 위치에 해당하는 실제 엔진 캐럿의 쪽 번호와 쪽 안의 DIP 좌표를 반환한다. 현재 버전이 달라졌거나 지원 범위 밖이면 오류를 반환한다. DPI·확대와 화면 좌표 변환은 표시·입력 경계가 맡는다. [캐럿 통합 테스트](../tests/native_caret_flow.rs)

`hit_test_body`는 반대 방향으로, 현재 문서 버전의 쪽 안 DIP 위치에서 본문 UTF-8 위치를 찾는다. 쪽 바깥과 본문에 속하지 않는 영역은 `None`이다. 오래된 버전, 잘못된 좌표와 없는 쪽은 각각 실패로 반환한다. [좌표 통합 테스트](../tests/native_caret_flow.rs)

`set_body_character_format`은 현재 버전의 본문 UTF-8 범위에서 굵기와 기울임 가운데 지정된 속성을 반영한다. 실제 서식을 바꾼 경우만 이력과 버전을 추가한다. 조판 결과는 Windows에 글꼴의 두 속성을 전달한다. [글자 서식 통합 테스트](../tests/native_character_format.rs)

`body_character_format_at`은 현재 버전의 본문 위치의 유효 굵기·기울임을 반환한다. 문단 끝에서는 마지막 글자, 빈 문단에서는 상속 서식을 읽는다. 잘못된 UTF-8 위치와 이전 버전은 각각 오류를 반환한다.

`find_body_text`는 현재 문서 버전에서 일반 본문을 문서 순서대로 찾는다. 대소문자를 구별하고 겹치지 않는 일치 범위 최대 4,096개와 추가 결과 여부를 반환한다. 표나 컨트롤을 포함한 문단은 건너뛴다. 결과는 문서 버전과 UTF-8 바이트 범위로 표시한다. [본문 찾기 검사](../tests/native_body_search.rs)

`replace_all_body_text`는 동일한 조건에서 현재 버전의 일치 범위를 한 변경으로 바꾼다. 4,096개를 넘으면 전체 요청을 거절하고, 실제 변경 건수와 문서 버전을 반환한다. 빈 검색어와 이전 버전은 오류다. [모두 바꾸기 통합 검사](../tests/native_body_search.rs)

`section_page_setup`과 `set_section_page_setup`은 현재 버전의 일반 한 단 구역에서 용지·방향·여백을 정확한 물리 단위로 조회하고 변경한다. 실제 변경 한 건을 히스토리에 기록한다. [용지 변경 통합 검사](../tests/native_page_setup.rs)

`insert_table_row`는 일반 표의 0부터 시작하는 행 위치에 빈 행을 넣고 새 버전, 표 주소와 크기를 반환한다. 한 번의 Undo/Redo로 복원한다. [표 명령 통합 검사](../tests/native_table_flow.rs)

`insert_table_column`은 현재 버전과 표 주소, 기준 열 번호, 왼쪽 또는 오른쪽을 받아 빈 열 하나를 삽입한다. 반환값은 새 버전과 삽입 열, 결과 표 크기를 담는다. 기존 열의 너비를 유지하며, 새 열 공간이 부족하거나 주변 배치가 바뀔 때 `TableColumnWouldChangeLayout`을 반환한다. [열 삽입 검증](native_table_columns.md)

`insert_table_with_width`는 현재 버전과 본문 위치, 행·열 수, `PageLength` 너비를 받아 표를 한 번의 편집으로 만든다. 새 표 주소와 실제 치수를 `TableCreationReceipt`로 반환한다. 폭이 허용 범위를 벗어난 경우와 실제 표가 한 쪽 본문에 들어가지 않는 경우를 구분한다. [표 너비 통합 검증](native_table_width.md)

`set_body_underline`은 현재 버전의 일반 본문에 단일 밑줄을 적용하거나 해제한다. `body_underline_at`은 단일 밑줄, 없음, 다른 밑줄을 구별한다. [서식 통합 검사](../tests/native_character_format.rs)

`source_locations`는 현재 문서 버전의 읽을 수 있는 본문·표 셀 위치를 반환한다. 호출자는 `source_text`에 조회할 위치를 지정한다. 읽기는 새 버전과 이력을 만들지 않는다. [앱 문서 원문 검사](../tests/native_source_flow.rs)

`cell_caret_rect`와 `hit_test_cell`은 현재 버전의 직접 표 셀을 대상으로 한다. 캐럿은 일반 본문과 같은 쪽 안 DIP 좌표를 쓰며 셀 위치는 별도 주소로 표현한다. [셀 위치 통합 검사](../tests/native_cell_geometry.rs)

## 로컬 IPR · 열기

사용 가능한 편집기를 얻는다는 의도는 `open(config)`에서 비공개 host 준비 요청, 준비 완료된 host를 넣은 값 반환 또는 준비 오류 반환의 순서로 표현한다. 생성 과정과 수명은 host의 계약이 설명한다. 각 문서 요청은 해당 서비스로 위임한다. `src/jueony.rs`의 선언·host 호출·결과 반환에 구현 근거를 연결한다. [host 조립](host.md) · [편집 서비스](domain/services/editing.md)
