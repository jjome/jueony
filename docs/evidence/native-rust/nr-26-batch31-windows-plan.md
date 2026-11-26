# NR-26 31차 Windows 통합 검수 준비

로컬 main 2df1ec6feaa0fb4f3459a846fab286d1130b9aac에 d89a0285146bbeb7541647117473c90625c68861와 2e4601bc8488c6325925ce52e0afb246d3953a59를 순서대로 충돌 없이 적용했다. 고정 준비 후보 ead9d7ef5a8096acfde0e3bb5da71abf1028df84, 트리 e2b5c8d7f4940cb1d734434747d15f7ab089d876. 30차 AI 이력 후보는 대기다. 공식 257 ccf528d99a449241의 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390과 기존 Cargo.lock을 대조했다. 메뉴 ID 294개 중복 0.

build/nr26/batch31/product에 정확 제품 아카이브를 전개했다. 30차 영수증 912개를 다시 대조하고 30차 결과·실패 로그·EXE 및 시료를 포함해 보존 지문 975개를 기록했다. 기존 각주·머리말·본문 여섯 파일을 읽기 전용 복사했고 기존 내용 SHA-256이 같다.

| build/nr26/batch31 입력 | SHA-256 |
| --- | --- |
| product.tar | 2aa8b03076d4f5db9364d819b32d5a727b4790bb9b0728ded5e36a18dd4e2363 |
| preserved-before.json | e80b6c6c0e389b7646bef0cf5cedcc2a8d843ede6c94b6888057676bc51521de |
| fixture-before.json | a1cbccabed7db2c20bcc3d26f14c74ba9c65708ec6ab3bc0e6a0a988d8bc7569 |
| menu-check.log | 49aa8f3d3290c42ec09fb4eb2b5ca44c87864f7bd1da9389987047c99341326f |
| run-core.ps1 | 14a08670fe9d3ef3f51586aa93473b369ddd7706f34a16d8db590a544af3117a |
| run-hwnd.ps1 | 92456e2464037bd0de03ef7e4dcb6f7f5c46ecad4ccd8dd888a33058eecbff97 |
| run-libraries.ps1 | f927eec0a47794f8a4f0671a18ea2a8703f0f1274265e7cbf490844abf356be2 |

| 타깃 | 예상 정확 표적 |
| --- | --- |
| 앱 Win32 | window::window_form_copy_test::native_final_two_line_macro_library_records_atomically, native_cell_recording_replays_in_both_formats_and_rejects_complex_cell, native_business_form_menu_saves_only_approved_new_paths |
| R04 라이브러리 | final_two_line_approval::tests::final_two_line_local_approval_is_atomic_in_both_formats, final_two_line_approval::tests::final_two_line_v1_cannot_distinguish_original_character_format |
| R11 라이브러리 | macro_store::tests::r11_legacy_v1_reopens_through_macro_and_form_ports_in_both_formats, macro_store::tests::legacy_definition_preview_is_read_only_and_import_is_workspace_scoped |
| R11 통합 파일 타깃 | --test r11_cell_publication의 r11_cell_recording_rolls_back_and_retries_without_crossing_workspaces |

잠긴 오프라인 Windows GNU 일반·격리 cargo check와 같은 257 Cargo 그래프의 저메모리 단일 앱 링크, --list 후 각 exact 실행을 준비했다. 소스 경로와 실행기 구문을 확인했다. 현재 31차 타입·링크·실제 실행은 미실행이다.

## 30차 별도 A032 대조

30차 고정 054a3a5cd26241de0b881e972ba64cc4ec9580a9의 기존 EXE SHA-256 c9a3518bb54faee9d55ba91c35ff5a307b626500139f70bfe17da54c9041d55e를 확인했다. 기존 목록의 window::window_model_agent_test::window_agent_bookmark_test::delete_test::replace_primary_test::wire_test::native_openai_a032_simple_cell_menu를 다른 격리 GUI가 없을 때 새 합성 폐기 프로필로 --exact --ignored --test-threads=1 --nocapture 실행했다. 1/1 통과, 종료 0, 3.43초. 30차 AI 이력 표적의 모델 표시 실패와 별도로, 이 EXE의 기존 A032 승인 메뉴 경로는 통과했다. 새 링크·외부 요청은 없었다.

build/nr26/batch30/a032-control의 command.json SHA-256 640a4109e51d561df88ce215d7d3b6a612280f80c75edf56f7c5d8f256414437, stdout.log SHA-256 85245d79ce494329d076fedcba58ef7660fa8074739afa89f3ed5a0a670248af, stderr.log SHA-256 e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855. 기존 실행 폴더와 로그는 보존했다.

## 최종 후보의 실제 실행

