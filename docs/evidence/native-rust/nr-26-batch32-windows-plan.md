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

## 최종 고정 소스 실행

후속 `cf400506ae13a693a1302a8c1849322b26201e32`, 트리 `0247dedef9a2d266fb8650d2093548e0432d32ae`. 진단 후보에 대한 소스 차이는 R12 원문을 `text.to_owned()`로 복사하는 테스트 한 줄이다. 공식 257패치 엔진 `ccf528d99a449241`과 Windows GNU 오프라인 잠금 캐시를 사용했다. `build/nr26/batch32-r12-owned/run-core.ps1 -IsolatedSlotConfirmed`는 앱 일반 및 `--tests --features native-isolated-desktop-tests,model-loopback-tests` 타입 검사 각각 종료 0, 격리 앱 단일 링크 종료 0, HWND 드라이버 종료 1을 기록했다. Cargo는 `--release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu`로 실행했다. 앱 표적은 `--list`에서 이름을 확정하고 각각 별도 폐기 프로필에서 `--exact --include-ignored --test-threads=1 --nocapture`로 한 건씩 실행했다. `--list --ignored`에서 아래 A032만 기본 제외로 확인했다.

| 실제 Win32 표적 | 결과 |
| --- | --- |
| N010 수식 채우기 메뉴와 양형식 저장 | 통과 |
| R12 종료 취소 후 채팅 포커스 복원 | 실패 101 |
| R12 종료 중 저장 실패 후 채팅 포커스 복원 | 실패 101 |
| N013 스타일 갤러리 읽기 전용 미리보기 | 통과 |
| N011 HWP 다음 스타일 가져오기·거절 | 통과 |
| 합성 AI 승인 이력·예산 셀 이동 양형식 | 통과 |
| 수동 결재 제출본 이력·예산 셀 이동 양형식 | 통과 |
| A032 합성 OpenAI 단순 셀 대조군 | 통과 |
| G105 캡션 겹침 Shell 저장·Undo·Redo 재저장 | 통과 |

R12 두 프로세스의 첫 실패는 `window_tabs_test.rs:3956`에서 HWP `WM_CHAR` 입력 직후 문서가 미저장 상태인지를 검사하는 단언이다. 두 표적 모두 탭 보관과 종료 대화상자 이전에 멈췄다. HWPX 및 실제 종료 취소·저장 실패 뒤의 포커스 복원은 미검증이다. 제품 종료 회귀 여부는 이 결과만으로 확정할 수 없다.

AI 표적은 각 형식에서 로컬 적용 거절, 승인 후 업무 전환, 원래 업무에서 승인·적용, 변경 셀 저장, 명명된 제출본 비교·셀 이동, 업무 변경 후 오래된 이동 거절, Undo/Redo와 저장 이력을 순서대로 통과했다. `run-style-file.ps1`의 별도 `--test n011_style_copy_next_link`는 빌드 종료 0, 등록된 `n011_hwpx_style_copy_reimports_only_with_matching_next_definition` 정확 1건 통과였다. 원래 1173개 경로와 SHA-256은 앱 및 파일 시험 뒤 각각 차이 0, 합성 시료 6개도 차이 0이다. 실제 계정·외부 모델·한글 2024·물리 장치·운영 설치는 미실행이다.

| build/nr26/batch32-r12-owned 산출물 | SHA-256 |
| --- | --- |
| product.tar | 573d3bb925587085bd14f12bbcc5cf03fafb0529696b63074a6dc709bed59b1a |
| isolated-app-tests.exe | 23d998531a71e7370914f26c782e9462ac9f00c4cd43bc07201605fd9d0b495c |
| optional-file.exe | e3866940ba2362b754cb14e33c695465278df8d9d01a9fefa93742df69a83de5 |
| type-regular.log | a8194f7c1dc9f718dd07dfef0c697fd642c7fa5065a652ac79ded41dae43508a |
| type-isolated.log | fa0490fcd532b001afdaebae914e3f066d3704255604b7f781552d13af0cc07 |
| approved-hwnd/agent_approved_budget_cell_reopens_named_history_and_jumps_in_both_formats.stderr.log | c93dd385f4cd334aacafffa3167a4540dea92ef64909d97ba1a4ab8bedd0619 |
| approved-hwnd/r12_cancel_window_close_restores_chat_focus_with_parked_dirty_tab.stderr.log | 92ddfc2e531b62889ce0a7cd7565c914a2aa2b5806c5419810cb97c387aca6cb |
| approved-hwnd/r12_failed_save_on_window_close_restores_chat_focus_with_parked_dirty_tab.stderr.log | 81114bbc849707b74e19c069abf525b53735fa6d393bdebdd355745373e17180 |
| n011_hwpx_style_copy_reimports_only_with_matching_next_definition.log | 19fd6dfd5195e69fb18a68c91a1a0edb6759b6f8e07dc49c3031474feac9306f |
