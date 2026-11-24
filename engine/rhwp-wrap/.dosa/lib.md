# rhwp-wrap 공개 계약

이 문서는 `engine/rhwp-wrap/src/lib.rs`와 대응한다. 호출자는 Jueony의 문서 어댑터다. 한글 문서를 생성하거나 읽고, 문서 구조를 바꾸고, 조판 결과와 파일 바이트를 얻는 Rust 라이브러리를 제공한다. 고정 엔진을 같은 프로세스에서 직접 연결한다. [공개 코드](../src/lib.rs) · [Jueony 설계](../../../docs/148-native-rust-architecture.md)

## 자기 계약

현재 계약은 A4 기본 템플릿, 일반 본문의 텍스트 교체·문단 나누기·합치기, 기본 표 삽입·셀 편집과 쪽 미리보기 및 PDF 내보내기를 지원한다.

| 요청 | 결과와 완료 | 실패와 효과 |
| --- | --- | --- |
| `new_document(NewDocument::A4Portrait) -> Result<Document, CreateDocumentError>` | A4 세로 기본 템플릿의 편집 가능한 문서 반환 | 엔진 준비 실패. 반환 전 부분 상태 해제. |
| `open_document(&[u8]) -> Result<Document, OpenDocumentError>` | 입력 바이트에서 형식을 확인하고 편집 가능한 문서 반환 | 미지원 형식, 손상, 보호된 문서와 처리 실패를 구별. 파일 경로와 입력 바이트는 호출자가 소유. |
| `Document::paragraph_text(BodyParagraph) -> Result<&str, ReadDocumentError>` · `read_text(TextRange) -> Result<String, ReadDocumentError>` | 본문 한 문단 또는 유효 범위의 텍스트 반환 | 문단 위치와 UTF-8 범위를 검증한다. |
| `Document::editable_body_paragraphs()` | 구역·문단 순서로 일반 본문의 주소와 UTF-8 문자열을 순회한다. | 빈 일반 문단을 포함한다. 표·필드·주석·제어 문자가 있는 문단을 건너뛰고 이후 문단의 주소를 유지한다. |
| `Document::source_locations()` · `source_text(DocumentSourceLocation)` | 구역별 본문과 직속 표 셀의 주소를 차례대로 반환하고, 명시적으로 선택한 주소에서만 UTF-8 원문을 빌려준다. | 빈 문단도 주소로 표시한다. 개체·주석·제어 문자, 보호·병합·중첩·양식 셀 등 지원 범위 밖 데이터는 선택해도 원문을 반환하지 않는다. |
| `Document::section_header_footers(usize)` | 구역이 직접 선언한 머리말과 꼬리말의 본문 소유 주소와 적용 쪽을 본문 순서대로 반환한다. | 같은 종류와 적용 쪽의 선언이 중복되면 오류를 반환한다. 다른 구역에서 상속되거나 개체 안에 있는 머리말·꼬리말의 주소는 조회 대상 밖이다. |
| `Document::header_footer_text(HeaderFooterAddress)` · `replace_header_footer_text(HeaderFooterAddress, Range<usize>, &str)` | 단일 일반 문단인 기존 머리말·꼬리말의 UTF-8 문자열을 읽고, 교체가 끝난 바이트 위치를 반환한다. | 다문단, 개체, 주석, 제어 문자와 잘못된 주소·범위를 거절한다. 선택 범위 밖의 서식과 다른 선언을 보존한다. |
| `Document::replace_body_text_ranges(&[TextRange], &str)` | 편집 전 문단의 겹치지 않는 UTF-8 범위들을 한 번에 교체하고 실제 변경 건수를 반환한다. | 빈 범위, 잘못된 경계, 중복·겹침과 지원하지 않는 문단은 적용 전에 거절한다. 실패 시 앞서 바꾼 문단도 복원한다. |
| `Document::apply(DocumentEdit) -> Result<AppliedEdit, EditDocumentError>` | 본문 텍스트 교체, 문단 나누기·합치기 또는 기본 표 삽입을 완료하고 영향 문단을 반환 | 대상·범위·지원 여부와 엔진 실패를 구별한다. 엔진 실패 시 스냅샷을 복원하고 복원 실패는 별도로 전달한다. |
| `Document::insert_table_with_width(TextPosition, u16, u16, PageLength)` | 명시한 폭과 합이 정확히 일치하는 열로 빈 표를 만들고 표 주소와 결과 행·열 수, 폭을 반환한다. | 일반 가로쓰기 한 단에서 표 전체가 한 쪽 본문에 들어갈 때 적용한다. 잘못된 폭, 배치 변경과 편집 오류를 구분한다. [명시 너비의 표 생성](table_creation.md) |
| `Document::tables_in_paragraph(BodyParagraph)`, `cell_paragraph_text(CellParagraph)`, `read_cell_text(CellTextRange)` | 본문 직속 표의 주소, 단일 셀 문단 전체 또는 요청 범위의 텍스트를 반환 | 없는 주소, 병합 영역과 개체가 든 셀 문단은 조회할 수 없다. 범위는 UTF-8 경계에서 확인한다. |
| `Document::insert_table_row(TableAddress, u16)` | 본문 표의 0부터 시작하는 삽입 위치에 빈 행을 추가하고 삽입 위치와 결과 행·열 수를 반환한다. 현재 행 수는 끝에 추가하는 위치다. | 일반 단일 쪽 표만 변경한다. 기존 표 주소와 셀의 내용·서식을 보존하고 삽입 위치 이후의 셀은 한 행씩 이동한다. |
| `Document::insert_table_column(TableAddress, u16, TableColumnSide)` | 본문 표의 0부터 시작하는 기준 열 왼쪽 또는 오른쪽에 같은 너비의 빈 열을 삽입한다. 삽입 열과 결과 행·열 수를 반환한다. | 기존 열 너비와 셀 내용·서식을 보존한다. 표가 원래 본문 영역을 넘거나 다른 배치를 바꾸면 복원하고 `WouldChangeLayout`을 반환한다. [표 열 삽입](table_columns.md) |
| `Document::pictures_in_paragraph(BodyParagraph)` · `body_png_picture(PictureAddress)` | 본문의 직속 그림 주소를 찾고 내장 PNG의 원본 바이트, 픽셀 크기와 문서의 물리 치수를 돌려준다. | 다른 그림 형식, 외부 링크 또는 제한 안에서 읽을 수 없는 데이터는 PNG 조회 범위 밖이다. |
| `Document::insert_inline_png(TextPosition, PageLength, PageLength, &[u8])` | 일반 본문 UTF-8 경계에 정지 PNG를 글자처럼 삽입한다. 너비와 높이는 1/7200인치 단위다. | 유효한 PNG와 본문 영역을 확인한다. 삽입을 확정할 수 없으면 원본과 자산 등록 상태를 복원한다. |
| `Document::replace_cell_text(CellTextRange, &str) -> Result<AppliedCellEdit, EditDocumentError>` | 단일 셀 문단에서 범위를 교체하고 편집 여부와 캐럿을 반환 | 병합·보호·필드·개체·세로쓰기 등 별도 계약이 필요한 편집을 거절한다. 적용 실패는 스냅샷에서 복원한다. |
| `Document::checkpoint()`, `restore_checkpoint(&DocumentCheckpoint)`, `discard_checkpoint(&DocumentCheckpoint)` | 문서 내용과 서식을 캡처하고 같은 문서에 반복 복원하거나 즉시 해제한다. | 다른 문서 또는 이미 해제한 토큰을 거절한다. 활성 체크포인트가 가득 차면 새 체크포인트 생성이 실패한다. |
| `Document::layout(PageRange) -> Result<PageLayout, LayoutDocumentError>` | 전체 쪽 수, 지정 쪽의 크기와 수평 텍스트 런, 표 경계와 단일 셀의 표시 영역을 반환 | 쪽 범위와 조판 실패를 구별한다. |
| `Document::section_page_setup(usize)` · `set_section_page_setup(usize, SectionPageSetup)` | 현재 구역의 용지 크기, 방향과 여백을 정확한 물리 단위로 읽거나 변경한다. | 적용은 일반 가로쓰기 한 단 구역에 한정한다. 없는 구역, 본문 공간이 사라지는 값, 원본을 보존할 수 없는 구조를 구별한다. |
| `Document::caret_rect(TextPosition) -> Result<CaretRect, CaretRectError>` | 확정된 본문 텍스트의 UTF-8 위치를 쪽 번호와 쪽 좌상단 기준 DIP 캐럿 위치·높이로 반환 | 없는 문단, 잘못된 바이트 경계, 개체가 포함된 문단과 좌표 계산 실패를 구별한다. |
| `Document::hit_test_body(page_index, x, y) -> Result<Option<TextPosition>, BodyHitTestError>` | 쪽 좌상단 DIP 좌표에서 그 줄에 가장 가까운 일반 본문 UTF-8 위치를 반환 | 잘못된 쪽 번호, 비유한 좌표와 조판 실패를 구별한다. 쪽 밖, 표나 특별 영역의 위치는 반환하지 않는다. |
| `Document::cell_caret_rect(CellTextPosition)` · `hit_test_cell(page_index, x, y)` | 쪽 좌상단 DIP 캐럿 좌표를 조회하거나 화면의 셀 내부 점에서 최근접 UTF-8 경계를 찾는다. | 직속 표의 보호되지 않은 가로쓰기 단일 일반 문단만 지원한다. 지원하지 않는 내용이나 셀 밖을 클릭하면 적중 결과가 없다. [셀 텍스트 좌표](cell_geometry.md) |
| `Document::set_body_character_format(TextRange, CharacterFormat)` | 한 본문 문단의 UTF-8 범위에 굵기와 기울임 서식을 지정한다. 조판 텍스트 런은 두 속성을 반환한다. | 지정하지 않은 속성과 선택 범위 밖의 서식은 유지한다. 빈 범위와 이미 같은 서식은 변경으로 기록하지 않는다. |
| `Document::body_character_format_at(TextPosition)` | UTF-8 경계에서 실제 굵기와 기울임을 조회한다. | 문단 끝은 앞 문자, 빈 문단은 문단의 상속 서식을 조회한다. 유효하지 않거나 지원하지 않는 위치는 오류로 반환한다. |
| `Document::set_body_underline(TextRange, bool)` · `body_underline_at(TextPosition)` | 검정 단일 실선 밑줄을 적용하거나 해제하고 현재 상태를 조회한다. 조판 텍스트 런에도 밑줄 상태가 포함된다. | 기존 윗줄, 다른 모양이나 색의 밑줄은 `Other`로 전달한다. 해당 글자가 포함된 범위의 밑줄 변경은 거절한다. |
| `Document::export_pdf(PageRange) -> Result<Vec<u8>, PdfExportError>` | 지정한 쪽을 순서대로 포함하는 인쇄용 PDF 바이트를 반환 | 빈 범위와 유효하지 않은 쪽을 거절한다. 변환 실패 또는 쪽 누락을 오류로 반환한다. 파일 출력은 호출자가 맡는다. |
| `Document::encode(DocumentFormat) -> Result<Vec<u8>, EncodeDocumentError>` | HWP 또는 HWPX 바이트를 완성해 반환 | 엔진이 감지한 내용 손실과 직렬화 실패를 구별한다. 파일 쓰기와 바인딩은 호출자가 맡는다. |

