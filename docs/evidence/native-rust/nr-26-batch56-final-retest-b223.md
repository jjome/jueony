# 56차 최종 재시험 준비

55차 승인 기준 b223cf92fa115441069b32af46faae567b9b2312는 0ea09044d 이후 55차 결과 문서와 공용 체크리스트만 갱신한다. 483ae9b23의 준비 커밋 18개를 순서대로 다시 적용한 뒤 아래 네 건만 추가했다. 22개 적용 쌍의 stable patch ID가 모두 일치하며 수동 충돌 해소는 없었다. 483ae9b23 및 이전 진단 ref를 보존했다.

| 순서 | 원본 → 적용 | stable patch ID |
| --- | --- | --- |
| N006 제품·시험 | 58997444 → 01e79cc8f | 69c2ccfe2a7977d89f8a75c416994775bdcfc891 |
| N006 HWND 분리·종료 | 9f7b50a2 → 91c3840b3 | 35e55feca4b9c3f742084658fee413663a719865 |
| N032 제품·시험 | 36671ebb3 → 4f9a6e4a4 | 413f6d9071cfe8da5b1cbae503994a442075b6f5 |
| N032 stale notice | c14a6008 → b88e28eef | f64a2144c827d741b49dc9de2a9fdd1cfa7a0771 |

N006은 N010과 domain/services/editing.rs 및 래퍼 lib.rs를 공유한다. 캡션 검증·내보내기 추가와 날짜 변경 분기가 각각 유지된다. N006의 실제 편집은 window_selection_read.rs와 table_projection.rs에서 소유가 확인된 중첩 상단 평문 꼬리 범위로 제한하고 기존 거절을 유지한다. 55차 B079의 window.rs·캡션 시험 파일은 이번 네 건이 수정하지 않는다. N032의 활동 저장과 R10의 공급자 호출 전 동의 검사는 소스 파일이 분리된다. 활동 기록이 busy·취소·stale여도 완료된 편집 여부를 구분하고 후속 쓰기·재실행을 허용하지 않는 기존 경계를 유지한다. 55차 N016 viewport, R10 동의 및 N007 진단 선행분을 중복 적용하지 않았다. 55차 실패 원본은 독립 재시험 근거로 보존한다.

## 정확 표적

격리 앱 옵션 native-isolated-desktop-tests, 합성 WinHTTP는 model-loopback-tests도 켠다. 모든 필터는 --exact --test-threads=1 --nocapture를 사용한다.

- N006 window::window_selection_read::tests::native_n006_edits_positioned_caption_after_approval. G018 및 기존 위치·꼬리 20개 시료.
- N006 window::window_selection_read::tests::native_n006_edits_plain_hangul_top_caption_after_approval. 평문 상단 한글 HWP·HWPX 2개. 두 필터는 서로 다른 on_worker_desktop 자식과 폐기 프로필을 사용한다. 소유·취소·보호·늦은 승인·원본·재열기·Undo/Redo 및 HWND 종료 단언을 유지한다.
- N032 window::window_model_agent_test::window_agent_candidates_test::wire_test::native_agent_candidate_activity_save_dialog 및 window::window_model_agent_test::window_agent_candidates_test::wire_test::native_agent_candidate_record_busy_does_not_replay_applied_edit. 각각 --include-ignored. 별도 저장소 대조는 --test native_g086_activity_store의 g086_activity_restart_and_single_write.
- R10 앱 model_job::tests::r10_generation_rejects_foreign_consent_before_entering_provider_port 및 model_job::tests::generation_runs_off_the_window_thread_with_only_the_approved_prompt. 합성 포트로 동의 불일치에서 공급자 호출 없음과 정상 승인 입력을 분리한다.

기존 56차 표적·시료 환경은 nr-26-batch56-approved-0ea0.md 및 거기서 인용한 준비 문서를 따른다. Git diff --check, 적용 지문과 등록을 확인했다. Cargo·링크·Windows 실행은 검수 대기다.
