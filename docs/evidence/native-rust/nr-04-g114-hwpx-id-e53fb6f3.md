# G114 HWPX 문단 ID 보존 경계

기준 `e53fb6f3367703a4e509c633d4ce02b805960460`, 고정 엔진 `2d33cc40da36477e` (256패치). 앞선 [양형식 재열기 검수](nr-04-g114-table-cut-e63b3f0c.md)는 HWPX에서 표의 셀 문단을 제거하면 표 호스트와 뒤 문단의 ID에 대응하는 `raw_header_extra`가 바뀜을 보여준다. 고정 writer의 `serializer/hwpx/section.rs`와 `serializer/hwpx/table.rs`는 본문과 셀 문단에 동일한 `next_para_id`를 사용한다. `parser/hwpx/section.rs`는 재열 때 XML 문단 ID를 모델 문단 헤더에 매핑한다.

현재 공개 래퍼의 `source_locations`는 편집 가능한 본문과 일부 표 셀만 반환한다. 대상 표의 `flat_source_table_size`와 구조 조각 검증은 전체 2×2 격자와 캡션·잠금·중첩 등의 일부 금지 상태를 검사한다. `body_fields`와 `body_bookmarks`는 일반 본문 조회이고, 이 세 조회를 합쳐도 다른 스토리, 문단 간 참조, 보조 패키지의 모든 참조를 열거할 수 없다. 고정 `parser/hwpx/caret.rs`의 `paraIDRef`는 별도 설정 소유의 ID 참조 사례다. 보조 항목은 `parser/hwpx/mod.rs`에서 수집하고 `serializer/hwpx/mod.rs`에서 보존한다. 리소스 지문이 같아도 보존된 항목 내부의 참조가 재번호화 후 어느 문단을 가리키는지는 알 수 없다.

열린 HWPX에 대해 공개 모델만으로 참조 없는 ID임을 확인하는 범위가 입증되지 않았다. 사본 검수는 계속 구역 지문의 불일치를 거절한다. 지원 확대에는 입력의 참조 범위 전체를 증명하는 공개 모델 계약과 참조가 있는 음성 시료, 의도한 표 삭제 외의 문서 구조·조판·리소스를 같은 형식 재열기에서 대조할 수 있는 검수 포트가 필요하다. 이번 단계는 소스 및 기존 합성 검수 근거의 대조이며 HWPX 쓰기 경로를 변경하지 않았다.
