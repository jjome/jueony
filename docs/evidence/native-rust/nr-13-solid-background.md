# NR-13 · A044 기본 단색 쪽 배경

`section_solid_background(section)`은 0부터 시작하는 구역의 단색 배경을 RGB로 읽는다. `set_section_solid_background(section, color)`는 이 구역의 기존 기본·홀수·짝수 배경 슬롯에 같은 단색을 적용하거나 `None`으로 채우기를 지운다. 원래 슬롯의 테두리와 배치 속성은 보존한다. 공유 테두리 리소스를 수정하는 대신 배경이 바뀐 슬롯에 새 참조를 지정한다. 같은 값이면 `Ok(false)`를 반환한다.

Windows GNU 래퍼의 `solid_background` 테스트가 통과했다. HWP와 HWPX에서 색과 채우기 지우기가 재열기 후 유지되고, 선택한 구역의 SVG에 새 색이 나타났다. 인접 구역의 SVG와 두 쪽의 본문 레이아웃 및 원래 스타일 리소스도 비교했다. 시험 실행 방식은 [쪽 나누기 검증](nr-13-page-break.md)에 기록했다. 로그는 `build/rhwp-wrap/nr-13-background-cache.log`에 있다.

그림, 그러데이션, 혼합 채우기, 투명도, 홀짝별 개별 편집 및 독립 한글 비교는 후속 범위다.

## Win32 후보

`c5b8214e` 기준 파일 메뉴 **구역 단색 배경...**의 ID는 1519다. 현재 본문 구역에서 `#RRGGBB`를 적용하고 빈 입력은 채우기를 지운다. 적용 직전에 리비전·본문 캐럿을 재확인한다. Win32 미리보기는 엔진이 선택한 실제 쪽의 단색과 채우기 사각형을 그린다.

격리 데스크톱 테스트는 HWP·HWPX 각각에서 취소·잘못된 색 거절, 적용, 별도 저장본 재열기, 바탕쪽 및 인접 구역 조판 보존, Undo/Redo 및 채우기 지우기를 확인했다. 미리보기의 색 투영을 비교했으며 화면 픽셀 검사는 실행하지 않았다. 배경 메뉴, 바탕쪽 메뉴, 명령 ID 회귀가 각각 통과했다. 로그는 `build/rhwp-wrap/nr-13-solid-bg-*.log`에 있다.

## 홀짝 공개 래퍼

section_parity_background와 set_section_parity_background는 표시 쪽 번호의 Even/Odd를 지정한다. 공통색은 선택한 슬롯이 없을 때의 기본값이며 None은 선택한 홀짝의 채우기를 지운다. 같은 값은 변경하지 않는다.

Windows GNU cargo test --lib page_background에서 HWP·HWPX 재열기, 공통 및 반대쪽 색 유지, 인접 조판, 체크포인트 Undo/Redo의 저장 바이트를 확인했다. 2개 통과. 로그는 build/rhwp-wrap/nr-13-parity-api.log에 있다.

## Win32 홀짝 단색 배경

파일 메뉴의 홀수 쪽(1525)·짝수 쪽(1526) 단색 배경 명령은 표시 쪽 번호 기준으로 작동한다. 현재 구역에서 #RRGGBB를 적용하거나 빈 입력으로 선택한 홀짝의 채우기를 지운다. 공통 명령은 1520을 유지한다.

격리 Win32의 solid_background_menu 테스트는 실제 메뉴로 양쪽 색을 각각 적용하고 HWP와 HWPX 파일을 저장·재열기했다. 반대쪽 색과 인접 구역 조판을 비교했고, 각각의 채우기를 지운 뒤 Undo로 두 색을 복원했다. 공통 배경, 바탕쪽 및 메뉴 ID 검증도 통과했다. 로그는 build/rhwp-wrap/nr-13-parity1525-*.log에 있다.
8a566a23 기준 합류에서 1524를 문단 번호용으로 비워 두고 홀수 1525와 짝수 1526을 사용했다. 격리 데스크톱의 양형식 배경, 바탕쪽 및 메뉴 ID 회귀가 각각 통과했다.
