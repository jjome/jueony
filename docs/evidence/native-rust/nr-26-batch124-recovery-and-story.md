# NR-26 124차 복구 소유와 머리말·꼬리말 검토

앱 기준 `2e4c9f8ab180af5958821bd099903764c5ae7854`에서 후보를 두 사본으로 나눠 빌드했다. R12는 정규 259 엔진 `41f7050456583572`, A021은 같은 엔진의 폐기 사본에 검토 저장기 패치 `9f3ce2b82629bd6d89664f5f0f507f8360fec38f16c070f1638b73bd00c6258d`를 적용했다. Windows GNU 잠금·오프라인 빌드 뒤 봉인한 실행 파일로 실제 표적 11건을 실행했다. 9건 통과, 2건 실패다.

## R12 복구 소유권 5/6

| 표적 | 결과 |
| --- | --- |
| `r12_second_process_cannot_restore_an_owned_startup_draft` | 통과. HWP·HWPX 각각 같은 초안 ID와 바이트 지문의 두 실제 프로세스에서, 첫 프로세스의 저장 실패와 복구 탭 보류 후에도 두 번째 프로세스는 복구 대화상자를 열지 않았다. |
| `r12_cancelling_startup_recovery_allows_a_fresh_process_to_restore` | 통과. 첫 선택을 취소하면 독립 프로세스에서 다시 복구할 수 있었다. |
| `r12_normal_process_exit_allows_startup_recovery_retry` | 통과. 정상 종료 뒤 새 프로세스의 복구가 가능했다. |
| `startup_skips_an_owned_draft_without_blocking_another_draft` | 통과. 이미 점유 중인 초안을 건너뛰고 독립 초안을 열었다. |
| `native_discard_leaves_claimed_recovery_draft_untouched` | 통과. 점유 중인 초안을 삭제하지 않았다. |
| `forced_editor_exit_restores_both_native_formats` | 실패 101. HWP 복구와 사본 저장·별도 재열기 이후 `recovery_process_test.rs:1015`의 원래 체크포인트 목록·바이트 동등 검사에서 새 빈 `.restore-*.lock` 파일이 발견됐다. 비교한 기존 스냅샷 바이트는 동일했다. 이 실행은 HWPX 대조에 도달하지 못했다. |

기존 실패를 유지한 채 파일 수명을 교정한 사본에서 여섯 표적 모두 다시 실행한다. [양형식 중복 복구 재현](nr-17-r12-startup-recovery-claim.md)

## A021 검토 사본과 A022 대조 4/5

| 표적 | 결과 |
| --- | --- |
| `a021_scoped_review_copy_preserves_bound_file_and_rejects_stale_or_outside_scope` | 통과. 저장·재열기와 원본 지문, 범위 밖 입력, 같은 바이트의 다른 파일 교체 거절을 검사했다. |
| `native_openai_a021_creates_empty_header_or_footer_both_formats` | 실패 101. 첫 HWP 머리말 취소 상황에서 승인 창에 도달하기 전 `chat_model_win32_test.rs:182`의 선택 모델이 `None`이었다. 합성 모델 수락 과정에서 중단됐으며 적용·Undo와 HWPX는 이 표적에서 미검증이다. |
| `native_openai_a022_deletes_only_direct_header_or_footer_both_formats` | 통과. |
| `a022_regular_ai_menu_deletes_only_the_confirmed_direct_story` | 통과. |
| `win32_menu_ids_match_only_genuine_menu_commands` | 통과. |

첫 HWP의 모델 선택 실패를 별도 진단한다. 원본 writer 검증은 [123차 저장·재열기](nr-26-batch123-a021-first-body.md)에 있다.

## 실행 지문

| 사본 | 봉인 EXE SHA-256 | `actual/results.json` SHA-256 |
| --- | --- | --- |
| R12 | `dcece622e2f98c07201eb20b3c5adf295dc8b916da0c4f878c686923f6aa3923` | `bfb9c678be59e403272d6edb036109d10b2a14665d3f0f7bae46277d0fc8f797` |
| A021 | `99ea643340b3e779ed3d311330297e212def7a8a09eccf535677acaaa91b51e` | `4c90615c87d8f196a6a3146e42e90d256b4488a0cd1466ee930002c0bad828d3` |

원시 기록은 격리 작업 트리 `build/nr26/batch124-runtime/{r12,a021}/actual`에 있다. A021 봉인 소스의 커밋은 `8fe6b2256f4075d834e1095b26395d1dfdd3791c`, 트리는 `5b73cd9e9f82d06e05e07fd7c01b1c5bf1f18549`다. 시험에는 폐기 프로필·문서와 합성 로컬 서버를 사용했다.
