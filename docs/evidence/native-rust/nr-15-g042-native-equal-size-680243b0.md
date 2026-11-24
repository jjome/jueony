# G042 Windows 셀 행·열 균등 회귀

기준 `680243b0166397d888677bf9fe382aef79837c73`, Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`. 격리 HWND의 셀 클릭, F5 블록, 행·열 균등 메뉴를 사용했다.

- HWPX 2×2 표에서 각 축의 균등 명령을 차례로 적용했다. Undo 두 번은 원래 화면 셀 경계를 복구했고 Redo 두 번은 적용 결과를 복구했다. 같은 형식 사본 재열기에서 네 셀의 저장 크기와 한글·보조 평면 문자, 원본 파일 바이트를 확인했다.
- 기존 HWPX 시험에서 전체 행·열을 덮는 선택, 선택 방향, 합계·나머지, 잘못된 폭 합계, 내용 최소 높이 초과, 병합·중첩 및 다른 탭의 표에 대한 오래된 대상 거절을 다시 통과했다. 기존 양형식 개별 크기 모달도 통과했다.
- HWP에서는 두 균등 메뉴가 비활성이다. 명령을 직접 보내도 표시 경계·버전·Undo 이력·입력 파일이 유지됐다.

HWP를 막는 두 형식 가드를 실험적으로 분리하면 메뉴는 실행됐다. 그러나 최초 적용 직후 둘째 행의 높이는 80.00 DIP, Undo→Redo 뒤에는 41.88 DIP였다. 표시 결과와 이력이 일치한다는 보존 조건을 충족하지 않아 실험 변경은 되돌렸다. 재착수 조건은 HWP에서 최초 적용·Redo·재열기의 행 높이와 원시 저장 모델을 같은 합성 자료로 일치시키는 것이다. HWP 균등 성공·저장 재열기와 실제 한글 비교는 미검증이다.

```powershell
& 'build/rhwp-wrap/nr15-g042-baseline/harness.exe' --include-ignored --test-threads=1 --nocapture native_g042_equalizes_hwpx native_hwpx_equal_rows native_hwpx_equal_columns native_table_cell_size_modal_guards
git diff --check
```

최종 표적 4건 통과. 로그 SHA-256 `53bca475065ba434e184d8f49cb3b38d3272f0f111b5d41859ef0be30b961b7e`. 실험 로그는 `build/rhwp-wrap/nr15-g042-680/win32-final.log`에 있다.
