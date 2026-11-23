# NR-04 본문 위치 판정 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

래퍼 단위 검사 5개와 공개 통합 검사 3개가 통과했다. 빈 쪽과 쪽 바깥 경계, 한글·이모지의 UTF-8 경계, 여러 본문 문단, HWP·HWPX 왕복 뒤 위치를 확인했다. 표 내부와 머리말은 본문 위치로 반환하지 않는다. 쪽 안의 위치는 조판 엔진이 고른 가장 가까운 스칼라 경계로 연결한다.

`build/rhwp-wrap/body-hit-qa`의 `unit.log` SHA-256은 `30038a24622434380e51cb6dad67ad5885c2de22dccf0c651256e69df6f5c100`이고 `integration.log` SHA-256은 `ff1c9deb010ad530e934a6657766b24706c9063c32f823076c65bc43d49dc56b`이다. 이 실행은 래퍼만 직접 연결했다. 앱의 마우스 클릭·영역 선택은 후속 작업이다. [위치 판정 통합 검사](../../../engine/rhwp-wrap/tests/body_hit_test.rs)
