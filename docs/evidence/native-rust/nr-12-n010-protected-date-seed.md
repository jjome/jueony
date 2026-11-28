# N010 직선 날짜 채우기의 보호된 시작 셀

직선 날짜 채우기의 공용 계획에서 보호된 시작 셀을 확인한다. 기존 2×2 계획과 같은 조건으로 거절하며, 직선의 미리보기와 적용이 동일한 `UnsupportedContent`를 반환한다. 날짜 해석과 달력 계산, 기존 대상 셀 검사는 유지했다. [2×2 메뉴 경계](nr-12-n010-two-row-date-menu-2ce8304.md)

정규 260 `ed7cf5317d29dd09`에서 각각 실제 1건, 종료 0이었다.

| 표적 | 확인 결과 |
| --- | --- |
| `n010_straight_date_fill_rejects_a_protected_seed_in_both_formats` | 저장 후 열린 합성 HWP·HWPX에서 시작 셀만 보호돼 있었다. 편집 가능한 뒤의 세 셀에도 미리보기·채우기를 모두 거절했다. 저장 바이트는 전후 동일했다. |
| `date_series_cross_leap_day_month_end_and_year_boundaries` | 보호가 없는 직선 날짜 채우기에서 윤일·월말·연도 경계를 대조했다. |

같은 봉인 EXE의 `table_dates` 스위트 4건도 모두 통과했다. 기존 병합 대상 실패의 전체 원복과 잘못된 날짜·범위 거절을 포함했다. 이번 검증은 래퍼의 저장·재열기와 계획·적용 범위다.

기준 `869a190166a7507b651c784e0ecea0e36dace5ab`, 후보 `b9764282069396278842007e0e71ac4e6768fa2d`. 봉인 EXE SHA-256 `317404ba50f3b5fdac3935e59c96d90d50d0795a4d6412e8eb864c69c7091396`, `actual/results.json` SHA-256 `404b89cfe675008e75be60f1e22f5e44a3aaf1d510a8e3387c0b33fc5c6e84bd`. 원시는 격리 작업 트리 `build/nr26/batch126-n010/n010`에 있다. 제품 변경과 표적 파일의 내용을 검증 사본과 대조했다.
