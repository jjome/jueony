# NR-26 44차 Windows 검수 준비

기준 `75892fb26`. N016 `f2f211afe 88332f2b4`, N006 `c3df5d478 74f06c172`, G113 시험 전용 `f9eac60b4`, G038 `975727a45 5faeee4df`를 순서대로 충돌 없이 적용했다. 고정 소스 `04098f3c8407db0fe2e4bd8b2339ba53a88204a8`, 트리 `5a01028f405ea0aadc0e5d2f881c98c3c593165a`, `build/nr26/batch44-preparation/product.tar` SHA-256 `6dea0092262ff7fa903ec294c3ead78e16f69eed37fbf57c1e2ae42af29323d3`. 43차 앱·DOCX 통과·래퍼 실패와 5da2d0b6 ZIP·영수증·corpus.log, 안정 G038 8개를 포함한 2792개 경로 지문을 보존 목록에 기록했다.

N016 고정 합성 `apps/editor-native/tests/fixtures/n016-overlapping-fields.hwpx` SHA-256 `9d6d60e37bb57c497386e7df4b76d9de2fbea12d193d97901057551bfd58b06b`이다. 래퍼의 겹침 거절 및 독립 필드 대조와 nested UTF-8 캐럿, G113 DocInfo 두 표적, G038 평면 셀 양형식 두 표적을 준비했다. 앱 등록 후보는 N016 두 제어, N006 형제/독립 부모 세 표적, 평면 셀과 기존 미주 각 양형식 및 본문 대조로 10건이다. 실제 FQN은 링크 후 `--list`에서 확정한다.

안정 머리말·각주·꼬리말·미주 양형식 사본을 유지했다. 새 `flat-cell-order.hwp/.hwpx`의 원본 지문 및 #05 슬롯 종료 신호 대기 중이다. PowerShell 구문 검사와 `git diff --check` 통과. 타입·링크·런타임은 미실행이다.
