# NR-13 · A044 기본 단색 쪽 배경

`section_solid_background(section)`은 0부터 시작하는 구역의 단색 배경을 RGB로 읽는다. `set_section_solid_background(section, color)`는 이 구역의 기존 기본·홀수·짝수 배경 슬롯에 같은 단색을 적용하거나 `None`으로 채우기를 지운다. 원래 슬롯의 테두리와 배치 속성은 보존한다. 공유 테두리 리소스를 수정하는 대신 배경이 바뀐 슬롯에 새 참조를 지정한다. 같은 값이면 `Ok(false)`를 반환한다.

Windows GNU 래퍼의 `solid_background` 테스트가 통과했다. HWP와 HWPX에서 색과 채우기 지우기가 재열기 후 유지되고, 선택한 구역의 SVG에 새 색이 나타났다. 인접 구역의 SVG와 두 쪽의 본문 레이아웃 및 원래 스타일 리소스도 비교했다. 시험 실행 방식은 [쪽 나누기 검증](nr-13-page-break.md)에 기록했다. 로그는 `build/rhwp-wrap/nr-13-background-cache.log`에 있다.

그림, 그러데이션, 혼합 채우기, 투명도, 홀짝별 개별 편집, 편집기 UI 연결 및 독립 한글 비교는 후속 범위다.
