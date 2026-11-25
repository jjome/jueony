# 26b3b61d Windows 복구 모달과 강제 종료 검증

근거 기준 `5f4939e3a3ba7799660b5ce930d4cfe98646018d`, 제품 소스 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. `validation-26b3b61d/test.log` 980행이 가리키는 `package-27e4b1bc/target/x86_64-pc-windows-gnu/release/deps/jueony_editor_native-a818401e3ff8384b.exe`의 절대 경로와 SHA-256 `d240dbbb35abe4c02032686d3b26ad66962c273070f7e00b13eb149a87d0b76c`를 대조했다.

전용 작업트리의 `build/recovery-owned-26b3b61d-eb6e309b` 아래에 `modal`, `forced` 폐기 디렉터리를 만들었다. 각 실행의 작업 디렉터리와 `APPDATA`, `LOCALAPPDATA`, `USERPROFILE`, `TEMP`, `TMP`는 해당 디렉터리의 절대 경로였다. 상속된 `JUEONY_*` 환경 변수는 실행 셸에서 제거했다. 합성 초안은 하니스의 임시 디렉터리에 생성됐다.

두 테스트는 각각 `<검증 바이너리> --exact <전체 테스트 이름> --ignored --nocapture`로 실행했다.

| 전체 테스트 이름 | 종료 코드·경과 | 실제 범위 |
| --- | --- | --- |
| `recovery_manager::tests::modal_restores_exact_verified_format_and_keeps_unrelated_drafts` | 0 · 0.35초 | 실제 소유 모달에서 HWPX 본문을 복구했다. 유효 HWP·HWPX 양쪽 초안 바이트를 비교했다. 전체 취소와 잠금 중 폐기 실패가 손상 초안을 보존했고, 잠금 해제 뒤 승인 폐기가 완료됐다. |
| `window::recovery_process_test::forced_editor_exit_restores_both_native_formats` | 101 · 0.09초 | `CreateDesktopW`가 `0x80070005`(접근 거부)를 반환했다. 형식별 케이스 진입 및 자식 편집기 생성 전 중단됐다. 이 실행에서 HWP·HWPX 강제 종료 또는 재시작 복구는 검증되지 않았다. |

시간 초과나 외부 프로세스 정리는 없었다. 강제 종료 검증의 재개 조건은 private desktop을 만들 수 있는 격리 Windows 환경이다. 이번 실행에서는 OS·ACL을 변경하거나 일반 창으로 우회하지 않았다.

원시 근거는 위 출력 디렉터리의 `result.json`과 `{modal,forced}.{stdout,stderr}.log`다.
