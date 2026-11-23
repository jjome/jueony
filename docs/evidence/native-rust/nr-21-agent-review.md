# NR-21 Windows AI 본문 편집 승인 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

현재 문서 버전과 선택한 UTF-8 범위, 문단 지문을 캡처한다. 사용자가 본 변경 전·후 문자열을 승인한 경우 한 번의 본문 편집으로 적용한다. 버전이나 문맥이 바뀌거나 지원되지 않는 범위면 오류를 반환한다. 모델 결과의 텍스트는 일반 본문에만 쓴다. [승인과 적용 계약](../../../apps/editor-native/.dosa/agent_review.md)

Windows 통합 프로브의 5개 검사가 HWP·HWPX에서 통과했다. 한글·이모지 경계, 취소·무변경의 버전 보존, 다른 문서·문맥, 표가 있는 본문 위치 거절, 승인 뒤 저장 및 한 번의 Undo/Redo를 확인했다. 외부 API를 사용하지 않았다. `build/rhwp-wrap/agent-review-probe/verified-initial.log` SHA-256은 `f26bec6741de14a6ebbd5f8e71e6eefb7dc5069b8bf0f2e7b110efb5de938f04`다. 창의 모델 요청과 승인 및 여러 도구 실행은 후속 범위다.
