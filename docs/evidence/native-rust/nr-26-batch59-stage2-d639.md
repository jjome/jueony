# 59차 단계2 래퍼 시험 준비

d639be89를 보존하고 8c5bfd02 → 02046f6a6, e631cecc → ef6589417 순으로 적용했다. stable patch ID는 각각 b0ebb480c5d1ca0238d98290dbcf3f7d9ae34a09와 a37aa8dadea64bc197a914d0fd7556ee210f14ba로 원본과 일치한다. 원본 기준 641d12043과 이 ref의 기반 5defcf28c 사이에는 배포 근거·공용 상태 문서만 바뀌었다. N016 저장 스키마와 공개 제품 보호는 유지했다.

공식 Windows 래퍼 --lib에서 각각 --exact --nocapture --test-threads=1로 실행한다. 두 신규 시험에는 --ignored가 필요 없다.

- rhwp::character_style::n012_repointed_character_definition_preserves_existing_shape_references. HWP/HWPX에서 스타일과 직접 서식이 공유한 CharShape가 정의 변경 뒤 유지되는지 대조한다. 명시 재적용은 선택만 바꾸고 체크포인트 복원은 원래 바이트를 보존해야 한다.
- rhwp::table_columns::tests::g114_n007_hwpx_disjoint_column_retargets_a_preserved_explicit_reference. HWPX 합성 보조 XML의 바이트 보존과 재열기 문단 참조의 대상 이동을 구분한다. 공개 열 삽입의 병합 거절과 원본 불변을 유지한다.

58차 승인 뒤 table_columns.rs의 같은 mod tests 삽입 구간을 재대조한다. 채택되는 형식별 n007_disjoint_column_in_a_vertical_merge_hwp, n007_disjoint_column_in_a_vertical_merge_hwpx 및 n007_disjoint_column_hwp_preserves_short_and_explicit_ctrl_headers의 독립 --ignored --exact 등록을 유지하고, 새 G114 exact를 별도 실행한다. 제품 열 편집 보호는 그대로 유지한다. N012의 character_style.rs는 이 파일과 겹치지 않으며 각 시험의 합성 시료와 오라클은 독립이다. N016 실행 목록은 기존 59차 선행 문서를 따른다.

git diff --check, 패치 지문 및 시험 범위를 정적으로 확인했다. Cargo·링크·실행은 하지 않았다.
