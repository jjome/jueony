# 57차 독립 정적 준비

기준 b223cf92fa115441069b32af46faae567b9b2312. R10 302ffdf7 → 2fea433f5, 이어서 N043 b895de9e → 78cc4a73f를 적용했다. 충돌 없이 적용되었으며 두 stable patch ID는 각각 a3bf4418eaf8054996ca3da857a6a208ecfe7277, 4f31f1d452918d1b10217f0a1fee3a350e56bb5e로 원본과 일치한다. 56차 bcbc335b는 별도 보존했다.

## 정확 표적

앱 bin jueony-editor-native에서 각 이름을 --exact --test-threads=1 --nocapture로 실행한다.

- model_job::tests::r10_text_completion_rejects_a_different_provider_selection
- model_job::tests::generation_runs_off_the_window_thread_with_only_the_approved_prompt
- model_job::tests::read_suggestion_uses_the_typed_port_and_retains_the_tab_guard
- window::window_tabs_test::window_protected_open_test::n043_bound_save_rejects_same_bytes_at_final_source_probe
- window::window_tabs_test::window_protected_open_test::n043_save_as_rejects_same_bytes_when_published_target_identity_changes

R10은 메모리 포트만 사용한다. N043은 native-isolated-desktop-tests를 켜고 각 exact를 별도 폐기 프로세스로 실행한다. 새 양형식 시험은 스테이징 이후 최종 원본 검사 직전에 파일 신원을 교체한다. 게시 없이 외부 변경 오류, 두 파일의 기존 바이트와 편집 탭의 dirty 상태, 스테이징 정리를 검사한다. 기존 대조군은 Save As 게시 이후의 신원 교체다. 파일 바인딩의 신규 관찰자는 격리 Windows 기능에서만 노출되며 정규 저장에서는 같은 최종 검사에 빈 콜백을 전달한다.

## 56차 승인 후 재대조

b223cf92f..bcbc335b와 57차의 공통 파일은 model_job.rs와 앱 lib.rs다. R10 워커에서 56차의 공급자 진입 전 동의 검사와 57차의 완료 공급자/모델 일치 검사를 각각 확인한다. 56차 공급자 호출 전 거절 exact model_job::tests::r10_generation_rejects_foreign_consent_before_entering_provider_port도 함께 대조한다. 정상 완료, 읽기 제안의 탭·재계획 결속, 각 음성 시험을 유지한다.

앱 lib.rs의 56차 선언과 N043 격리 함수 내보내기를 함께 보존한다. 실제 HWND 등록 window.rs → window_tabs_test.rs → window_protected_open_test.rs와 최종 probe 관찰자 및 N044 readback 관찰자의 별도 수명을 승인 소스에서 다시 확인한다. 이번 diff에는 기존 HWND 등록 파일 window.rs 및 window_tabs_test.rs 수정이 없다.

Git diff --check, 패치 지문 및 소스 등록을 확인했다. Cargo·링크·실행은 검수 대기다.
