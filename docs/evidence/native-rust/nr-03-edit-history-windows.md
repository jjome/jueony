# NR-03 실행 취소와 다시 실행의 문서 경계 검증

2026-11-23 · Windows x64 GNU · Rust/Cargo 1.93.1 · 개발 빌드

Jueony 라이브러리를 실제 `rhwp-wrap`과 연결해 단위·저장 검증 19개와 공개 파사드 이력 검증 2개를 실행했다. 브라우저와 WebView는 사용하지 않았다. 로컬 로그 `build/native-main-migration/undo-probe/test.log`의 SHA-256은 `ce83a03114985005e5861af0c72b4b99760e0c9c6a4c2514e8fe7f38ec672618`이다.

- 같은 문서에서 한글과 이모지의 추가를 취소하고 다시 실행했다. 복원은 원래 문서 ID를 사용하고 새 버전을 만들었다. 오래된 버전의 실행 취소는 거절됐다.
- 취소 뒤 새 편집을 하면 현재 문서의 다시 실행 분기를 폐기한다. 별도로 연 문서의 본문과 이력은 영향을 받지 않았다.
- 문서 한 개당 예약하는 체크포인트 수를 제한해 가장 오래된 편집의 토큰을 놓는다. 잘못되거나 실패한 편집은 원문과 버전을 바꾸지 않는다.

이 검증은 라이브러리의 문서 이력 경로다. 창의 단축키와 선택 복원은 후속 작업이다. [공개 통합 테스트](../../../apps/editor-native/tests/native_history.rs) · [이력 계약](../../../apps/editor-native/.dosa/domain/services/history.md)
