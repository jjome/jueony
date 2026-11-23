# NR-04 · NR-12 Windows 표 셀 입력

2026-11-24 · Windows x64 GNU · 최적화 빌드

합성 HWPX에서 2×2 표의 지정 셀을 화면에서 클릭한 뒤 같은 셀의 UTF-16 텍스트가 TSF에 설정되는 것을 확인했다. 이모지 다음의 UTF-8 위치 7과 TSF ACP 3이 일치했다. 그 셀에 Windows 문자 메시지로 한글을 입력해 `셀😀한끝`과 ACP 4 렌더링 캐럿을 확인했다.

별도 테스트에서는 다른 셀 주소로 제출한 조합 변경을 거절하고, 원래 셀에서 이모지 범위만 한글 조합의 확정 변경으로 바꾼 뒤 Undo/Redo를 수행했다. 다른 셀과 본문 확인, 단일 문단 Enter 경계, 클립보드 붙여넣기도 통과했다. 중첩·병합·여러 문단인 셀은 추가 검증 범위다.

`build/rhwp-wrap/test-editor-cell-input.log`의 최적화 Windows 편집기 테스트 86개가 통과했다. SHA-256은 `839151a9aafc3cddf486fab2825877d8971635b5a150a595499f9f83bfe45212`다. [창 편집 계약](../../../apps/editor-native/.dosa/preview.md)

실제 Windows 두벌식 프로필 `0x0412`, DPI 96의 격리한 편집기 창에서 첫 셀에 `한`을 조합했다. 이웃 셀을 눌러도 원래 셀과 조합이 유지됐고, 공백을 눌러 `한 `을 확정했다. 다음 셀을 선택해 `기준가`를 조합할 때 문서에는 원래 `기준`이 남았으며, 확정 후 `기준가 `가 됐다. HWPX로 다시 열어 두 셀과 본문 `본문`, 이웃 셀 `유지`를 확인했다. `build/rhwp-wrap/korean-ime-cell-interactive.log` SHA-256은 `7366175bcb7e55848567f782cf6d7da0daf37b9f1534b8907f29acc207954e7c`다. 테스트는 합성 창과 임시 문서만 사용했다.

Windows 창에서 `Tab`으로 다음 셀을, `Shift+Tab`으로 처음 셀을 선택했다. TSF가 새 셀 원문과 첫 위치를 받는 동안 처음 셀 한글·이모지와 문서 버전은 유지됐다. 이동 범위는 현재 쪽에 보이는 같은 단순 표다. 조합 중에는 편집기가 셀을 옮기지 않는다. 최적화 편집기 테스트 111개가 통과했으며 `build/rhwp-wrap/test-editor-tab-cell-navigation.log` SHA-256은 `40915b2d81e86e8e8f7f9af3e31b7ae0c6157729a5768797ef9cf45ac4922359`다.
