# NR-25 업무 CLI 누락 후 포터블 설치 재시도

기준 `deca2c3cd1c7616d444bedef3291340515f5f5d1`. 기존 `712b8287` 오프라인 키트 페이로드의 매니페스트 SHA-256은 `307e7f190e5b3961705bb2e17c8c0ba0bae457381ca097ed4f3ae7b6aa630918`이다. 기존 버전을 먼저 임시 설치하고, 버전 이름만 다르게 붙인 로컬 패키지 사본에서 매니페스트에 선언된 `jueony-workspace.exe`를 잠시 옮겼다.

설치가 `Package file inventory differs from the declared payload.`로 실패했고 새 버전 디렉터리와 스테이징 디렉터리는 생기지 않았다. 파일을 원래 경로로 옮긴 뒤 같은 매니페스트로 재시도했다. 새 설치의 매니페스트와 전체 페이로드 검증, 기존 버전 검증, 합성 HWP/HWPX CLI 검사, 인접 파일과 문서 해시 보존이 통과했다. 중단 스테이지, GUI, 사용자 프로필 및 레지스트리 검사는 실행하지 않았다.

```powershell
& ./scripts/test-native-editor-portable-install.ps1 -MissingWorkspaceCliRetry -PackageDirectory $kitPayload -ExpectedManifestSha256 307e7f190e5b3961705bb2e17c8c0ba0bae457381ca097ed4f3ae7b6aa630918 -HwpFixture apps/editor-native/tests/fixtures/win32-input-field.hwp -HwpxFixture apps/editor-native/tests/fixtures/win32-input-field.hwpx -ScratchDirectory $newScratch
```

로그 `build/nr25/retry-deca2c3c/run.log`. 종료 코드 0, 결과 PASS.
