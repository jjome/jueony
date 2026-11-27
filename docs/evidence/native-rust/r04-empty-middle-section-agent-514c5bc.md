# R04 빈 중간 구역 삭제 Agent

기준 `514c5bc525c00d6256502c7702ee3720d0f16bb8`, 선행 시험 `959ecba8bd0f816e22f344ba0571d37ad3175021`. 메뉴 1864는 기존 래퍼가 삭제를 허용하고 뒤에 구역이 남는 빈 중간 구역만 준비한다. 인접 구역 합치기와 같은 전송·확인·예약 적용을 쓰되 고유 도구와 고정 프롬프트를 사용한다. 구역 번호·본문·파일 식별자는 모델에 전달하지 않는다.

본문 캐럿과 비표 선택, 쪽, 탭, 리비전, 파일 세대 및 읽기 전용 상태를 검사한다. 전송 전과 응답 수신 및 예약 적용 시 기존 업무·보호·TSF 스냅샷을 다시 확인한다. 같은 형식의 편집 사본 저장·재열기에서 전체 페이지가 일치해야 승인할 수 있다. 수동 빈 구역 삭제와 기존 합치기의 제품 범위는 유지한다.

일반 앱 바이너리 정확 필터는 `agent_review::agent_empty_section_test::r04_empty_section_bound_strict_preflight_both_formats`. 실제 합성 HWND는 `window::window_model_agent_test::section_merge_wire::native_openai_r04_remove_empty_middle_section`이며 `model-loopback-tests,native-isolated-desktop-tests`를 사용한다. 전송·편집 각각의 취소, 스키마 주입, 오래된 탭과 동일 바이트의 다른 FileId, 양형식 새 사본 재열기·단일 Undo·원본 보존을 단언한다. 같은 모듈의 `native_openai_a026_section_merge`와 기존 수동 `window::window_remove_empty_section::tests::native_empty_section_menu_cancels_approves_and_reopens_both_formats`를 대조한다.

공유 충돌 가능 파일은 `document_menu.rs`, `window.rs`, `model_job.rs`, `model_session.rs`, `preview.rs`, `model_runtime/openai_bookmark.rs`다. 기존 합치기 리뷰 타입을 재사용해 공용 승인 컨트롤러에 새 분기를 추가하지 않았다. 이 후보의 실제 컴파일·링크·HWND는 #17 검수 대기다.
