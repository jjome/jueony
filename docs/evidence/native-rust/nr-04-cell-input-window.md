# NR-04 · NR-12 Windows 표 셀 입력

2026-11-24 · Windows x64 GNU · 최적화 빌드

합성 HWPX에서 2×2 표의 지정 셀을 화면에서 클릭한 뒤 같은 셀의 UTF-16 텍스트가 TSF에 설정되는 것을 확인했다. 이모지 다음의 UTF-8 위치 7과 TSF ACP 3이 일치했다. 그 셀에 Windows 문자 메시지로 한글을 입력해 `셀😀한끝`과 ACP 4 렌더링 캐럿을 확인했다.

별도 테스트에서는 다른 셀 주소로 제출한 조합 변경을 거절하고, 원래 셀에서 이모지 범위만 한글 조합의 확정 변경으로 바꾼 뒤 Undo/Redo를 수행했다. 다른 셀과 본문 확인, 단일 문단 Enter 경계, 클립보드 붙여넣기도 통과했다. 중첩·병합·여러 문단인 셀과 실제 두벌식 조합 중의 셀 전환은 추가 검증 범위다.

`build/rhwp-wrap/test-editor-cell-input.log`의 최적화 Windows 편집기 테스트 86개가 통과했다. SHA-256은 `839151a9aafc3cddf486fab2825877d8971635b5a150a595499f9f83bfe45212`다. [창 편집 계약](../../../apps/editor-native/.dosa/preview.md)
