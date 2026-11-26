# G038 스타일 순서 이동의 네이티브 검증 범위

기준 `1b4e083766b54a207666e942f67e3cc475e71da9`, 공식 257패치 `ccf528d99a449241`. [체크리스트 완료 범위](../../features/07-formatting-and-styles.md#g038)는 “본문·특수 영역 정의 참조와 다음 ID”다. [기존 단계 결과](../../44-editor-stages-result.md)는 스타일 순서 이동을 기록한다. [선행 래퍼 검증](g038-wrapper-style-order.md)과 [Win32 검증](g038-win32-style-order.md)은 평면 본문부터 시작했고, 이후 같은 스타일 관리 위·아래 명령으로 아래 소유 범위를 검증했다.

| HWP·HWPX에서 확인한 소유 범위 | 검증 근거 |
| --- | --- |
| 일반 본문. 래퍼에서 두 구역의 문단과 이동 범위 밖 제3의 다음 스타일 링크도 확인 | [본문 래퍼](g038-wrapper-style-order.md), 45차 기존 본문 HWND 표적 |
| 한 구역·한 쪽의 직접 비병합 1×1 표. 보호·캡션이 없는 표, 평문 한 문단의 셀 한 개, 별도 일반 본문 문단 | 45차 평면 셀 HWND HWP·HWPX 2/2, 공식 257 래퍼 재열기 2/2 및 보호 시료 생성 1/1 |
| 한 구역·한 쪽의 유일한 직속 홀수 쪽 머리말 또는 꼬리말. 평문 한 문단과 저장 줄 하나 | [37차 머리말](nr-26-batch37-windows-verification.md), [40차 꼬리말](nr-26-batch40-windows-verification.md) |
| 유일한 직속 평문 각주 또는 미주. 정확한 본문 제어 주소·UTF-8 마커와 렌더 쪽을 확인. 미주는 둘째 쪽의 실제 조판까지 검증 | [직속 각주](g038-direct-footnote-style-order.md), [직속 미주](g038-direct-endnote-style-order.md), 43차 특수 영역 HWND 8/8 및 45차 미주 2/2 |

위·아래 이동은 인접한 문단 스타일 정의를 교환하고 같은 매핑으로 문단 참조와 다음 스타일 ID를 바꾼다. 기본 ID 0을 보호하고 승인 당시 탭·업무·선택·리비전과 인접 정의를 대조한다. 특수 영역은 적용 전 같은 형식의 직렬화·재열기 사본에서 소유 주소, 전체 조판, 자원 및 구역 상태를 확인한다. HWP는 변경 구역의 예상 원시 스트림과 봉인도 대조한다. 특수 영역 HWND 표적은 취소, 방향별 한 번 적용, 한 Undo/Redo, SaveAs 재열기 및 원본 바이트 보존을 확인한다. 평면 셀은 보호 대조군의 리비전·이력 무변경도 확인했다.

## 이전 경로와 남은 차이

이전 WASM 엔진의 [스타일 참조 순회](../../../engine/patches/style-reference-order.patch)는 표의 모든 셀과 캡션을 비롯해 글상자·그룹, 숨은 주석·필드 메모, 바탕쪽, 덧말 참조까지 재귀적으로 방문한다. 레거시 소스 a8331028f의 apps/editor/scripts/integration/style-management-patches.mjs와 apps/editor/src/adapters/rhwp/style-management.ts는 실제 위·아래 메뉴에서 이 호출을 사용한다. 같은 커밋의 apps/editor/scripts/verify-style-engine.mjs는 양형식 저장 재열기 및 중첩 셀의 스타일 ID를 명시적으로 대조한다. 이 검토에서는 레거시 시험을 다시 실행하지 않았다. 최신 네이티브의 가장 작은 확인 가능한 차이는 **직접 비병합 1×2 표의 두 번째 셀에 있는 평문 문단의 저장 스타일 참조**다. 레거시 순회는 두 번째 셀을 방문하지만 네이티브는 `style_order_flat_cell_owner`의 `(1, 1)` 격자 제한에서 그 문서의 이동을 거절한다. 캡션·복합·중첩 소유와 혼합 특수 영역도 이 검증 범위 밖이다. G039의 중첩 셀 모양 전파는 G038의 ID 재배치 근거로 사용하지 않았다.

**판정** 6개 소유 유형의 위 표에 한정된 네이티브 자동 검증을 인정한다. 레거시 주소 전체의 구현 동등성을 뜻하는 DONE은 권고하지 않는다. 가장 작은 후속은 머리말이나 다른 특수 제어가 없는 직접 1×2 표에서 두 셀 모두의 스타일 참조·정확한 격자 및 조판·다음 ID를 같은 형식의 저장 재열기와 한 Undo/Redo로 증명하는 것이다. 한글 실행·교차 열기·직접 조판 비교는 별도 `NOT_RUN`이다.

45차 원시 근거는 통합 작업트리 `build/nr26/batch45-preparation/approved-hwnd`의 `g038_native_flat_cell_style_order_{hwp,hwpx}` stdout 및 종료 로그(각 0)다. 이번 문서 검토는 소스·기존 로그 대조와 `git diff --check`로 수행했다.
