# NR-12 N007 A036 HWP 병합 대표 선택 증인

기준 `c3a2937f0244b38a66234982731967f8efc762d3`. 기존 HWND의 병합 클릭은 `selected_merged_cell`에 대표 주소를 저장하지만, A036의 평면 셀 선택기는 그 주소를 읽지 않는다.

시험 전용 캡처는 열린 HWP 파일의 현재 쪽에서 (0,0)의 유일한 병합 대표와 같은 표의 독립 오른쪽 두 셀을 확인한다. 편집기 식별자와 문서 개정·쪽·대표 주소·검증된 파일 신원을 결속한다. HWND 표적은 캡처 직후에는 검증되고, 오른쪽 일반 셀로 선택을 바꾸거나 같은 바이트를 다른 탭에서 열면 적용 직전의 재검증이 `ChangedContext`로 끝나는지 확인한다. HWPX도 이 증인에서 제외한다. 실제 제품 A036은 양쪽 선택 모두에서 현재 병합 표를 거절해야 한다. 전송·편집·저장 변경 없이 개정, Undo 및 파일 바이트도 대조한다.

증인은 저장 보존이나 실행을 승인하지 않는다. 제품 연결의 선행 조건은 원시 HWP 줄 입력/페이지 비교 증명과 실제 적용에서 병합 선택을 다시 결속하는 별도 경로다. 현재 평면 전용 A036/A038 및 래퍼 안전 조건을 변경하지 않았다.

Rust 구문 검사와 `git diff --check`를 수행했다. Cargo·링크·HWND는 실행하지 않았다.

```powershell
& $guiTests --exact window::window_model_agent_test::window_agent_bookmark_test::subdivision_test::column_wire::native_n007_a036_merged_owner_evidence_rejects_changed_selection --test-threads=1 --nocapture
```