`Document`는 엔진 문서를 소유하는 불투명 핸들이다. 범위는 0부터 시작하는 구역·본문 문단의 경로와 문단 상대 UTF-8 반개구간이다. 교체 텍스트에 줄바꿈·탭 등 제어 문자가 있거나 문단에 표·필드·그림 등 개체가 있으면 별도 편집 명령이 필요하다. 구역·단 정의가 붙은 일반 본문은 편집할 수 있다. 문단 경로는 현재 구조에 종속되므로 Jueony가 문서 버전을 확인한 뒤 넘긴다. 운영체제 TSF의 UTF-16 위치와 선택 방향은 Jueony 입력 경계가 번역한다.

`SplitParagraph { at }`는 같은 구역에 다음 문단을 만들고 새 문단의 바이트 0을 캐럿으로 돌려준다. `JoinParagraphs { first }`는 그 문단과 같은 구역의 바로 다음 문단을 합치고 앞 문단의 이전 끝을 캐럿으로 반환한다. 합치기는 두 문단의 문단 스타일과 모양이 같고 뒤 문단에 쪽·단 나누기 또는 번호 재시작이 없는 일반 본문에 적용한다. 표·필드·개체와 위치 기반 표식이 있는 문단의 구조 편집은 거절한다. [문단 검증](../tests/paragraphs.rs)

