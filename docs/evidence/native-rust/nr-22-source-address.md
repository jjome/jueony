# NR-22 참고 자료의 본문·표 주소 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

래퍼는 일반 본문 문단과 직속 비병합 표의 일반 셀 문단 주소를 먼저 나열한다. 원문을 읽으려면 호출자가 주소를 지정한다. 보호·병합·중첩·특수 문단은 주소를 직접 제공해도 거절한다. HWP·HWPX에서 주소 순서와 한글·이모지, 원본과 열린 문서의 조회 전후 인코딩이 같은 것을 확인했다. 래퍼 단위 22개와 통합 1개가 통과했다. [참고 자료 주소 계약](../../../engine/rhwp-wrap/.dosa/sources.md) · [두 형식 통합 검증](../../../engine/rhwp-wrap/tests/sources.rs)

`build/rhwp-wrap/source-address-qa`의 `integration.log` SHA-256은 `5df70624b085a16ba4d1e58d5ab90973a14fbb7e028eebdd74f6e748ee5f4cdf`이고 `unit.log` SHA-256은 `2640bc180ccc5c4ea9ba5701898d01ef2b0708054d9bfea47a32bca23bd9060f`다. 업무별 인덱스, 검색·인용, 실제 모델 답변 평가는 후속 범위다.
