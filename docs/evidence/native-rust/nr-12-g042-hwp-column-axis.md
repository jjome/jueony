# NR-12 G042 HWP 열 너비 균등의 축 분리

기준 `f480fed69f097c27dd626dfef3087aa13170caf2`. 이 기준에는 2×2 HWP의 양축 메뉴와 단일 표 재측정 보정이 이미 있다. 기존 HWP 행 높이 검증과 재측정 포트, HWPX 양축 메뉴를 유지한다.

HWP 열 균등에만 검증을 추가한다. 표 전체 위치와 크기, 양쪽 행의 표시 경계 및 높이가 달라지거나 글자 경계가 셀을 벗어나면 기존 래퍼 트랜잭션 안에서 되돌린다. 같은 형식으로 메모리에 직렬화하고 다시 열어 저장 열·행 치수와 표/셀/텍스트 렌더 좌표를 확인한다. 메뉴는 기존 포트에서 열린 원본의 파일 신원을 재확인한다. 다른 탭, 같은 바이트로 바뀐 파일과 기존 범위 밖 표는 거절한다.

행 적용 직후 열까지 바꾸는 기존 연쇄 HWP 시료는 예비 캐시 시험에서 새 열 가드를 통과하지 못했다. HWP 결과의 보장 범위는 각각 독립된 축이다. HWPX의 기존 연쇄 적용 회귀는 별도로 유지한다.

## 검증

릴리스 영수증 생성 뒤 Windows GNU Rust 1.93.1에서 해당 릴리스의 256패치 엔진 `2d33cc40da36477e`를 재사용했다. 준비 매니페스트 SHA256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 소스와 래퍼·앱은 전용 작업트리의 `build/rhwp-wrap/a033-cell-bold`에 시험 링크했다. 실행 옵션은 `--nocapture --test-threads=1 --include-ignored`다.

| 실행 | 결과 | 로그 SHA256 |
| --- | --- | --- |
| 오프라인 Windows 시험 링크 | 종료 0 | `874416b0c0457cbe410bc4d3d7b29eeba9f0d3c5133ce28380a63606402f12a4` |
| `g042-exact-window.exe native_g042_columns_only_preserve_row_tracks_in_both_formats` | 1 통과. 양형식 열만 균등, 행 치수·표 위치·다음 문단·내용·정렬, 초기/Undo/Redo/동형식 재열기, 다른 탭·같은 바이트 파일 교체 및 원본 바이트 | `7f2c682048c68841eec32aef8cbdba02b4e2889f89a078b53d0bf9a5ceb57f60` |
| `g042-exact-window.exe native_g042_equalizes_verified_two_by_two` | 1 통과. HWP 행 독립과 HWPX 양축 연쇄, Undo/Redo·동형식 재열기 | `4e0b0b80db5ade6b3c5944b83553b7be668ae995bb2159fb350be8d461e94c01` |
| `g042-exact-window.exe native_hwpx_equal_columns_preserves_band_sum_and_remainder` | 1 통과. 기존 HWPX 열·선택 보호 | `eb31452ba3e2298226c2b5054a014a688acef4b2fc0be72cbc18a2aa9f43e4fb` |
| `g042-exact-window.exe native_hwpx_equal_rows_preserves_remainder_and_common_height_slack` | 1 통과. 기존 HWPX 행과 내용 높이 보호 | `02f8b20727ec0e11edcea21298351c3888232fd4587f765d06708c639e418375` |
| `g042-exact-window.exe native_table_cell_size_modal_guards_target_and_preserves_units_in_both_formats` | 1 통과. 두 형식 시료의 잠금·보호와 수동 크기 회귀 | `84e560409c92ea63d20f507431a3868bfd8ee9b1c2edb04a8b1e0d86f0d1d98e` |
| `g042-exact-window.exe win32_menu_ids_match_only_genuine_menu_commands` | 1 통과. 기존 메뉴 매핑 | `ef055e3fdacd9492a02975e7ad12d22e12e59bec7c4e9ff74568a5cdddda2667` |
| `g042-overflow-probe.exe` | 종료 0. 24000 HWPUNIT 폭의 2×2 표에서 오른쪽 하단을 19000×1700으로 지정하고 '가'를 반복한 합성 HWP. 15글자의 좁아지는 열이 `Unsupported`로 거절되고 바이트·화면·Undo 보존 | 7497c3446663629322a3e2d5353cae524075359c8e19105c7435ead327611feb |

독립 한글과 실제 사용자 파일은 미실행이다. 기존 PDF 생성 표적은 PDF 헤더만 확인하며, 실행 환경에서 D2Coding 대체 글꼴 경고가 있었다.
