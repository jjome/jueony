# 57차 조기 승인 기준 통합

56차 조기 승인 기준 39d34bcb82606fe74e2f976c97806d01657c66d2에서 b223cf92f..6e88f10d의 8건을 기존 순서로 재적용하고 N044 d9041b8e를 추가했다. 이전 6e88f10d ref를 보존했다.

| 원래 순서 | 재적용 | stable patch ID |
| --- | --- | --- |
| 2fea433f R10 | 16ffae87 | 39b6bc50c7a18b314648b9971cba503ee12bcbd3 |
| 78cc4a73 N043 | 05dfd67a | 4f31f1d452918d1b10217f0a1fee3a350e56bb5e |
| 52cfc9b0 준비 문서 | 8b694967 | 588c8ef06f3612a7f3073cf35766b6f6b6384aa7 |
| 3ab92471 N020 | 10368ae9 | 8e34eebf7f5400c8d6bf93816dacb815ed98f1dc |
| a56b0c37 N019 | c36065f0 | 0e6f39a4fd94caaa8cb5ae7806960726f88039c8 |
| 4e552741 stage2 문서 | 9a1f2b5d | 3470b8ec0f62ed96a20964be46d8ec4537a09665 |
| f6fd1896 N004 | 4c7a473c | d42a933de369d707d3999b4cb1853aa4523bf5da |
| 6e88f10d exact 문서 | 9aa7bb70 | 5bd8dfd650438d06138c23a63ebb2a92fc6140db |
| d9041b8e N044 | 828f7cc9 | 697e75a51eac648a5eccc9000c1f6ca10d8e913e |

R10만 model_job.rs 시험 삽입 위치에 충돌이 났다. 56차 foreign-consent 시험을 유지하고 새 wrong-selection 시험을 독립 등록했다. 기존 ID a3bf4418eaf8054996ca3da857a6a208ecfe7277는 시험 문맥 변경으로 위 지문으로 바뀌었다. spawn_with의 기존 consent.permits가 일반·참고 텍스트 포트 진입 앞에 있고, complete_text는 그 포트와 기존 읽기 제안의 응답 뒤에 있다. 읽기 제안의 탭·재계획 결속을 유지한다. 나머지 8개 stable patch ID는 일치한다.

N043과 N044의 앱 lib.rs 내보내기, N043·N020의 window_tabs_test.rs 모듈 등록을 보존했다. N019의 본문 미주 편집, N016 셀 미주 읽기와 G091 문자 입력은 window.rs에서 각각 독립 분기다. N044는 recovery_process_test.rs의 56차 HWP/HWPX 게시 후 재시작 등록과 함께 유지된다. 56차 G038 승인 소스 및 추가 결과 문서가 반영되면 window_body_style.rs·래퍼 objects.rs 및 기존 HWND exact 등록과 적용 대상 중복을 다시 대조한다.

## 정확 표적

기존 R10·N043은 nr-26-batch57-preflight-b223.md, N020·N019·N016 대조는 nr-26-batch57-stage2-52cf.md, N004 기본 bin 양형식은 nr-12-n004-distinct-direct-style-b223cf9.md의 exact를 사용한다. R10의 새 응답 모델 거절과 기존 호출 전 동의 거절을 별도 실행한다.

N044는 앱 bin native-isolated-desktop-tests에서 아래를 별도 폐기 프로세스로 --exact --test-threads=1 --nocapture 실행한다.

- window::recovery_process_test::n044_stale_discard_preserves_the_new_checkpoint_in_both_formats · HWP/HWPX 실제 확인 모달, 같은 ID 최신 개정 게시, 처음 폐기 차단·다시 승인한 폐기, 이웃·원본·활성 탭 보존.
- window::recovery_process_test::recovery_menu_discards_only_v3_target_with_unusable_companion · 기존 대상만 폐기 및 재시작.
- window::recovery_process_test::failed_discard_keeps_both_open_tabs_and_undo_history · 실패 뒤 두 탭과 Undo 보존.
- window::recovery_process_test::forced_editor_exit_restores_both_native_formats · 기존 종료·재시작 대조. 게시 후 읽기 실패의 n044_hwp_published_unverified_save_reopens_without_retry_after_crash 및 n044_published_unverified_save_reopens_without_retry_after_crash는 같은 모듈에서 --ignored를 붙여 각각 실행한다.

최신 후보 선택은 기존 recovery_prompt::tests::startup_prefers_latest_valid_draft_after_a_failed_update_and_restart의 등록 위치를 확인해 별도로 실행한다. Git diff --check, 정적 등록 및 패치 지문만 확인했다. Cargo·링크·실행은 검수 대기다.