준비 후보에 37b227983, 2f45224de2efde1d5016844fb9a9dac357f55811, ceec6f2d9318f394345250026ec7c81ddb0dccbf, 81d0ff47af5c1b9ef9e33e1e495e8931d2cca631을 순서대로 충돌 없이 적용했다. ceec까지의 1efb3d2f 후보는 다른 컴파일러를 기다리던 중 종료했으며 해당 후보의 타입·링크는 시작하지 않았다. 실행 고정 0a2421af8e8b38cd7877fbd849d3284c2283428b, 트리 fbbdfffd7cd324e167e9316aea311ae2b98f2f6d. 엔진 락과 준비 스크립트가 동일한 공식 257을 사용했다. 메뉴 ID 294개 중복 0.

일반·격리 Windows GNU 오프라인 잠금 타입과 단일 저메모리 앱 링크 및 --list 종료 0. 링크 직전 가용 물리 4,401,041,408바이트, 커밋 32,594,477,056바이트, 경합 컴파일러 0. 등록 855개에서 지정 일곱 정확 표적을 각각 독립 폐기 프로세스에서 실제 실행했다. 통과 6, 실패 1, 미등록·시간 초과 0.

| HWND 정확 표적 | 결과 |
| --- | --- |
| native_final_two_line_macro_library_records_atomically | 통과 |
| native_cell_recording_replays_in_both_formats_and_rejects_complex_cell | 통과 |
| native_business_form_menu_saves_only_approved_new_paths | 통과 |
| native_workspace_macro_rename_is_scoped_and_confirmed | 통과 |
| agent_approved_budget_cell_reopens_named_history_and_jumps_in_both_formats | 실패 101 |
| approval_submission_history_jumps_to_exact_budget_cell_in_both_formats | 통과 |
| native_openai_a032_simple_cell_menu | 통과 |

신규 AI 이력 최초 실패는 preview.rs:5189:9의 select_simple_cell_text_for_test에서 Some(false) 대 Some(true) 단언이다. SetFocus 확인 뒤 셀 선택을 설정하는 단계다. 같은 선택 도우미가 케이스 안에서 반복되며 이번 stderr에는 어느 호출인지 표기되지 않았다. 최종 AI 승인·이력·셀 이동은 미입증이다. 30차의 최초 실패는 모델 표시였으며 동일 EXE A032와 이번 31차 A032는 별도로 통과했다.

다른 Cargo 작업 종료 후 별도 타입으로 같은 후보를 사용한 비GUI 6/6이 통과했다. R04 final_two_line_local_approval_is_atomic_in_both_formats와 final_two_line_v1_cannot_distinguish_original_character_format, R11 r11_legacy_v1_reopens_through_macro_and_form_ports_in_both_formats, legacy_definition_preview_is_read_only_and_import_is_workspace_scoped, r11_cell_recording_rolls_back_and_retries_without_crossing_workspaces, r11_rename_definition_is_atomic_and_workspace_scoped를 각각 정확히 1개씩 실행했다. 이름 변경 테스트 소스는 #15 37b227983과 내용이 같다. 이 결과는 31차 통합 Cargo 바이너리의 별도 실행이다.

| build/nr26/batch31-focus 산출물 | SHA-256 |
| --- | --- |
| product.tar | f8a7b979a81085f6752786a7a4cd0be480885b2766ab5d94c58ce574725f20de |
| isolated-app-tests.exe | f27f54ec1568f746f84ab60fff6aea0425c9185ffe2dc3b3dc186816bf7d9c63 |
| type-regular.log | a6153894230e07453c9559b1898514cf3ca4fa73397f607fc805f3c01bac95c9 |
| type-isolated.log | f627d04fe879b53a3af0d30c05d6dc5ac29142b0631dad6ded9e8d62770ad9b6 |
| cargo-test.jsonl | c8b99fe44f8c8e2d4fd8c3c77c9ae7a65a4185fd74eddc5d9fe0f67a4ce265a6 |
| hwnd-driver.log | ef558bc6800f4a165f8c085e1d4760a4c7826b524246b81ce46ececbf204fa15 |
| AI 이력 stderr | cc31c2c4ad74974e9fd5a6916354c7fb1723056656b9c3a9cf9671755892d4e1 |
| optional-lib.exe | bb6f91dbb4d5080aa3c8ea0ff01682f8f7a2d99b1364e55cf3dcaf8fb60ab146 |
| optional-file.exe | 0b82f5780c721a4db59e2cc59f3f5aea40092b20725a75ee032a8764421b4cf2 |
| optional-rename.exe | 5dc424d9c48b7b207800443367eb43b71c372e6bcac95c80b97f5ea1f78ebc4e |
| 이름 변경 파일 시험 로그 | fea1975885a3f6ba397583c5a42e3735276b5b9c945e0502c2d4baae0f12babf |
| preserved-before / after / after-optional.json | a2427ca2260ad3036ead23897b40ffb5e6c777537fa2132c5956c624f0cee5db |
| fixture-before / after.json | 23796cd4cca82ee424dbd38d45c5362548dcbbb6bb0c91c4758da4168af51680 |

보존 항목 1009개와 합성 시료 6개의 실행 전후 SHA-256이 동일했다. 정규 설치, 외부 모델·실계정, 한글 2024, 물리 입출력은 미실행이다.
