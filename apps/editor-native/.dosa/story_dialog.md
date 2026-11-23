# 구역 머리말·꼬리말 편집

[Windows 소유 모달](../src/story_dialog.rs)은 선언 종류, 전체·짝수·홀수 쪽 적용을 보여 주고 단일 일반 문단을 편집한다. 취소는 현재 버전과 원본을 유지한다. 새 데이터는 정확한 구역·선언·버전을 다시 검증하고 변경한 Unicode 바이트 범위만 래퍼에 넘긴다. 한 번의 되돌리기를 제공한다. [래퍼 계약](../../../engine/rhwp-wrap/.dosa/header_footer.md)

[Windows 통합 검사](../tests/native_header_footer.rs)의 합성 HWP/HWPX에는 본문 `본문 유지`, 전체 쪽 머리말 `가😀다`와 홀수 쪽 꼬리말 `꼬리 그대로`만 있다. Jueony의 고정 rhwp Windows 준비 소스로 빈 A4 상태와 두 선언을 만들어 각각 내보냈다. HWP SHA-256 `2f9dc8338169fb75e9c3acd28318c869656a0c8ed448a56989e68aefd791d6da`, HWPX `9c555e7cbd96dd3466cb23c19e10c4e92d92e7474f5376c8ca550489cd5d0c46`이다.
