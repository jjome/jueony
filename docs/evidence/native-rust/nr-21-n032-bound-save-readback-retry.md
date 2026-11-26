# NR-21 N032 게시 확인 실패 뒤 같은 파일 바인딩의 재시도

기준 6b263002b806ca61d03c2431e19c818ff71a5a29. 기존 Win32 공유 위반 대조에서 게시 자체는 끝났으나 재열기 확인이 실패해 이전 지문이 유지됐다. 같은 바인딩으로 저장을 다시 시도하면 기존 구현은 자신의 게시 파일을 외부 변경으로 분류했다. 일반 저장 UI는 이 오류를 “다른 프로그램에서 파일을 변경했습니다”로 표시하므로, 첫 저장의 확인 실패가 재시도에서 근거 없는 외부 변경으로 바뀌었다. 바이트 중복 쓰기가 발생하는 결함은 아니었다.

공용 파일 바인딩은 실제 게시 후 확인 실패를 기억한다. 그 바인딩에서 다시 저장하면 쓰기 준비 전에 동일한 UnverifiedDocumentCommit을 반환하며, 네이티브 어댑터의 기존 OutcomeUnknown 안내를 사용한다. 최초 파일 지문과 디스크를 그대로 지키며, 명시적으로 다시 연 새 바인딩은 검증된 현재 바이트를 기준으로 저장할 수 있다. 파일 신원·개정·업무 권한의 기존 검사 및 모델 승인 처리는 그대로 사용한다.

기존 이력 단언 `unverified_disk_commit_never_notifies_history`는 확인 실패 뒤 성공 기록을 만들지 않는다. `history_failure_after_disk_commit_returns_the_restored_session`은 디스크 복원 성공과 이력 실패를 분리한다. A001 초안의 `unverified-target-retry`는 같은 바이트가 이미 있는 새 경로를 외부 파일로 보존하며 재모델 호출·재승인을 막는다. `n032_regular_menu_reads_and_replans_without_document_edits`는 읽기 전송의 명시 재승인을 파일 게시와 별도로 검증한다. 이번 수정에서 이들 앱 표적은 다시 링크하지 않았다.

기존 오프라인 Windows GNU 캐시로 파일 저장 모듈만 링크했다. `build/n032-unverified-retry/run.ps1`에서 18건 통과. 정확 표적 `tests::post_publish_sharing_failure_requires_reopening_both_native_formats`는 합성 HWP/HWPX의 실제 Win32 32, 같은 바인딩 재시도 두 번의 쓰기 준비 무호출·이전 지문·게시 바이트 보존과 명시 재열기 후 저장을 확인한다. `run.log` SHA-256은 85595c91f984eec5b47ab359c2c57725cd849a494f606d8b7324dfe0f18eed54다. 실제 네트워크, GUI 및 대형 앱 링크는 실행하지 않았다.
