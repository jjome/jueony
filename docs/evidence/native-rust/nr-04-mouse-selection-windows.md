# NR-04 Win32 마우스 본문 선택 검증

2026-11-23 · Windows x64 GNU

Windows 창 바이너리 48개 검사가 통과했다. 실제 HWND에 마우스 메시지를 전달해 확대·스크롤 후 본문 캐럿 이동과 이모지 포함 순방향·역방향 선택, 캡처와 취소를 확인했다. 상태 영역과 쪽 바깥은 캐럿을 바꾸지 않는다. 미리보기 검사에서 동일 문단과 문서 버전만 끌기 대상으로 삼고 표 적중을 일반 본문 편집으로 적용하지 않는 것을 확인했다. [마우스 좌표](../../../apps/editor-native/.dosa/pointer.md) · [창 입력](../../../apps/editor-native/.dosa/window.md)

`build/rhwp-wrap/test-editor-mouse-selection.log` SHA-256은 `c7ed07a4f70e91ac7857617bde47777a009addd317c93a4d40ad833c7a2adecd`다. 다중 문단 선택, 표 셀 편집, 다중 모니터 DPI 검증은 후속 범위다.
