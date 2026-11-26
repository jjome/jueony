# NR-26 42차 Windows 검수 준비

기준 `8f474c6f1`에 N005 `07f8c4ff4 1cf2011e2 5085358fb 89a3143c2 17e96a697`, G113 `dbd3ce484 26ecf0525 ce471b0bd d64d924d5 bbb98570a`, R04 `5eeec4273`, N037 `d2e0a2daa` 순서로 적용했다. 충돌 없이 고정한 준비 소스 `7e15bb66bdbabad037855b4b0870683d6ff4d260`, 트리 `4f645b05ed546284471d838904e41bdc094e6811`, 아카이브 SHA-256 `8821ceb1f7c13283c673290a6cd13dcb7891d2f34057d91d003b9f5c8d0f5de2`. 41차 최초·수정 검수 기록과 안정 G038 6개를 포함한 2488개 경로를 `build/nr26/batch42-preparation/preserved-before.json`에 넣었다. 공식 257용 래퍼 및 앱 잠금 파일과 메뉴 파일은 41차와 같다.

앱 실행기에는 양형식 5×5·4×4, HWP 높이와 텍스트 Y 정밀도 두 대조를 포함한 단일 등록 `hwp_subdivision_coordinate_comparison_rejects_visible_changes`, G113 신·기존 대표 메뉴, R04 수동·Agent 메뉴, G110 Ctrl+T 대조가 있다. 외부 R04 등록 후보는 `--test native_page_hide`의 `page_hide_is_bound_to_the_current_page_and_revision`이다. 기본 라이브러리 G113 v1/v2 및 `model_runtime::tests::same_name_word_reference_sends_only_the_approved_workspace_excerpt`의 기본 제외 해제, 공식 257 래퍼 G113 2건과 N005 2건을 준비했다. 링크 후 `--list`에서 검증한다.

실행기 PowerShell 구문 검사 및 `git diff --check` 통과. G113 교정과 실행 슬롯 신호 전까지 타입·링크·런타임은 미실행이다.
