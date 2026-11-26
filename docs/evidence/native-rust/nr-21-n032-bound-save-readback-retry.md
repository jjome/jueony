# NR-21 N032 게시 확인 실패 뒤 같은 파일 바인딩의 재시도

기준 6b263002b806ca61d03c2431e19c818ff71a5a29. 기존 Win32 공유 위반 대조에서 게시 자체는 끝났으나 재열기 확인이 실패해 이전 지문이 유지됐다. 같은 바인딩으로 저장을 다시 시도하면 기존 구현은 자신의 게시 파일을 외부 변경으로 분류했다. 일반 저장 UI는 이 오류를 “다른 프로그램에서 파일을 변경했습니다”로 표시하므로, 첫 저장의 확인 실패가 재시도에서 근거 없는 외부 변경으로 바뀌었다. 바이트 중복 쓰기가 발생하는 결함은 아니었다.

공용 파일 바인딩은 실제 게시 후 확인 실패를 기억한다. 그 바인딩에서 다시 저장하면 쓰기 준비 전에 동일한 UnverifiedDocumentCommit을 반환하며, 네이티브 어댑터의 기존 OutcomeUnknown 안내를 사용한다. 최초 파일 지문과 디스크를 그대로 지키며, 명시적으로 다시 연 새 바인딩은 검증된 현재 바이트를 기준으로 저장할 수 있다. 파일 신원·개정·업무 권한의 기존 검사 및 모델 승인 처리는 그대로 사용한다.

기존 이력 단언 `unverified_disk_commit_never_notifies_history`는 확인 실패 뒤 성공 기록을 만들지 않는다. `history_failure_after_disk_commit_returns_the_restored_session`은 디스크 복원 성공과 이력 실패를 분리한다. A001 초안의 `unverified-target-retry`는 같은 바이트가 이미 있는 새 경로를 외부 파일로 보존하며 재모델 호출·재승인을 막는다. `n032_regular_menu_reads_and_replans_without_document_edits`는 읽기 전송의 명시 재승인을 파일 게시와 별도로 검증한다. 이번 수정에서 이들 앱 표적은 다시 링크하지 않았다.

기존 오프라인 Windows GNU 캐시로 파일 저장 모듈만 링크했다. `build/n032-unverified-retry/run.ps1`에서 18건 통과. 정확 표적 `tests::post_publish_sharing_failure_requires_reopening_both_native_formats`는 합성 HWP/HWPX의 실제 Win32 32, 같은 바인딩 재시도 두 번의 쓰기 준비 무호출·이전 지문·게시 바이트 보존과 명시 재열기 후 저장을 확인한다. `run.log` SHA-256은 85595c91f984eec5b47ab359c2c57725cd849a494f606d8b7324dfe0f18eed54다. 실제 네트워크, GUI 및 대형 앱 링크는 실행하지 않았다.

## 38차 통합 대비

기준 ebe76ca90. 기존 일반 저장 수정은 별도 이식 커밋으로 보존하고, 38차가 추가한 쓰기 후 읽기 관찰 경로에서도 같은 검사를 적용했다. 보호 원본의 경우 정확한 개정 검사 다음, 암호 검증용 `read_bound` 이전에 저장 결과를 확인한다. 원본 쓰기 재시도는 OutcomeUnknown을 유지하며, 새 사본은 이전 바인딩의 원본 신원을 계속 검증한다. 같은 바이트로 바뀐 파일과 기존 읽기 경로는 종전처럼 거절된다.

소형 공용 파일 모듈 시험 18건 통과. `build/n032-unverified-retry/run.ps1` 및 `run.log`로 재현하며 로그 SHA-256은 fdd83c80029f313c8a6bcd96b740e583b7be94e688f01210c654b3421f128b7b이다. 일반 Jueony 저장 경로가 읽기 실패를 실제 공유 잠금으로 받도록 기존 쓰기 관찰 경계에 시험 전용 콜백을 연결했다. 아래 앱 필터는 준비했으며 앱 컴파일·링크와 실제 HWND 실행은 이 점검에서 하지 않았다.

- `n032_bound_save_retry_reports_unknown_in_native_hwnd` — 양형식 일반 저장과 실제 오류 모달 두 번, 더 늦은 직접 재시도, 안전한 새 사본·명시 재열기 후 저장.
- `protected_original_save_preserves_or_reports_uncertain_commit_in_both_formats` — 양형식 보호 원본에서 오래된 개정, 재인증 전 OutcomeUnknown, 기존 바인딩 새 사본 거절, 명시 재열기 뒤 안전한 보호 사본 및 기존 신원 검사.