`editable_body_paragraphs`는 문서에서 직접 차용한 논리 문자열을 반환한다. 찾기에서 얻은 UTF-8 바이트 범위를 같은 문단 주소와 함께 `read_text`나 `ReplaceText`에 넘길 수 있다. 문단 주소를 편집 이후까지 보관하는 호출자는 현재 문서 버전에서 다시 확인한다. 표 셀, 머리말, 꼬리말과 각주는 해당 구조의 주소를 따로 사용한다. [편집 가능한 본문 순회 검증](../tests/editable_body.rs)

`replace_body_text_ranges`에는 현재 문서에서 얻은 비어 있지 않은 범위를 임의 순서로 넘길 수 있다. 같은 문단의 범위끼리 맞닿을 수 있으며 각 범위에 같은 문자열을 넣는다. 빈 문자열을 넘기면 해당 범위를 삭제한다. 교체할 문자열이 모든 범위의 원문과 같으면 변경 건수는 0이다. [범위 일괄 교체 검증](../tests/body_replacements.rs)

`TableAddress`는 본문 문단과 그 문단 안의 표 제어 번호로 표를 가리킨다. `CellParagraph`는 표 주소에 0부터 시작하는 행·열과 셀 내부 문단 번호를 더한다. 주소는 현재 문서 구조에 종속된다. 보호된 셀의 일반 텍스트는 조회할 수 있다. 편집은 병합되지 않은 직속 표 셀의 일반 텍스트에 적용하고, 새 캐럿은 셀 문단 상대 UTF-8 바이트로 반환한다. [셀 편집 검증](../tests/cells.rs)

