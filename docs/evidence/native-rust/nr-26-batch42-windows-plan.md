# NR-26 42차 Windows 검수 준비

기준 `8f474c6f1`에 N005 `07f8c4ff4 1cf2011e2 5085358fb 89a3143c2 17e96a697`, G113 `dbd3ce484 26ecf0525 ce471b0bd d64d924d5 bbb98570a`, R04 `5eeec4273`, N037 `d2e0a2daa` 순서로 적용했다. 충돌 없이 고정한 준비 소스 `7e15bb66bdbabad037855b4b0870683d6ff4d260`, 트리 `4f645b05ed546284471d838904e41bdc094e6811`, 아카이브 SHA-256 `8821ceb1f7c13283c673290a6cd13dcb7891d2f34057d91d003b9f5c8d0f5de2`. 41차 최초·수정 검수 기록과 안정 G038 6개를 포함한 2488개 경로를 `build/nr26/batch42-preparation/preserved-before.json`에 넣었다. 공식 257용 래퍼 및 앱 잠금 파일과 메뉴 파일은 41차와 같다.

앱 실행기에는 양형식 5×5·4×4, HWP 높이와 텍스트 Y 정밀도 두 대조를 포함한 단일 등록 `hwp_subdivision_coordinate_comparison_rejects_visible_changes`, G113 신·기존 대표 메뉴, R04 수동·Agent 메뉴, G110 Ctrl+T 대조가 있다. 외부 R04 등록 후보는 `--test native_page_hide`의 `page_hide_is_bound_to_the_current_page_and_revision`이다. 기본 라이브러리 G113 v1/v2 및 `model_runtime::tests::same_name_word_reference_sends_only_the_approved_workspace_excerpt`의 기본 제외 해제, 공식 257 래퍼 G113 2건과 N005 2건을 준비했다. 링크 후 `--list`에서 검증한다.

실행기 PowerShell 구문 검사 및 `git diff --check` 통과. G113 교정과 실행 슬롯 신호 전까지 타입·링크·런타임은 미실행이다.

## 승인된 최종 실행

별도 ref `codex/jueony-nr26-batch42-final`에서 G113 교정 `70fe45fa0a53f422ec0c7221da52743c051ca95b`를 추가했다. 고정 소스 `e6c0b6beddcec17340fa9173bff176ff896474e4`, 트리 `fd0d11184b4339e658d00d25abcc856fedab9df4`, 아카이브 SHA-256 `02f5899a8844501595b674ff12b119a05da3c14ade36c6a51ab6ad6c3fa8b53c`.

`build/nr26/batch42-final/run-core-approved.ps1 -IsolatedSlotConfirmed`의 Windows GNU 공식 257 일반·격리 타입, 단일 앱 링크, 앱 드라이버가 모두 종료 0이었다. 앱 10/10건 통과. N005 HWP/HWPX 5×5·4×4 및 HWP 높이/글자 Y 좌표 ULP 대조, G113 신·기존 대표 글꼴, R04 수동·Agent 숨기기와 G110 Ctrl+T가 포함된다. 이어 동일 EXE 지문과 `--list`를 대조해 `preview::tests::g068_recovery_render_cannot_authorize_a_new_document_or_revision` 및 `agent_review::tests::g068_readable_recovery_bytes_do_not_verify_the_new_edit` 두 건을 새 링크 없이 각각 통과했다.

`run-file.ps1`은 R04 기본 `--test native_page_hide` 1/1, G113 기본 v1/v2 1/1, 공식 래퍼 4/4를 확인했다. G113 단일 슬롯 래퍼는 독립 무편집 두 열기의 재인코딩이 같음을 단언했고, 외부 시료 바이트와 같지는 않다고 출력했다. 같은 열린 대상의 거절·Undo 전후 상태 및 별도 외부 원본 바이트·메타데이터 비교가 모두 통과했다. HWP 신규 선언은 거절 대조다. N005 래퍼는 5~8축과 200위치 초과를 확인했다.

N037은 최초 기본 라이브러리에서 NOT_LISTED였다. `model_runtime/mod.rs:52`의 Windows 및 `model-loopback-tests` 조건을 확인하고 기존 로그를 보존했다. 래퍼 종료 후 동일 소스의 `run-n037.ps1`에서 `--lib --features model-loopback-tests`를 별도 빌드해 `model_runtime::tests::same_name_word_reference_sends_only_the_approved_workspace_excerpt`를 `--exact --include-ignored --test-threads=1 --nocapture`로 정확 1/1 통과했다. 다른 업무의 승인을 거절하고, localhost HTTP 요청에 사용자 질문과 승인된 `budget.docx` 첫 문단의 정확한 UTF-8 발췌만 포함되는지 확인했다. 비승인 발췌·다른 업무·자격증명 헤더·도구 필드 부재와 두 원본 바이트 보존이 시험 단언에 포함된다.

보존 지문 2509개는 앱, 파일·래퍼 및 N037 종료 뒤 각각 차이 0. 읽기 전용 시료 14개도 차이 0이다. 한글 2024, 실계정, 운영 설치와 물리 장치는 미실행이다.

| build/nr26/batch42-final 산출물 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | a44fe6e2dae3edd0e184e1d42debf453a911d652cfcac93b99e7036ec59cb25e |
| app-results.json | b734e6af5abfa4135de09f089d47f37db1f497c81e39a35de54f43d0f0abf15b |
| optional-default-lib.exe | 67cd95e666e9f398faf1f99ba8f2d8406fea287d88fa54d405602267a643db5d |
| optional-page-hide.exe | 658486f6bb1beac60f69b463951a3b644571a843d93193342c634107dce0ad4a |
| optional-wrapper.exe | f1587370012acc5ed58b8d63149e87feaf3d661647b9fa0a33329f9560c5196f |
| g113_single_hwpx_slot_transfer_is_checkpointed_and_hwp_is_rejected.log | 606d90f20fbcd04976f0f39046ff2419a91caf86b467f3e2c879b7e38fd035ad |
| optional-n037-loopback.exe | d2dbeea7e19d672df253472f732aaabfeea1ae869ea5e05f08a9c267fc54086e |
| n037-same_name_word_reference_sends_only_the_approved_workspace_excerpt.log | da6d293a53167f21bf6af998d09312bdc154ac379a06ee4203d36017f7823d50 |
