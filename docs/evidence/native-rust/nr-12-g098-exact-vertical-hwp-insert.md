# NR-12 G098 HWP 세로 병합 내부 행 삽입

기준 `d27781985cd2ad02eb7cd2bc9cadf0f7ecb3160d`. 수동 메뉴의 한 쪽 평면 2×2 표에서 왼쪽 열 전체가 하나의 세로 병합 셀이고 오른쪽 두 셀이 각각 독립인 경우에만 두 행 사이에 삽입한다. HWP에 이미 적용된 공통 형식·변위·리소스 제한과 HWPX 삽입 모델을 재사용한다. N007은 기존 단순 비병합 계약을 따른다.

HWP는 삽입 전 독립 셀과 병합 셀의 표시 높이를 저장 높이와 대조한다. 삽입 뒤 원점·너비, 독립 각 행과 병합 span의 실제 높이, 표 총합을 다시 확인한다. HWP 사본 재열기에서 전체 섹션 모델·리소스와 표시 투영을 비교한다. 재열릴 때 38바이트 표 헤더 뒤에 저장기가 추가한 0 네 바이트만 기존 표 분할과 같은 방식으로 비교본에서 인정한다. 실제 파일과 엔진 원본은 직접 수정하지 않는다.

메뉴는 기존의 즉시 삽입 방식이다. 선택 없이 보낸 명령, 기존 원본 교체 및 읽기 공유 잠금에서는 변경·Undo가 생기지 않는다. 다쪽·중첩·보호·복합 병합이나 높이 입증이 실패하는 경우는 거절한다.

## 실행 근거

Windows GNU Rust 1.93.1과 오프라인 256패치 엔진 `2d33cc40da36477e`를 재사용했다. 준비 매니페스트 SHA256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 시험 파일과 로그는 이 작업트리의 `build/rhwp-wrap/a033-cell-bold`에 있으며 링크는 한 번에 한 잡으로 실행했다.

| 실행 | 결과 | 로그 SHA256 |
| --- | --- | --- |
| Windows 시험 링크 | 종료 0 | `9a45a42fc1a1b481a8efb697aaf0126cc1fda58ac7e2c3066fa8fa0f36495434` |
| `g098-wrapper.exe exact_vertical_ --nocapture --test-threads=1` | 4 통과. 양형식 삭제와 삽입, 저장·표시 높이 `2000, 2800, 2800` 및 총합·span `7600`, 원본 바이트·복원, 중첩·과대 높이·보호·저장과 표시 높이 불일치 거절 | `dbbfddbbd9d014869a2e29fe201b7dbd18e2a7e82d4da2b57d4f1f04dbc9b2d1` |
| `g098-window.exe native_g098_vertical_rows_dispatch_and_round_trip` | 1 통과. HWND의 HWP·HWPX 각각 삽입/삭제, 동형식 재열기, 표 원점과 셀 실제 높이, 글자·폰트, 한 Undo/Redo, 대상 미선택·잠금·같은 바이트의 파일 교체·불명 높이 거절 | `aa01a2d0afb813297f12b8fe8d0b485da6618b815fb82905d0378e7e17298e9e` |
| `g098-window.exe native_n007_repeated_row_menu_uses_current_table_and_preserves_history` | 1 통과. 기존 양형식 제목/첫 본문 행 경계 | `bd7b34af76163e746ec04557dce9232a320e77399e6519f886fb2cd06e28321e` |
| `g098-window.exe native_table_cell_size_modal_guards_target_and_preserves_units_in_both_formats` | 1 통과. 기존 모달 취소·잠금·보호 및 양형식 이력 | `de8e838a1e35834713b7742233268454a9e7932231c460182c8f26f9b3a7d2c2` |
| `g098-window.exe win32_menu_ids_match_only_genuine_menu_commands` | 1 통과 | `4b3528abdd243930d07052f1cae4de59e8cf19442000740f656eb87c252eac6a` |

Win32 표적은 `--nocapture --test-threads=1 --include-ignored`로 실행했다. 위 행·아래 행 취소 대화상자는 기존 수동 명령에 없다. 소스 모델과 UI가 검증된 한정 2×2 G098 범위는 마감 가능하다. 다른 병합 토폴로지, 여러 쪽·외부 제공자·독립 한글 앱 및 실제 사용자 파일은 미실행이다.
