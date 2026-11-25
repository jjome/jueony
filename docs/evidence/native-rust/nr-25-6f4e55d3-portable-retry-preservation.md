# NR-25 중단된 포터블 설치의 재시도 보존

기준 `6f4e55d3721329c483edc9b761da963f3e3509a3`. 기존 N045 합성 정책 설치·사전 검사와 손상 정책 실행 거절, 동일 버전 덮어쓰기 거절 근거를 검토했다. 이번 변경은 기존 중단/재시도 검수에 보존 단언만 추가한다.

게시 직전에 검수 전용 설치 프로세스를 종료한다. 검증된 중단 스테이지에 패키지 외 합성 바이너리를 하나 추가하고 모든 파일의 경로와 SHA-256을 저장한다. 새 설치는 별도 스테이지에서 완성되어야 하며, 이전 스테이지는 같은 위치와 파일 해시를 유지하고 새 잔여 스테이지는 없어야 한다.

```powershell
& ./scripts/test-native-editor-portable-install.ps1 -PackageDirectory $oldKitPayload -ExpectedManifestSha256 4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00 -HwpFixture apps/editor-native/tests/fixtures/win32-input-field.hwp -HwpxFixture apps/editor-native/tests/fixtures/win32-input-field.hwpx -ScratchDirectory $newScratch
```

기존 26b3b61d 오프라인 키트를 재사용했다. 결과 `PASS`, `InterruptedStagePreservation=PASS`. 기존·새 설치의 CLI는 두 합성 형식을 검사했고, 기존 설치·인접 파일·합성 문서 보존과 입력·출력 정션 거절도 통과했다. 로그 `build/nr25/retry-6f4e55d3/run.log`. GUI·프로필 및 기관 정책 재실행은 이번 표적에서 수행하지 않았다.
