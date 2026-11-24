# NR-15 G022 사각형 겹침과 배율 회귀

기준 `3b8ae9065fc2561dfde0c72e4929750e8a1bcb35`의 후보 집계에서 글상자 렌더 노드가 사각형으로 세어졌다. 그 결과 독립 사각형과 글상자가 같은 쪽에서 떨어져 있어도 독립 사각형을 그리지 않았다. 후보 집계는 엔진이 독립 사각형으로 표시한 노드만 사용하도록 수정했다. 겹침 검사는 여전히 글상자·PNG·수식을 포함한 렌더 트리를 검사한다.

| 격리 Win32 검수 | HWP 및 HWPX 결과 |
| --- | --- |
| 단일 직속 사각형 | 축소·확대한 실제 HWND에서 실선 바깥, 축 경계 바깥쪽에 걸친 실선, 채움 내부의 픽셀과 동일 좌표 클릭이 일치했다. 빈 실선 내부는 별도 단위 시험으로 확인했다. 읽기 전용 P, 취소·포커스, 원본·Undo 보존과 같은 형식 재열기도 통과했다. |
| 개체 겹침 | 합성 문서에서 PNG·글상자·수식 클릭점이 각각 뒤쪽 사각형의 엔진 경계 안에 있음을 확인했다. 두 배율 모두 기존 개체와 해당 P 경로가 선택되고, 뒤쪽 사각형은 픽셀이나 히트에 나타나지 않았다. |
| 같은 쪽에서 분리된 개체 | PNG·글상자·수식은 각각 선택됐다. 떨어져 있는 단일 사각형의 단색 픽셀과 클릭·P 진입도 두 배율 모두 유지됐다. |

초기 혼합 시험은 실선에 가까운 점을 채움 비교에 사용해 축소 시 혼합 색상이 검출됐다. 혼합 페이지의 비교점은 간섭이 없는 내부로 옮겼고, 별도 단일 사각형 시험은 실선과 채움, 바깥 배경을 각각 검사했다.

```powershell
& 'build/rhwp-wrap/nr15-overlap-3b8/harness.exe' --include-ignored --test-threads=1 --nocapture native_basic_rectangle_paints_owner_bounds native_overlapped_rectangle_yields_to_existing_objects basic_rectangle_stroke_does_not_capture_empty_interior native_equation_inspector native_selected_png_resize_modal native_selected_png_placement_modal native_selected_textbox_modal
git diff --check
```

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`로 빌드했다. 최종 표적 7건이 통과했다. 로그 `build/rhwp-wrap/nr15-overlap-3b8/win32-verified.log`의 SHA-256은 `8dab4e86fe073788273114b8a0eacb6555e16b101469b353f9149b09dba22fa0`이다. 안티앨리어싱 가장자리의 부분 채움 픽셀 전수 검사, 복합 도형, 실제 사용자 자료 및 전체 릴리스는 검증 범위 밖이다.
