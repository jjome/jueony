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

## G105 Redo 추가 준비

기존 확정 후보 및 근거를 보존하고 별도 ref에 5e348c1bdb612ec33e638fbb4f4b507f458f4c78만 적용했다. 고정 후보 69d0f90074b709e06ea3de860570a59ee2944d6b, 트리 f1d59ee3f479d2c9f72bb733a464474320fb1ae9. 차이는 window_tabs_test.rs의 시험 단언뿐이다. build/nr26/batch32-g105/product에 별도로 전개했다. 이전 1117개 보존 지문 재확인 후 준비 기록과 시료를 포함한 1131개를 새 영수증에 기록했다.

추가 exact는 window::window_tabs_test::g105_captioned_overlap_shell_save_keeps_origins_and_one_undo다. 내장 양·음수 HWP 시료를 쓰며 추가 환경 변수는 없다. 이전 공식 257의 취소·승인·Undo 1/1은 이전 결과를 유지하고, 여기서는 Redo 재저장, 지문, 캡션·원본 보존이 추가된 시험을 실행할 예정이다. 앱 표적은 9개, 별도 N011 파일 표적은 1개다.

| build/nr26/batch32-g105 입력 | SHA-256 |
| --- | --- |
| product.tar | a004fd4c5a9ceb8e3524e3a01862679d5f06f59c64fd6eee5d99517bc2672cae |
| preserved-before.json | 7a5b7507fc474a0f7434e427b8447dfaf2d3963f425a05be325fa6df58d84b58 |
| fixture-before.json | f72f3211632c52ddebb30e0900ef48c94ebb9b3de897b1c8be425c160da3760a |
| run-core.ps1 | 6f65068c479bc0f5a1127c0a3a368cc84de165c122487c4e520038fa800f3639 |
| run-hwnd.ps1 | dd9963737e6ac6eae870039424c1ab0ac090169578df2062ba0c11da45a0c105 |
| run-style-file.ps1 | adb40d09e109b785172396693f32f46db9fdc13fbc778df58dbf0b0cc98cf477 |

git diff --check와 실행기 구문 검사는 통과했다. #16 빌드·링크 종료 신호 전까지 컴파일·링크·실제 --list 및 테스트는 미실행이다.

## 최초 실행 결과

고정 후보 69d0f90074b709e06ea3de860570a59ee2944d6b의 Windows GNU 오프라인 일반 타입 검사는 종료 0, 격리·루프백 타입 검사는 종료 101이었다. `apps/editor-native/src/window_tabs_test.rs:3921`의 `on_worker_desktop`은 `fn()`을 받지만 R12 시험 드라이버가 `save`를 캡처한 클로저를 넘겨 E0308이 발생했다. 이 후보의 앱 링크, HWND 9건, N011 파일 시험 및 AI 단계는 미실행이다.

| build/nr26/batch32-g105 기록 | SHA-256 |
| --- | --- |
| type-regular.log | 5b33233151c33130e29013d5cad5218506b79fa01aa3bd6729ff6e39c4cc1570 |
| type-isolated.log | 3e5dc60da2b11cdaeff42e80cf9462701e363a102dd5941b0c22e2d116d9e8f4 |
| preserved-before.json 및 preserved-after.json | 7a5b7507fc474a0f7434e427b8447dfaf2d3963f425a05be325fa6df58d84b58 |

## 테스트 진입부 진단 재검사

감독 측의 최종 수정 대기 요청 전에 시작한 독립 진단 소스는 953ccd01d116432a8dd8ac30dddaa70aed394bcb이다. 아카이브 SHA-256은 e53d88ab5be10a0be9e8e86d02bd14ebc51365397b6ada5777a26a0f2edd8cac이다. 캡처 없는 각 테스트 진입점만 분리하자 E0308이 사라졌고 일반 타입은 종료 0이었다. 격리 타입은 같은 R12 시험의 3947행에서 E0716으로 종료 101이었다. 원문 스냅샷의 `text`가 임시 `state.preview.borrow()`를 참조하고, 그 참조를 편집과 Undo 이후 단언에서 다시 사용한다. 원문을 소유 문자열로 복사하면 기존 단언을 유지할 수 있다. 이 진단 소스도 링크·GUI·파일 실행 단계에 도달하지 않았다. 앞선 기록을 포함한 1152개 경로와 SHA-256을 전후 대조해 차이 0을 확인했다.

| build/nr26/batch32-r12-fix 기록 | SHA-256 |
| --- | --- |
| type-regular.log | 14e8be9f477fdd347370180c711aa1a34d2b4aa8933e8726a153aba1e876ff06 |
| type-isolated.log | 00b1da7a6ea46c46c50a83710b09cb64c2882a9743620090a57e3a7845fe8d52 |
| preserved-before.json | 54633854261a73acc6b269bdf874531a69b5ca5d761647e2640e7bda30575c45 |
| preserved-after.json | 40e67d0f4707239ac1dbdf0c0c39ee08d4c7b058599ca66a8cbe7119e296e6ba |
