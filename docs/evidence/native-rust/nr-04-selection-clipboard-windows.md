# NR-04 본문 선택과 Unicode 클립보드 검증

2026-11-23 · Windows x64 GNU · 개발 빌드

앱 실행 파일의 검사 32개가 통과했다. Win32 Shift+왼쪽 메시지로 이모지 경계를 넘겨 역방향 선택과 ACP 및 선택 표시를 확인했다. 클립보드 사용 실패에서 본문 버전과 선택이 보존됐고, 가짜 공급자로 복사·잘라내기·붙여넣기를 검증했다. 실제 Win32 메모리에서 UTF-16을 읽고 쓰는 검증도 통과했다. 테스트 중 사용자의 클립보드에는 접근하지 않았다. `build/rhwp-wrap/test-editor-keyboard-selection.log`의 SHA-256은 `21a14ae7b2a89d15e40cbfc993b629b92612622f503f1af8dfe58917d27497bb`다.

실제 한국어 `0x0412` 두벌식으로 `한 `을 입력한 뒤 `한`을 역방향 선택했다. 다음 음절을 조합하는 동안 본문은 그대로였고, 확정 뒤 음절과 공백은 `가  `로 한 번 반영됐다. `build/rhwp-wrap/korean-ime-selection-desktop.log`의 SHA-256은 `fda2ecf60a19bcdfb2389725c886b45eafb31f507cab5a4c0a1ac321dd736138`이다.

현재 범위는 한 본문 문단의 방향키 선택과 일반 Unicode 텍스트다. 마우스 드래그, 여러 문단·셀 범위, 서식이 있는 클립보드와 한글 독립 비교는 후속 작업이다. [선택 계약](../../../apps/editor-native/.dosa/selection.md) · [클립보드 계약](../../../apps/editor-native/.dosa/clipboard.md)
