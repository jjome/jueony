# NR-12 G042 HWP 행·열 균등 연쇄 검증

기준 `6f24323bbae6106f2d980cbe4c5dfde6e73b146d`와 엔진 `2d33cc40da36477e`. 기존 HWP 행 균등 후 열 균등의 거절을 정확한 엔진으로 재현했다. 6000·8000 HWPUNIT 열이 7000·7000으로 바뀔 때 같은 표 외곽 너비가 186.6666666666667과 186.66666666666666 DIP로 계산됐다. 표시 행 높이와 표 원점은 일치했다. 합성 시료를 기존 크기 변경·재측정 포트로 독립 대조한 결과, 내용은 셀 경계에 들어갔고 HWP export의 content-loss는 0이며 재열기의 경계와 일치했다. 따라서 이전 거절은 내용 최소나 저장 모델 지문 검사에 이르기 전 렌더 외곽의 정확한 실수 비교에서 발생했다.

전후 표 외곽과 표시 행 경계에만 1e-9 DIP 차이를 허용한다. HWPUNIT 1개는 약 0.01333 DIP다. 셀 내용 넘침, 정확한 저장 행·열 치수, 저장 후 재열기 렌더, 모델과 리소스 지문, 행 균등 최소 높이 검사는 기존 조건을 사용한다. 이전 내용 넘침 시료는 거절 대상이다.

G042의 검증 범위는 한 쪽 평면 비병합 2×2 표에서 두 축을 차례로 선택해 적용하는 경로다. 한 명령에서 두 축을 함께 바꾸는 경로, 병합·중첩·여러 쪽 표, 독립 한글 앱과 실제 사용자 파일은 별도다.

## 검증

Windows GNU Rust 1.93.1, 기존 오프라인 256패치 엔진의 준비 매니페스트 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`. 새 시험 링크는 한 번에 한 잡으로 실행했다. 시험 디렉터리는 `build/rhwp-wrap/a033-cell-bold`이며 Win32 표적 실행 인자는 `--nocapture --test-threads=1 --include-ignored`다.

| 실행 | 결과 | 로그 SHA256 |
| --- | --- | --- |
| `g042-sequence-probe.exe` | 기존 거절, 원래 행 경계·내용 적합 및 동형식 렌더 대조 | `1bbe75355bb558abac5864af130dc75774d1a5d3d6ae4f2bf6d6423a780caf48` |
| 오프라인 Windows 시험 빌드 | 종료 0 | `2a18a55fe7ea19a0d7e8828252d9803159f1d3e3e8222e02e95d7bb6c4256d4e` |
| `g042-exact-window.exe native_g042_equalizes_verified_two_by_two` | 통과. 실제 HWND HWP·HWPX 각각 행→열, 열→행. 양 단계의 저장 재열기와 순서별 두 번 Undo/Redo, 반대 축·표 위치·내용·원본 확인 | `b388338a78b091bb44461073e3be582010c92f9cf9a7c49a1acf251d944f2c63` |
| `g042-exact-window.exe native_g042_columns_only_preserve_row_tracks_in_both_formats` | 통과. 양형식 단독 열, 다른 탭과 같은 바이트의 원본 파일 교체, 행과 후속 문단 보존 | `2332dfe8106957765e4f0fb7146b9b9efa5a9bc00700531c004340dd17a6e740` |
| `g042-exact-window.exe native_hwpx_equal_columns_preserves_band_sum_and_remainder` | 통과 | `8adce40b293ec37d4fab64f355afd9b78cddb54b7a65e72a1d331f9b8a1abe71` |
| `g042-exact-window.exe native_hwpx_equal_rows_preserves_remainder_and_common_height_slack` | 통과 | `ea7b5355e72f4b9f665eb1cb03f04360bf4fef0e13f967183562eba3b5880617` |
| `g042-exact-window.exe native_table_cell_size_modal_guards_target_and_preserves_units_in_both_formats` | 통과. 양형식 보호 셀과 잠긴 표, 원본 및 수동 크기 회귀 | `d227c10b07155ef2ff2ca953b95701cf02e940f4e29fae41101d46c79c5b7c2a` |
| `g042-exact-window.exe win32_menu_ids_match_only_genuine_menu_commands` | 통과 | `87435cd1aaba0ff37aa3045108a252258f94a69b5087fb093955e0b77508bf02` |
| `g042-overflow-probe.exe` | 통과. 이전 15글자 넘침 HWP 시료를 거절하고 바이트·화면·Undo 보존 | `4d007db263dc4406c137fb4f7fd25944d33d204b0bc017bd67273127db565c43` |

기존 PDF 헤더 확인 시험에 D2Coding 대체 글꼴 경고가 있었다. PDF 글리프 대조는 미실행이다.
