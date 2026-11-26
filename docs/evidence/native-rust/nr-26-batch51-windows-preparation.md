# NR-26 51차 Windows 검수 준비

공용 제품 기준 `a43c59f9de66905978dd4c00499b63926e5df096` 위에 다음 후보만 순서대로 적용했다. 충돌 없이 적용됐으며 원본과 적용된 stable patch ID 17개가 모두 일치한다.

| 범위 | 원본 |
| --- | --- |
| 독립 N023·N031·N009 | `bc0c237e8 99855c8c2 bb8746db8 b7dab4d78` |
| N029 | `1bf5cfbd4 3d5077cd4 09ac8cc6` |
| N015 | `c0084ef0c 3661be89b 89c4a084` |
| G113 | `6acefe861 361fd559e 8ce38c0d9 0543bf9a` |
| G091 | `2beb3ff0` |
| G038 | `477c56a2 338fe1d5` |

G038 추가 전 소스 `963361b7f4c53d642858544c31bc0a396816fad4`를 `codex/jueony-nr26-batch51-before-nested`에 보존했다. 이 아카이브 SHA-256은 `B4D8BCACB141C377AAAAA7176205A513B8C29C7C0A6F1372DE2823C304BEDB5C`다. 최종 소스는 `6fe99bdbbbdb763637a5a1c9fbf444c6a788ee5e`, 트리는 `83433ce78b490c4f1a498bb6de3b3b4cd8578de5`, 아카이브 SHA-256은 `142B1BD4DE2C7C20E4765C199A531EFE854A64F610C9FC8F6A4589FE06772394`다. 기존 G038 증명과 교정은 제품 기준에 있어 다시 적용하지 않았다. 최종 G038 후보의 변경은 `window_body_style.rs`, `nested_cell.rs`, `paragraph_alignment.rs` 세 파일이다.

## 슬롯 인계 후 확인할 표적

- 준비본 `017171e3`의 N023 업무 트리 실제 팝업과 기초 트리 대조, N031 두 형식 합성 WinHTTP `n031_combined_body_and_layout_requires_exact_dual_approval`, N009 래퍼 `n009_refresh_stored_sum_witness`와 문법 대조를 유지한다. N009 외부 corpus는 제외한다.
- N029 `saved_cell_alignment_is_reported_only_for_a_matching_flat_table`와 너비 제어, N015 `n015_inline_picture_pair_restarts_exact_click_order_in_both_formats`와 단일 그림·사각형 2개·3개 제어, 기본 lib의 schema 4·9 왕복과 기존 보기 제어를 실행한다.
- G113 앱 `g113_representative_menu_adds_verified_hwp_latin_run`, 기존 HWPX 및 양형식 제어, 공식 래퍼 `g113_single_hwpx_slot_transfer_is_checkpointed_and_hwp_is_rejected`와 HWP 라틴·원시·양형식 제어를 실행한다. G091은 `window::window_tabs_test::window_table_caption_test::g091_drawn_rectangle_story_run_utf16_caret_roundtrip`, 기존 강제 재시작 및 래퍼 geometry를 분리한다.
- G038 공식 래퍼 `rhwp::nested_cell::tests::g038_export_nested_order_fixtures`를 `--include-ignored --exact`로 실행한다. 별도 경로 `JUEONY_G038_NESTED_FIXTURES`에 생기는 정상·보호 HWP/HWPX 4개에 대해 읽기 전용과 각 지문을 기록한다. 격리 앱 `window::window_body_style::tests::g038_native_nested_leaf_style_order_hwp`와 `g038_native_nested_leaf_style_order_hwpx`, 래퍼 `g038_nested_leaf_order_preservation_probe_hwp`와 `_hwpx`, 기존 평면 격자 앱과 평면 셀·격자 래퍼를 실행한다. 제품 후보가 다루는 범위는 소유가 입증된 깊이 1의 1×2·2×2 평문 리프와 같은 형식 재열기다.

작업트리 `build/nr26/batch51`의 스크립트에 앱 정확 표적 19개, 기본 lib 2개, 래퍼 14개와 별도 시료 생성기 1개를 준비했다. source에서 36개 선언을 확인했고, 실행할 때 각 바이너리의 `--list`도 확인한다. 공식 257패치 `ccf528d99a449241` 매니페스트 SHA-256 `51A72CACA05A4F5C6CC8EB43A2B6FB249E511ABA24DF3D6EB08B49EFB11F0390`을 재대조했다. 슬롯 인계 뒤 Windows GNU 잠금 오프라인 단일 잡으로 기본·격리 전체 타입, 단일 앱 링크, 래퍼 시료 생성, 격리 앱 및 기본 lib·래퍼 검수를 순차 실행한다.

50차 실패 원시 로그 5개, 기존 시료 기록 52개 및 e2 ZIP을 재대조했다. e2 ZIP SHA-256 `E2C3394946669C297B74DFFFE7BD8F989A5EBF830FA12371AD15229D8ACC3703`. 총 3,715경로의 보존 목록 SHA-256은 `5B416489A67F359FA22E5A54902EB25271AA6A09867BDEF1AD22FAACFC38DDAD`이며, 50차 실패 지문 목록 SHA-256은 `8EAE6C2874094929BDC3108B028B83D0B449C6A0DBDB48E33DAAD7B8E3B7ECAA`다. PowerShell 구문과 `git diff --check`를 통과했다. #12 계측과 #16 패키징 뒤 슬롯을 받기 전까지 Cargo, 링크, 바이너리 등록 확인, 생성기, 실제 HWND는 미실행이다.
