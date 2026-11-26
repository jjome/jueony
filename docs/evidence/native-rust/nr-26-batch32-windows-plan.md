# NR-26 32차 임시 통합 준비

최종 기준 전달 전 충돌·입력 확인을 위해 로컬 main 105823e515ba9538372abc3e514f58ec61d0dc50에서 ee4ab08cf, 0c298f4b, 4988c951c, 2cc6bc2c, f7cb800ae, 2f45224de, ceec6f2d9, 81d0ff47a, 08eec54883e5f04556ddbcd8200627ba9cec2b8b를 순서대로 적용했다. 충돌 없음. 임시 소스 8de8851a037ba1048b30c4cb544acc906f181ba7, 트리 8e4a89cb167d22267a42126abc9512c0dd54cb31. 공식 257 패치·준비 코드·Cargo.lock은 31차와 동일하다. G039 중첩 및 G105는 확정 대기다.

31차 영수증 1009개를 재대조하고 31차의 원시 로그, EXE, 실패 출력과 시료를 포함해 1104개를 build/nr26/batch32-preparation/preserved-before.json에 기록했다. G039 합성 시료 여섯 파일의 읽기 전용 사본은 원본 내용 SHA-256이 일치했다.

| 입력 | SHA-256 |
| --- | --- |
| product.tar | e3dce41b50358fa0ac7bbe404c4c32e58695f0046db5cc69b50915bec73570a3 |
| preserved-before.json | 167eda1c0a7f575c29a740c83b3c668c515911fce85bbd461e5a77c04ae81c17 |
| fixture-before.json | 2fe2517ab5f34238f754d7779392c1a451bf0f48d1ca18de36758b2336994456 |
| run-core.ps1 | 97c69cbe0c43329cb9d87b0b59ef857e3f1860df47428ea2934971b891334bc4 |
| run-hwnd.ps1 | f0c02c22ac4fca6a277e0338d36ca3c8924e8a7accf0d8c94f03e93f26a75874 |
| run-style-file.ps1 | 3970345ad9acb14ed86ece3e6e24c054a001de0d8c6781e528ec4e74cfe5fac3 |

예상 HWND는 N010 native_formula_fill_menu_opens_and_saves_both_formats, R12 r12_cancel_window_close_restores_chat_focus_with_parked_dirty_tab 및 r12_failed_save_on_window_close_restores_chat_focus_with_parked_dirty_tab, R04 n013_native_gallery_preview_is_read_only 및 n011_hwp_next_style_import_win32_roundtrip_and_reject, AI·수동 이력 agent_approved_budget_cell_reopens_named_history_and_jumps_in_both_formats 및 approval_submission_history_jumps_to_exact_budget_cell_in_both_formats, 기존 대조 native_openai_a032_simple_cell_menu다. 별도 공개 반환값 파일 타깃 --test n011_style_copy_next_link에서 n011_hwpx_style_copy_reimports_only_with_matching_next_definition을 사용한다. 소스와 PowerShell 구문을 확인했다.

#16의 최적화 포터블 작업과 최신 기준 확정까지 타입·링크·실제 --list와 HWND·파일 시험은 미실행이다. 본 임시 소스는 최종 실행 기준으로 사용하지 않는다.

## 확정 기준과 입력

최종 base 46fb351c988bc473b9e828a52ddf222aec0630b3에 위 아홉 커밋을 같은 순서로 충돌 없이 적용했다. 고정 소스 70bf025efefabfc57e1abab9d62457ecb0e3363c, 트리 900ea56fddb7f8cb9c787631e594aac3598a6010. 임시 후보와 apps·engine·scripts가 일치한다. 31차 실패 stdout·stderr를 포함한 이전 영수증 1104개를 재확인하고 임시 32차 기록을 더해 1117개를 보존한다. 메뉴 294개, 중복 0이다.

| build/nr26/batch32 입력 | SHA-256 |
| --- | --- |
| product.tar | e2da21cce41a2b90ff8e2e011a8712da3242c4dc3a24088cca286566116e8d68 |
| preserved-before.json | bf936f924545bd9f64bd9700c05f982af1c5f7144b6f8d9fe31105605887d16c |
| fixture-before.json | 488651e23858ea94049f975f3c1b993be5cec058e508f06ee4d1a142879284ff |
| menu-check.log | 49aa8f3d3290c42ec09fb4eb2b5ca44c87864f7bd1da9389987047c99341326f |
| run-core.ps1 | 397016077b0e019db4137fd9ab8e45805e01fa9b425eef6db6ad8b192a2d41e2 |

실행 전에는 새 EXE가 없으므로 실제 등록 및 ignored는 미확인이다. 실행 신호 후 새 EXE의 --list와 기본 ignored 플래그를 대조해 정확히 실행한다. #16 공식 빌드 및 감독자 시작 신호 전까지 컴파일·링크·HWND는 미실행이다.
