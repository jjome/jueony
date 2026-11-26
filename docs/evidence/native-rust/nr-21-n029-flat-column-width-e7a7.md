# N029 저장 평면 표의 열 너비 비교

기준 `e7a7b7ced`의 일반 비교와 저장 이력 요약은 셀 텍스트와 행 높이 차이만 포함했다. 46차 기존 실행 파일에서 A033 열 너비 표적 1건을 실행했다. 양형식에서 첫 열의 두 저장 너비만 변경되고 셀 텍스트와 행 높이, 이웃 열의 저장 너비와 셀 텍스트가 유지됐다. 기존 바이너리의 표적은 편집·저장·재열기를 검증한다. 기준 비교에서의 표시 누락은 보고서 및 렌더링 소스에서 확인했다.

후보는 기존 셀 주소와 형태 검사를 통과한 병합 없는 2×2 표로 한정한다. 같은 열의 위아래 셀에서 양쪽 저장 너비를 각각 확인하고, 둘이 모두 읽히며 양수이고 일치할 때만 열 차이를 표시한다. 행 높이와 열 너비는 같은 셀 크기 조회를 공유한다. 일반 비교와 이력 요약에 전후 저장 너비를 mm로 표시하며, 너비만 바뀌면 텍스트 이동 대상을 생성하지 않는다. 기존 병합 표의 크기는 계속 추정하지 않는다.

새 시험은 HWP/HWPX 첫 열의 저장 너비만 달라질 때 일반 비교와 ‘결재 제출본’ 이름이 붙은 이력 요약에 변경이 표시되고, 이웃 열·행 높이·셀 텍스트 변경 및 텍스트 이동 대상으로 해석되지 않는지 확인한다. HWND 메뉴 실행은 다음 통합 슬롯에 남아 있다.

```powershell
.\isolated-app-tests.exe --exact window::window_history_summary::tests::width_only_change_appears_in_comparison_and_named_summary --nocapture --test-threads=1
.\isolated-app-tests.exe --exact agent_review::agent_cell_width::tests::a033_cell_width_approval --nocapture --test-threads=1
```
