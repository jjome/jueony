# NR-22 참고 자료의 본문·표 주소 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

래퍼는 일반 본문 문단과 직속 비병합 표의 일반 셀 문단 주소를 먼저 나열한다. 원문을 읽으려면 호출자가 주소를 지정한다. 보호·병합·중첩·특수 문단은 주소를 직접 제공해도 거절한다. HWP·HWPX에서 주소 순서와 한글·이모지, 원본과 열린 문서의 조회 전후 인코딩이 같은 것을 확인했다. 래퍼 단위 22개와 통합 1개가 통과했다. [참고 자료 주소 계약](../../../engine/rhwp-wrap/.dosa/sources.md) · [두 형식 통합 검증](../../../engine/rhwp-wrap/tests/sources.rs)

`build/rhwp-wrap/source-address-qa`의 `integration.log` SHA-256은 `5df70624b085a16ba4d1e58d5ab90973a14fbb7e028eebdd74f6e748ee5f4cdf`이고 `unit.log` SHA-256은 `2640bc180ccc5c4ea9ba5701898d01ef2b0708054d9bfea47a32bca23bd9060f`다. 업무별 인덱스, 검색·인용, 실제 모델 답변 평가는 후속 범위다.

앱이 현재 문서 버전의 본문·표 주소를 반복자로 반환하고, 선택 주소의 UTF-8 문자열을 빌려 읽는다. Windows 통합 검사 1개에서 두 형식 재열기, 오래된 버전·표 앵커 거절, 기존 인코딩과 편집 이력을 보존하는 것을 확인했다. `build/rhwp-wrap/test-editor-source-flow.log` SHA-256은 `91937da15a00827e62c17c78f26010460ea0ea081b577519757aa7c81e04f468`다. [앱 문서 원문 검사](../../../apps/editor-native/tests/native_source_flow.rs)
