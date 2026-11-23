# NR-04 본문 캐럿 조판 좌표 검증

2026-11-23 · Windows x64 GNU · 개발 빌드

래퍼 Windows 테스트 19개가 통과했다. 새 문서의 빈 문단, 한글·이모지 경계의 캐럿 X 위치, 새 문단의 Y 위치, 잘못되거나 표에 걸린 위치의 거절을 확인했다. `build/rhwp-wrap/test-caret.log` SHA-256은 `34c4ff633fad533e4cb835a0c5ffcef3b41a2cb0e2641d427e1c2bc25d65f9ab`이다. [래퍼 검증](../../../engine/rhwp-wrap/tests/caret.rs)

앱 공개 경로는 같은 시험에서 엔진이 제공한 첫 쪽의 위치와 문단 이동을 반환했다. 이전 문서 버전과 이모지 중간 UTF-8 바이트 요청을 거절했다. `build/native-main-migration/undo-probe/caret-app-test.log` SHA-256은 `37de426b30eb8712dfc4b474fae1b5b77ad9705bc71b54b14cec9fe81daebd0c`다. 창 확대와 화면 픽셀 변환 및 입력기 후보창의 위치는 별도 검증이다. [앱 공개 검증](../../../apps/editor-native/tests/native_caret_flow.rs)
