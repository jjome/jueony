# 54차 복구 시험 정적 준비

기준 `090df56e630977f18029c270f4ef3c686f7ea15a` 위에 G035 `2d6f9745` → `acbd0d248`, N044 `8368c9cb` → `17a0bea71` 순서로 적용했다. `recovery_process_test.rs`의 부모 데스크톱 헬퍼에서만 충돌했다. 하나의 기존 헬퍼에 일반·혼합 초안·게시 미확인 역할 이름을 주고 세 진입을 유지했다. 문서·업무·자식 역할의 단언은 유지했다.

정규 TEMP 직하의 폐기 경로·접두어·시료 마커 확인, 개인 데스크톱, 역할별 자식, 부모가 직접 시작한 자식 핸들만 종료하는 경계를 대조했다. G035는 같은 이름의 HWP/HWPX 초안을 원래 업무에서 복구하고 타 업무의 노출을 검사한다. N044는 **HWPX 한 건**의 파일 게시 뒤 읽기 확인 실패, 반복 게시 차단 및 재시작 후 명시 재열기를 검사한다.

격리 앱 `native-isolated-desktop-tests`에서 다음을 각각 `--exact --ignored --nocapture --test-threads=1`로 실행한다.

- `window::recovery_process_test::g035_mixed_drafts_reopen_in_the_owner_workspace`
- `window::recovery_process_test::n044_published_unverified_save_reopens_without_retry_after_crash`
- 기존 대조 `window::recovery_process_test::forced_editor_exit_restores_both_native_formats`

53차 임시 ref `a644d1b5`의 공통 조상 이후 변경 목록과 이번 변경 파일은 겹치지 않는다. 53차 제품은 이 준비에 포함하지 않았다. `git diff --check` 및 소스 등록만 확인했다. Cargo, 링크와 실행은 하지 않았다.
