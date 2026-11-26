# 결재 제출본과 Excel C2 인용의 통합 시험

기준 `2c792744fb4411b542c6b983eae727d49a4ce238`에 메뉴 1853이 포함되어 있다. 새 시험은 기존 결재 이력 시험과 1853의 루프백 드라이버를 재사용한다. 제품 코드는 변경하지 않는다.

한 격리 Win32 창에서 HWP와 HWPX를 같은 폐기용 업무에 순서대로 연다. 장비비 12,000,000원이 있는 최초 저장본에 ‘결재 제출본’을 지정한다. 메뉴 1853에서 연결 합성 XLSX의 `현행!C2`를 찾고, 모델 요청과 선택한 한 셀의 전송에 각각 동의한다. 루프백 요청의 사용자 메시지에 정확한 원문과 C2 값 하나가 있고 지정 도구가 `replace_simple_cell_text`인지 확인한다.

별도 로컬 적용을 승인한 뒤 AI 편집 기록의 전후 값을 확인한다. 일반 저장으로 14,500,000원을 디스크에 반영하고, 작업 루트의 제품 이력 UI에서 ‘결재 제출본’과 비교한다. 같은 결과의 이동 버튼으로 1구역 1쪽 2행 2열에 이동한다. Undo/Redo 각 한 번은 현재 편집기 값만 바꾸고 저장본·이력·XLSX 원본을 보존해야 한다.

```powershell
.\isolated-app-tests.exe --exact window::history_comparison::tests::excel_approved_budget_cell_reopens_named_history_and_jumps_in_both_formats --include-ignored --nocapture --test-threads=1
```

기존 34차 부정 경계 시험은 계속 별도 표적으로 유지한다. 이 후보의 새 HWND 실행은 통합 슬롯에 남아 있으며 운영 계정, 외부 네트워크와 새 앱 링크를 사용하지 않았다.