`PageLayout` 좌표는 쪽 좌상단 기준 1/96인치의 DIP 단위다. 쪽 범위와 번호는 0부터 시작한다. 결과를 소유해 이후 문서 편집과 독립적으로 참조할 수 있다. 정확한 글리프·선택 좌표, 세로쓰기·미리보기 장식·표의 셀 배치는 `NR-05` 검증에서 다룬다.

`SectionPageSetup`은 방향을 적용하기 전 용지의 너비·높이와 `PageLength` 단위의 여백을 반환한다. 한 단위는 1/7200인치다. `oriented_size`로 실제 쪽 너비와 높이를 구할 수 있다. 본문 가로 공간은 좌·우·제본 여백을, 세로 공간은 위·아래·머리말·꼬리말 여백을 물리 치수에서 뺀 값이다. [구역 용지 검증](../tests/page_setup.rs)

`Page::table_cells`에 본문 직속 표의 소유 주소, 행과 열, 쪽 안에서 보이는 단일 셀 영역이 들어간다. 병합 셀과 중첩 표, 본문 밖의 표는 이 목록에서 제외한다. 쪽·본문 경계로 잘린 영역은 보이는 부분만 반환한다. 이 목록은 편집 권한이나 특정 셀의 글자 위치를 나타내지 않는다. [셀 표시 영역 검증](../tests/table_regions.rs)

`CaretRect`는 현재 문서의 일반 본문 또는 지원되는 셀의 조판 좌표다. 화면 배율, 스크롤과 물리 DPI는 호출자가 적용한다. 아직 확정되지 않은 IME 문자열의 위치는 이 계약에 넘기기 전에 호출자가 현재 문서의 앵커 위치로 해석한다. [본문 캐럿 검증](../tests/caret.rs) · [셀 캐럿 검증](../tests/cell_geometry.rs)

`hit_test_body`의 쪽 경계는 좌측·상단을 포함하고 우측·하단은 제외한다. 앱은 확대·스크롤을 적용하기 전 DIP 좌표를 넘긴다. 반환값은 현재 확정된 본문의 Unicode 스칼라 경계에 대응하는 UTF-8 바이트이며, 표 셀 선택과 머리말·꼬리말 등에는 별도 위치 계약이 필요하다. [본문 클릭 검증](../tests/body_hit_test.rs)

`CharacterFormat`은 굵게·보통과 기울임·바로 세우기를 각각 지정한다. 잘못된 범위와 개체 또는 특수 주석을 포함한 문단은 거절한다. 성공한 서식 편집은 기존 선택을 유지할 수 있도록 새 캐럿을 반환하지 않는다. [직접 글자 서식 검증](../tests/character_format.rs)

밑줄 조회의 문단 끝과 빈 문단은 굵기·기울임 조회와 같은 위치 규칙을 따른다. 일반 본문의 빈 범위와 이미 같은 밑줄은 변경 건수를 만들지 않는다. [직접 밑줄 검증](../tests/underline.rs)

