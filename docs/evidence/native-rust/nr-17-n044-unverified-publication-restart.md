# NR-17 N044 게시 후 확인 불가와 재시작

기준 `090df56e630977f18029c270f4ef3c686f7ea15a`. 기존 개인 데스크톱과 합성 프로필 확인을 재사용하는 HWPX 한 건이다. 테스트는 정규 편집 HWND와 파일 세션으로 저장하고, 기존 게시 후 seam에서 합성 원본에 Windows 쓰기 핸들을 열어 읽기 확인을 막는다. 파일 교체가 일어난 뒤 `OutcomeUnknown`과 dirty 개정이 유지되어야 한다. 같은 바인딩에서 후속 저장을 요구해도 두 번째 게시 seam에 도달하지 않아야 한다.

부모는 자신이 띄운 작성 자식만 강제 종료한다. 다른 업무의 새 HWND에 초안이 노출되지 않고, 원래 업무의 시작 복구 안내에서는 나중에 보기를 선택한 뒤 합성 원본을 명시적으로 연다. 재열린 원본의 형식·새 편집 내용·clean 상태, 별도 빈 탭, 기존 복구본의 ID·내용·디스크 바이트, 원본의 게시 후 지문을 확인하도록 구성했다.

실행은 `native-isolated-desktop-tests` 기능을 포함한 Windows 앱 테스트 실행기에 `--exact window::recovery_process_test::n044_published_unverified_save_reopens_without_retry_after_crash --ignored --nocapture --test-threads=1`을 전달한다. 개인 데스크톱 생성 권한과 절대 경로의 폐기 TEMP가 필요하다. 여기서는 `git diff --check`만 실행했다. 새 타입 검사·링크·HWND 실행, 정규 저장 오류창, HWP, 운영 환경은 이번 근거에 포함되지 않는다.

## HWP 별도 정확 표적

54차 HWPX 통과가 반영된 `6916600a2f53d75587d704079161a6152ed5ed46` 기준. HWPX 정확 표적과 별개로 `--exact window::recovery_process_test::n044_hwp_published_unverified_save_reopens_without_retry_after_crash --ignored --nocapture --test-threads=1`을 등록했다. 생산 검증 조건을 변경하지 않고 기존 정상 HWP 저장·재시작에서 사용하는 `write_fixture`를 재사용한다. HWP 원본과 게시 파일의 CFB 서명, 독립 프로세스의 명시 재열기 내용·형식, 복구 스냅샷과 게시 파일의 바이트 보존을 확인한다. 원래 원본·게시본·복구 스냅샷 SHA-256을 각각 출력한다.

기존 seam으로 실제 게시 후 쓰기 핸들을 열고, 확인 실패 뒤 같은 연결에서 두 번째 게시 시도는 시험이 즉시 실패한다. 다른 업무와 별도 탭에서 초안이 자동으로 열리지 않는지도 동일 하니스로 확인한다. HWP는 소스와 diff 검사까지 수행했다. 새 링크 없이 검수할 기존 실행기에는 새 정확 표적이 없으므로 실제 HWP 결과는 후속 통합 실행에 남는다.
