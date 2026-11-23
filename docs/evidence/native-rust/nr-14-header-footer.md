# NR-14 Windows 구역 머리말·꼬리말 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

구역에 직접 선언된 머리말·꼬리말의 주소와 홀수·짝수·전체 쪽 적용을 조회한다. 제어 문자가 없는 단일 일반 문단을 읽고 편집한다. Windows 단위 19개에서 HWP·HWPX 재열기, 한글·이모지, 선택 범위 앞뒤 글자 서식, 이웃 꼬리말·다른 구역 보존을 검증했다. 비어 있는 꼬리말 입력·삭제와 중복 선언, 잘못된 바이트, 여러 문단 편집 거절도 확인했다. [머리말·꼬리말 계약](../../../engine/rhwp-wrap/.dosa/header_footer.md)

`build/rhwp-wrap/header-footer-qa`의 `unit.log` SHA-256은 `0c309b7a6d8ec7d143f705ee8da9ac6b50f8348ffacbe51c662f008a8e9b2548`이고 `source-probe.log` SHA-256은 `f1d00d41967ae6dcb09daf6ff3c039dd8900260cba37f1b49b216706f7467e3d`다. 쪽마다 상속된 머리말·꼬리말과 앱 편집 경로는 후속 작업이다.
