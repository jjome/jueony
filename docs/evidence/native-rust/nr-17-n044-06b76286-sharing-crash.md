# N044 06b76286 공유 잠금 후 강제 종료 복구 재검증

근거 기준 `d8e45f4ae5690757c0bc5a87b945c596ea61713e`. 제품 테스트 소스 `06b762865e8ad10122893fb82c29383e99b4e4a2`. 기존 격리 하니스 `jueony_editor_native-8c20d715f82e02ee.exe`의 SHA-256 `56aa8ee98cef1a03d1ce053bf2320e6e0ed2463ecff71dfa937f3cb2405889a5`를 대조했다. [기존 공유 잠금 시나리오](nr-17-n044-sharing-denial-crash.md)

소스에서 형식별 새 임시 경로와 프로필 마커, 자식의 프로필 검증 및 같은 테스트 EXE 재호출을 확인했다. 부모는 자신이 시작한 writer의 자식 핸들로만 강제 종료하며 다른 업무·복구·사본 재열기도 각각 테스트 소유 자식을 사용한다.

전용 작업트리 `build/n044-06b76286-sharing-crash/profile`의 절대 경로를 `TEMP`, `TMP`, `APPDATA`, `LOCALAPPDATA`, `USERPROFILE`로 지정했다. 실행 셸에서 상속된 `JUEONY_*` 값을 제거한 뒤 `JUEONY_N044_RECOVER_AFTER_SHARING_DENIAL=1`만 설정했다. `--list --exact window::recovery_process_test::forced_editor_exit_restores_both_native_formats`는 정확히 한 테스트를 반환했다. 같은 필터로 `--exact ... --ignored --test-threads=1 --nocapture`를 실행했다.

종료 코드 101. `CreateDesktopW`가 `0x80070005`를 반환했다. 형식별 합성 파일, 공유 핸들, 편집기 자식 생성 전 중단되어 이번 실행에서 공유 잠금 후 저장 실패·원본 보호·다른 업무 차단·복구 및 재열기는 두 형식 모두 미검증이다. 환경의 접근 경계를 유지했고 새 빌드나 우회 실행은 없었다.

원시 파일은 `build/n044-06b76286-sharing-crash`에 있다.

| 파일 | SHA-256 |
| --- | --- |
| `list.log` | `14f2c345d9104c9c5d5f96e0f3f8cfb3e59c21fb6c832590b9ae3ff1b870b5bf` |
| `run.stdout.log` | `2e680f22f950cdd81243613f3e3ed85302182a076a816c2456a947e5c26e31c3` |
| `run.stderr.log` | `3423bd3c211bddd1dc785ccc95f6fb6b385403e4aeaa77699cf851fa5ddb07a5` |
| `result.json` | `d0a6fa5e112f6f36304e80127dbd464b827f0eeb57f24c9dde121b24b23d4126` |
