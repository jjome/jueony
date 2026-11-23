# NR-05 Windows 문서 쪽 이동 검증

2026-11-23 · Windows x64 GNU

`Ctrl+PageUp`과 `Ctrl+PageDown`은 표시 쪽을 이전·다음으로 바꾼다. 확대를 유지하고 대상 쪽의 스크롤을 초기화한다. 쪽을 넘겨 보는 동안 문서 버전과 캐럿을 유지한다. 편집이 들어오면 실제 캐럿이 놓인 쪽을 표시한다. Windows 바이너리 검사 67개에서 단축키 조건과 실제 여러 쪽 문서의 앞·뒤 이동, 내용·버전 유지 및 편집 뒤 원래 캐럿 쪽 표시를 확인했다. `build/rhwp-wrap/test-editor-native-verified.log`에 결과를 기록했다. [쪽 보기](../../../apps/editor-native/src/page.rs) · [창 명령](../../../apps/editor-native/.dosa/window.md)
