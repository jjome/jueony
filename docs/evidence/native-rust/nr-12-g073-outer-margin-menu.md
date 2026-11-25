# NR-17/NR-12 G073 표 바깥 여백 편집

기준 `56e9aa580179c2fcafebf4285215cc7c8f144e1c`. 기존 G073 근거는 저장·재열기를 검증했고 네 방향 입력을 제공하는 네이티브 앱 경로는 없었다. 메뉴 1820에서 한 쪽 평면 2×2 본문 표를 선택하고 왼쪽·오른쪽·위·아래를 mm로 지정한다.

준비 엔진의 공개 `set_table_properties_native`를 재사용한다. 대상의 의미 모델·공통 개체 여백·있을 경우의 HWP CTRL 캐시를 읽어 서로 일치하는지 대조한다. 캐시는 엔진의 기존 동기화 호출에서만 바뀐다. 범용 setter가 HWPX의 독립 `common.attr`를 2753296에서 0으로 복사하는 합성 사례를 재현했으므로 기존 형식 플래그를 복원한다. 나머지 대상 모델·섹션·자원, 다른 표의 표시 위치와 대상 셀의 상대 위치·치수는 적용 전후에 대조한다. 같은 형식의 메모리 재열기까지 통과한 뒤 실제 변경을 이력에 기록한다.

대상 표의 캡션·병합·중첩·보호, 페이지 경계를 넘는 설정, 재생성이 검증되지 않는 원본에는 적용하지 않는다. 대상은 셀 선택과 파일 신원에 묶이며 같은 바이트의 다른 파일도 거절한다. 기존 캡션 시료의 저장 보존 근거는 [별도 G073 시험](nr-17-g073-table-outer-margin.md)에 있다. 캡션 표에서 1820 편집을 지원하지 않는다.

## 검증

Windows GNU Rust 1.93.1과 오프라인 준비 엔진 `2d33cc40da36477e`의 256패치를 재사용했다. 매니페스트 SHA256 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`. 전용 작업트리의 `build/rhwp-wrap/a033-cell-bold`에서 각 링크를 순차 실행했다. Win32 시험 인자는 `--nocapture --test-threads=1 --include-ignored`다.

| 실행 | 결과 | 원시 로그 SHA256 |
| --- | --- | --- |
| Windows 시험 링크 | 종료 0 | `f339fdfe373ba38c14c6e09f68f43ea681408aa025455c9d478f1cf5a1a50aae` |
| `g073-wrapper.exe g073_outer_margin_round_trip_preserves_model` | 통과. HWP/HWPX 각각 네 방향 적용과 원래 값 복귀의 동형식 재열기, 내용·채우기·레이아웃·체크포인트, 페이지 폭 초과와 보호 셀 거절 후 원본 바이트 | `fd9af4ad6b08928c0d2d990eb8aa7d9a556ddd43cf61de79b3dd77c40f15811c` |
| `g073-window.exe native_g073_table_outer_margin_in_both_formats` | 통과. 실제 격리 HWND 1820, 네 방향 입력·취소, 셀 이동과 같은 바이트 파일 교체 거절, 단일 Undo/Redo, 동형식 사본 재열기·원본, 안 여백·색·내용·치수 보존 | `08b852d56f195207f41105b0cf57addca09605e06e3f4a4cbb2d149b40bba7ae` |
| `g073-adjacent-probe.exe` | 종료 0. 두 형식에서 캡션이 있는 첫 표는 대상 거절. 둘째 표 변경·재열기 후 첫 표 표시 위치, 캡션 및 전체 모델 지문이 동일 | `7d2e514e970e65aa43b3ac84338a6971f3cb8656018cb0fd7d47a5ef98486bd1` |
| `g073-window.exe native_g046_hwp_defaults_keep_fixed_grid_custom_cell_and_following_origin` | 통과. HWP 기본 안 여백 | `ae12d85b3e028a40050bdc15eb61c841746d5892f2f9a3e42e2e7f5f1309a6e8` |
| `g073-window.exe native_table_default_padding_reflows_only_inheriting_cells` | 통과. HWPX 기본 안 여백 | `2c00ca38d72be408465b839662183fb501ba3f59c8564279e3de52f87f5bfc91` |
| `g073-window.exe native_a033_local_cell_fill_round_trip` | 통과. 양형식 셀 색상 | `74d6341e93d9cc501dbf328f967e377b38c50bd617e066d2b868c2d69aeed82e` |
| `g073-window.exe win32_menu_ids_match_only_genuine_menu_commands` | 통과. 1820 및 종전 번호 매핑 | `88286c0dca4a5ae17bb5f442537ad625fd549efd1c2b9bb528217a9bca848d4d` |

독립 한글 앱, 다쪽 표, 실제 사용자 파일은 미실행이다.
