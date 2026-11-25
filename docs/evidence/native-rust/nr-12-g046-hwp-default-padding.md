# NR-12 G046 단순 HWP 표의 기본 안 여백

기준 `caa13365ed0ae41038eb2bd333e5145cf5ee265c`. [90번 수동 계약](../../90-table-default-padding-reflow.md)의 기존 엔진 속성·재조판 경로를 Win32 메뉴 1583에서 한 페이지·한 구역의 평면 비병합 HWP 2×2 표에 연결한다. 기존 HWPX 경로와 개별 안 여백의 HWP 보호가 유지된다.

HWP 적용 전에 원본 섹션의 재생성을 대조한다. 원자 변경 안에서 모델 치수·다른 내용·자원과 개별 안 여백 및 줄 기록을 보존한다. 전후 표 외곽과 다음 내용 위치를 비교하며, 동형식 인메모리 재열기에서 화면의 모든 셀 경계·텍스트 좌표까지 확인한다. 파생 셀 경계 및 개별 안 여백 셀의 절대 세로 위치는 표의 내부 배분에 따라 움직일 수 있다. 저장된 행·셀 치수, 표 전체 높이, 후속 본문 원점과 개별 셀의 가로 조판은 유지한다. 보호·병합·다쪽 또는 원본/리소스/조판 입증 불가 입력은 기존 상태로 복귀한다.

합성 시료에 개별 네 방향 여백과 단색 채우기를 준비하고 HWP로 저장한 뒤 바깥 폭이 고정된 2×2에서 서로 다른 네 방향 및 0을 적용한다. 저장 줄 수는 상속 셀에서만 변한다. 독립 한글 및 실제 사용자 원본은 미실행이며, G045 및 A033의 HWP 개별 여백과 다쪽·중첩 표는 별도 범위다.

## 검증

Windows GNU Rust 1.93.1과 기존 오프라인 256패치 엔진 캐시 `b6aa318a7e40efc6`를 사용했다. 로그는 이 작업트리 `build/rhwp-wrap/a033-cell-bold`에 있다. 실행 옵션은 `--nocapture --test-threads=1`이다.

| 실행 | 결과 | 로그 SHA256 |
| --- | --- | --- |
| 오프라인 Win32 시험 바이너리 링크 | 종료 0 | `66b3361a430f2c1fff651e456d81fdc8db1f6200963ecc394c530f6940232f3f` |
| `g046-final-wrapper.exe g046_hwp_defaults_preserve_fixed_grid_and_following_text` | 1 통과. HWP 네 방향과 0 입력, 줄 수와 개별 줄 기록, 색 및 다음 문단, 동형식 재열기, 체크포인트, 폭·높이 조건 거절 후 바이트 보존 | `e6ef34f2cf17160aab177343eb1cf3632edb45b0d905cf95932473f8a6d03c11` |
| `window.exe native_g046_hwp_defaults_keep_fixed_grid_custom_cell_and_following_origin` | 1 통과. 격리 HWND 1583 취소·허용 밖·적용, 네 방향 및 0의 각각 한 Undo/Redo, 같은 형식 사본 재열기와 원본 바이트 | `ca08c223f8cddfa358bc6655020a734a985aeafe30d0808350a328fe7273ebaf` |
| `window.exe native_table_default_padding_reflows_only_inheriting_cells` | 1 통과. 기존 HWPX 1583과 지원 밖 HWP 1×2 거절 | `1a8bf4a00b91097660cd7f67b4f21bbf4f929fd3705e72ddb02c55926de5d3da` |
| `window.exe native_hwpx_cell_padding_preserves_content_history_and_inactive_margins` | 1 통과. HWPX 개별 안 여백 | `9c4043aa4dbd1cf439b786e21276ca0300965b3bba0ced27d3c76501c298731a` |
| `window.exe native_a033_local_cell_fill_round_trip` | 1 통과. A033 양형식 배경색 적용·복귀 | `19632cadce436e0c1d63bfccad28d76bd9ebb82de1dc3285b949d5d3f7203aa0` |
| `window.exe win32_menu_ids_match_only_genuine_menu_commands` | 1 통과. 기존 ID | `f6d726a9360b5c641a762d018af7e780ee6bfdc75410456bba4f714e3effcf89` |
