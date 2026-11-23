# NR-14 Windows 구역 머리말·꼬리말 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

구역에 직접 선언된 머리말·꼬리말의 주소와 홀수·짝수·전체 쪽 적용을 조회한다. 제어 문자가 없는 단일 일반 문단을 읽고 편집한다. Windows 단위 19개에서 HWP·HWPX 재열기, 한글·이모지, 선택 범위 앞뒤 글자 서식, 이웃 꼬리말·다른 구역 보존을 검증했다. 비어 있는 꼬리말 입력·삭제와 중복 선언, 잘못된 바이트, 여러 문단 편집 거절도 확인했다. [머리말·꼬리말 계약](../../../engine/rhwp-wrap/.dosa/header_footer.md)

`build/rhwp-wrap/header-footer-qa`의 `unit.log` SHA-256은 `0c309b7a6d8ec7d143f705ee8da9ac6b50f8348ffacbe51c662f008a8e9b2548`이고 `source-probe.log` SHA-256은 `f1d00d41967ae6dcb09daf6ff3c039dd8900260cba37f1b49b216706f7467e3d`다. 쪽마다 상속된 머리말·꼬리말은 후속 작업이다.

**편집 → 머리말 편집 / 꼬리말 편집**은 현재 구역에 직접 선언된 일반 문단 한 줄을 읽고 적용 쪽을 표시한다. 공통 접두어와 접미어를 보존하고 바뀐 UTF-8 범위만 현재 버전에 적용한다. 실제 Windows HWND에서 머리말 한글·이모지를 바꾸고 Undo를 확인했으며, 본문과 원본 파일은 그대로였다. 공개 API의 HWP/HWPX 통합 검사는 다른 꼬리말, 잘못된 바이트 경계와 낡은 버전 거절, 무변경·Undo/Redo·두 형식 재열기를 확인했다. 편집기 113개와 통합 1개가 통과한 `build/rhwp-wrap/test-editor-native-header-footer.log` SHA-256은 `83af4b29b0cf03e01f45f790796b057b62ac6a94b5c21359b5f340f318c810da`다. [입력 창 계약](../../../apps/editor-native/.dosa/story_dialog.md)

편집 메뉴에서 현재 구역의 모든 쪽에 적용하는 빈 머리말·꼬리말을 확인 후 만들 수 있다. 공개 API는 전체·홀수·짝수를 구분한다. 같은 종류를 다시 만들거나 오래된 버전의 요청은 실패하고, 기존 선언과 원본을 보존한다. Windows 편집기 119개와 새 선언 저장·Undo/Redo 및 양형식 재열기 통합 2개가 통과했다. `build/rhwp-wrap/test-editor-create-header-footer.log` SHA-256은 `cc78a5d0fcae0b2f01ed9cf2e6c24b3e731af5b3da75cd361a21006f00a75b96`다.