PDF의 쪽 범위는 기존 `PageRange`와 같은 0부터 시작하는 반개구간이다. 화면과 PDF는 쪽 나눔과 용지 크기를 공유한다. PDF는 인쇄 프로필을 사용하고 Windows의 글꼴 환경에서 글꼴을 찾는다. 글꼴 임베딩이 실패하면 엔진이 해당 쪽을 외곽선으로 그릴 수 있으므로 모든 문서의 텍스트 검색 가능성을 보장하지 않는다. PDF와 화면의 글리프 배치 및 Windows 실물 인쇄는 별도 검증 범위다. [PDF 범위와 용지 검증](../tests/pdf_export.rs)

`DocumentCheckpoint`는 해당 문서의 내용과 서식만 가리킨다. 토큰을 즉시 해제하거나 소유권을 놓아 이후 편집에서 정리할 수 있다. 실행 취소 순서, 선택 범위, 파일 연결, 저장 이력은 Jueony가 관리한다. [체크포인트 검증](../tests/checkpoints.rs)

공개 타입, 필드, 오류 원인과 제네릭 제약은 래퍼의 자체 타입으로 유지한다. `DocumentCore`, `HwpError`, 엔진 객체의 getter와 엔진 공급자 선택은 비공개다. Win32, DB, 네트워크, 디스크 저장과 복구의 수명은 Jueony가 맡는다. 단위와 의미가 동일한 값은 불필요한 중간 `Request`·`Input`으로 복제하지 않는다. 쪽 범위 조회, 차용 또는 읽기 전용 공유의 이득과 수명은 초기 성능 측정에서 확인한다.

## 사용 계약과 로컬 IPR

공개 문서의 열기·편집·조판·바이트 생성은 내부 어댑터를 호출한다. [내부 어댑터](rhwp.md) · [작성·재열기 검증](../tests/native_documents.rs)

고정 엔진을 준비하고 래퍼의 네이티브 검증을 실행하는 명령은 `pwsh -File scripts/Build-RhwpWrap.ps1 -Action Test -Offline`이다. [검증 실행기](../../../scripts/Build-RhwpWrap.ps1)

| 의도 | 의사 코드 | 구현 위치 |
| --- | --- | --- |
| 편집 가능한 문서를 요청한다 | `open_document(bytes)`에서 어댑터에 해석을 요청한다 | `src/lib.rs` 공개 함수 |
| 사용 가능한 문서만 반환한다 | 성공한 어댑터 결과로 불투명 `Document`를 만들고 실패를 호출자 오류로 반환한다 | `src/lib.rs` 공개 변환 |
| 문서의 수명을 호출자에게 맡긴다 | 핸들이 살아 있는 동안 엔진 문서를 소유하고 핸들을 놓을 때 소유 자원을 정리한다 | `src/lib.rs` 핸들 구현 |

## 자기 계약과 사용 계약 · G042·A048/A049·G063

- G042의 [공개 균등 치수 포트](../src/lib.rs#L1652)는 행·열 변경 필요 여부를 조회하고 명시한 축 범위를 적용한다. HWP는 직속 2×2의 지원 격자에서만 균등화를 허용한다. [치수 구현](../src/rhwp/table_cell_size.rs#L119)은 실제 변경에만 HWP 재측정을 호출하고 단일 쪽 전체 격자와 보존 모델을 검증한다. [255패치 검증](../../../docs/evidence/native-rust/nr-15-g042-prepared-engine-40319052.md)
- A048/A049의 [공개 표 포트](../src/lib.rs#L1728)는 명시 주소로 행 분할과 호환 다음 표 결합을 수행한다. 결합 가능 여부 조회는 읽기 전용이다. [표 행의 입력과 복원 계약](table_rows.md)
- G063의 [공개 PNG 쪽 포트](../src/lib.rs#L1831)는 지정 쪽과 직접 PNG 소유 주소의 결합을 검사하고, 검증한 소스를 마지막 본문에 한 쪽으로 붙인다. [PNG 쪽의 입력과 복원 계약](pictures.md)

## 로컬 IPR · 검증 후 편집

읽기 조회에서 대상 주소와 지원 구조를 한정한다. 편집에서는 원자 스냅샷 안에서 조판과 모델 보존 조건을 검증한 다음 결과를 반환한다. 호출자는 문서 리비전, Undo 항목과 파일 바인딩을 소유한다.
