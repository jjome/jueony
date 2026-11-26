# NR-18/N015 직계 사각형 세 개의 래퍼 조회

기준 `a11f959eb`, 고정 엔진 `2d33cc40da36477e`(256패치). `rhwp_wrap::Document::basic_rectangle_triple(page)`는 한 렌더 트리에서 직계 후보를 수집한다. 정확히 세 개일 때만 공용 형태·클립·겹침 검사를 적용하고, 잠금·크기 보호 여부와 주소의 유일성을 확인한다. 성공 결과 `PageBasicRectangleTriple`은 쪽 번호 및 문서 주소순의 사각형 세 개다. 클릭 순서는 호출 계층이 별도로 관리할 수 있다.

일반 페이지의 한 개·쌍 필드는 기존 의미를 유지한다. 세 개 조회에서 후보 하나라도 부적격하거나 후보가 네 개면 페이지를 거절한다. 일반 페이지 결과나 보기 저장 스키마를 변경하지 않았다.

`cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml --jobs 1 exact_three_direct_rectangles_remain_read_only_in_both_formats -- --test-threads=1`

합성 표적은 양형식에서 후보 1~4개, 고유 소유 주소, 재열기, 조회 앞뒤 인코딩 바이트 및 잠금·크기 보호·회전·그룹·캡션·클립·겹침을 비교한다. 전용 로그 경로는 `build/rhwp-wrap/n015-three-rectangles-a11f959eb/wrapper.log`다. Win32 선택·표시와 보기 저장은 별도 범위다.

Windows 고정 RLIB로 새 표적 1건이 통과했고, 같은 실행 파일의 `rhwp::objects::` 회귀 11건도 모두 통과했다. 회귀 로그는 같은 폴더의 `objects.log`다. 중복 주소는 정렬 후 인접 주소 비교로 거절하며, 중복 주소를 인위적으로 내보내는 렌더 트리와 실제 HWND는 이번 실행 범위에 포함하지 않았다.
