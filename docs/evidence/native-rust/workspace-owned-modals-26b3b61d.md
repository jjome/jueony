# 26b3b61d Windows 업무 가져오기 및 자료 연결 해제

근거 기준은 `e84c270b13d8f8a50e7ba3ed0b76e52511447b60`, 검증 제품은 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`이다. `validation-26b3b61d/test.log` 980행의 기존 Windows 테스트 바이너리 `jueony_editor_native-a818401e3ff8384b.exe`를 사용했다. 바이너리 SHA-256은 `d240dbbb35abe4c02032686d3b26ad66962c273070f7e00b13eb149a87d0b76c`이다.

각 테스트를 `<바이너리> --exact <전체 테스트 이름> --ignored --nocapture`로 별도 실행했다. 작업 디렉터리와 `APPDATA`, `LOCALAPPDATA`, `USERPROFILE`, `TEMP`, `TMP`는 각각 `build/workspace-owned-26b3b61d/import` 또는 `detach`의 절대 경로였다. 하니스가 만든 소유 창과 임시 합성 업무를 사용했다.

| 테스트 | 결과 |
| --- | --- |
| `workspace_dialog::tests::legacy_import_native_preview_cancel_approve_and_conflict` | 종료 0, 0.22초. 취소 시 대상이 생성되지 않았고 승인 후 두 업무를 재열었다. 재승인 충돌은 기존 대상과 입력 JSON 바이트를 보존했다. 업무 간 스레드 및 별도 빈 저장소의 격리도 확인했다. |
| `workspace_dialog::tests::native_detach_confirmation_defaults_to_cancel` | 종료 0, 0.12초. 실제 모달의 기본 버튼은 취소였고 연결 해제 동의가 반환되지 않았다. |

시간 초과나 프로세스 강제 정리는 없었다. 제품 재빌드, 일반 창 우회, OS·권한 변경 또는 기존 사용자 업무 접근 없이 검증했다. 원시 로그는 `build/workspace-owned-26b3b61d`의 `result.json` 및 `{import,detach}.{stdout,stderr}.log`에 있다.
