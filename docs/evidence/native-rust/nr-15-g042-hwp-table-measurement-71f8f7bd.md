# G042 HWP 직속 표 측정 무효화 조사

기준 `71f8f7bdf90a9f6727cc8977c70ab3edf0605463`, 준비 엔진 `51a97fdb577378f1`. 기존 합성 한 쪽 2×2 HWP의 SHA-256 `814db873229bf0dc51337629d1384a11f8b7bef68a9cd8b7e189b8bdefcbb512`를 확인하고 진단 전후 바이트가 동일함을 확인했다.

| 경로 | 원시 행 높이 (HWPUNIT) | 실제 렌더 높이 (DIP) |
| --- | --- | --- |
| 입력과 Undo 복원 | 3141, 6000 | 41.88, 80.00 |
| 직속 표 높이 갱신 직후 | 4571, 4570 | 60.95, 80.00 |
| 공개 `repaginate_if_needed` 재호출 | 4571, 4570 | 60.95, 80.00 |
| Redo 복원과 HWP 사본 바이트 재열기 | 4571, 4570 | 60.95, 60.93 |

`resize_table_cells_native`는 구역을 재합성하며 페이지 트리 캐시를 이미 무효화한다. 이 경로는 `measured_sections`와 `measured_tables`에서 해당 표 주소만 제거하는 `invalidate_table_geometry_measurement`를 호출하지 않는다. 그 함수는 엔진 내부 함수다. 기존 셀 속성·표 내용 높이 동기화 명령은 특정 기하가 실제로 바뀔 때만 호출하므로, 값이 같은 호출을 재측정 용도로 쓸 수 없다. 명목 기하를 바꿨다 되돌리는 방식은 편집 보존 계약이 확인되지 않았다.

가장 좁은 후속 후보는 엔진의 직속 표 일괄 높이 갱신 경계에서 **실제로 높이가 변한 표만** 기존 측정 무효화 함수로 처리하는 것이다. 현재 제품 경로에 후보를 적용하지 않았다. 해당 후보가 준비되면 이 시료에서 최초 적용·Redo·Save As 재열기의 화면과 원시 행 높이를 비교하고, 입력 바이트·Undo/Redo·파일 바인딩과 HWPX 회귀까지 확인해야 한다.

```powershell
& 'build/rhwp-wrap/nr15-g042-cache-71/probe.exe' 'build/rhwp-wrap/nr15-g042-hwp-probe/input.hwp'
git diff --check
```

진단기 종료 코드 0. 원시 모델 단언은 통과했고 조판 결과는 `immediate/redo=false, redo/reopened=true`였다. 진단 소스는 실행 파일과 같은 폴더의 `probe.rs`이며, `probe.log` SHA-256은 `d9682eae2dc4a6a7146360fd8da473d09dcac0d73d5afd1d47252a30e3ec798f`다. 전체 재열기를 제품 해결책으로 사용하지 않았다. Win32 Save As 및 HWPX 회귀는 이번에 재실행하지 않았다.
