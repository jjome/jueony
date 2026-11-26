# G114 HWPX 표 제거와 명시 문단 참조

기준 `6164cccadc154a5a21159a08bb7cbb08a3be6e4c`, 공식 257패치 `ccf528d99a449241`. [이전 HWPX 거절](nr-04-g114-hwpx-id-e53fb6f3.md)의 공용 번호 발급 문제는 현재 저장기에도 남아 있다. 본문과 셀 저장기가 `next_para_id`를 공유하고 살아남은 문단의 원래 XML `p@id`를 저장 ID로 사용하지 않는다. 재열 때 파서는 이를 `raw_header_extra[6..10]`에 저장한다.

257의 `parser/hwpx/caret.rs`는 알려진 `settings.xml`의 `CaretPosition.paraIDRef`를 목록 0의 **본문 순번**으로 해석한다. XML `p@id`와 숫자가 같아도 다른 주소 체계다. 본문의 표 제어가 있는 원본은 이 캐럿 해석 범위 밖이며, 표가 제거된 사본은 저장 조건을 새로 만족할 수 있다. `Document::hwpx_aux_entry`와 `hwpx_aux_entries`로 보존 항목의 일부 원본 바이트를 읽을 수 있다. 특히 `Scripts/*`는 재직렬화 시 그대로 통과하므로 문단 번호를 참조하는 임의 확장에 대한 보편적인 매핑을 이 포트에서 도출할 수 없다.

합성 시험은 기존 HWP/HWPX 2×2 시료를 재사용한다. 보존되는 별도 XML에 명시적 `p@id` 참조 하나를 기록한다. 시험이 정의한 확장 시료의 주소 의미이며 표준 HWPX 속성이라는 가정은 하지 않는다. 사본에서만 공개 엔진 표 제거를 호출한 뒤 재열어 바이트가 보존된 XML 참조가 같은 문단을 가리키는지 확인한다. 정 대조는 표 앞 본문, 부 대조는 네 셀 문단 뒤의 본문이다. 두 대조 모두 라이브 HWPX 잘라내기 거절 및 원본 직렬화 바이트 불변을 단언한다.

- `rhwp::table_fragment::tests::g114_hwpx_table_cut_preserves_early_explicit_paragraph_reference_in_scratch`
- `rhwp::table_fragment::tests::g114_hwpx_table_cut_detects_shifted_explicit_paragraph_reference_in_scratch`
- 기존 회귀 `rhwp::table_fragment::tests::g114_native_table_removal_preservation_probe`

소스 및 정적 diff 검토만 완료했다. 양성 대조가 통과해도 그 한 참조의 보존만 증명한다. 제품 활성화에는 살아남은 문단 ID의 실제 유지 또는 참조 소유자별로 입력·출력 주소를 대조하는 계약이 필요하다. 기존 구역 지문 판정과 원시 ID 비교를 유지한다.
