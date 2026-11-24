# NR-21 G086 본문 후보의 로컬 검토와 단일 적용

기준 `ed408191e9856f8cebb44af3d5c635f0199f882c`. 내부 Win32 진입점은 한 본문 선택에 대해 합성 교체 후보 두 개 또는 세 개를 받는다. 후보마다 기존 승인 포트와 별도 라운드 ID를 만든다. 동일 편집기, 문서 버전, 본문 위치와 슬롯 0은 첫 후보 창을 열기 전에 고정한다. 순서대로 후보를 검토한 뒤 번호를 지정하고, 선택한 후보에 대해 기존 적용 확인을 별도로 승인해야 한다.

검토 취소와 최종 적용 거절은 별개의 동작이다. 후보를 둘러보는 동안 적용 메시지를 만들지 않는다. 최종 선택에서 문서·범위를 다시 대조하며, 확정 후 상태가 바뀌어도 기존 적용 큐가 거절한다. 선택된 한 후보만 동일 형식 사본 저장·재열기 검사와 한 단계 Undo 경로를 거친다. 제품 메뉴·모델 호출·전송 정책은 변경하지 않았다.

## 재현

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`의 캐시로 격리 테스트 바이너리 `build/rhwp-wrap/n045-app/g086-tests.exe`를 빌드한다. 테스트는 비활성 데스크톱, 임시 HWP/HWPX와 격리 프로필을 사용한다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/g086-target'
foreach ($filter in @('native_agent_local_candidate_review', 'native_agent_review_queue_integration')) {
    cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

## 결과

`native_agent_local_candidate_review`는 HWP와 HWPX 각각 5개 경우를 통과했다. 편집 확인에 도달하기 전 취소, 최종 적용 거절, 승인 직후 사용자 편집으로 오래된 적용 거절, 두 후보와 세 후보 중 두 번째 후보 적용을 검증했다. 성공 시 적용 메시지를 재전달해도 변경은 한 번만 일어났으며, 동일 형식 저장 사본을 다시 열고 Undo 한 단계로 원문을 복원했다. 디스크 원본은 보존됐다.

기존 `native_agent_review_queue_integration`은 공유 데스크톱에서 첫 실행은 Close, 재실행은 Stale에서 모달 동작 전달 단언에 실패했다. 후보에서 바뀐 앱 소스 네 파일만 기준 `ed408191`으로 복원해 같은 캐시와 동일 하니스로 별도 바이너리를 링크했다. 동일한 프로필·권한과 `--ignored native_agent_review_queue_integration --nocapture --test-threads=1` 인수로 실행한 기준에서도 Close 동작 전달이 실패했다. 기준에서 Stale까지 도달하지 않았다. 이 결과로 Close 실패가 후보 없이도 발생하는 것을 확인했다. 개별 Windows 메시지의 정확한 원인은 계측하지 않았다.

후속 하니스는 각 형식과 시나리오를 독립 자식 프로세스 및 비활성 데스크톱에서 실행한다. 기존 시나리오와 단언을 유지하고 모달 메시지 큐 및 창 수명 공유를 제거했다. 제품 코드에 후속 변경은 없다.

`g086-isolated-tests.exe`에서 위 두 필터를 같은 프로필과 권한으로 실행했다. G086의 10개 사례가 다시 통과했고, 기존 승인 큐는 HWP·HWPX의 Close와 Stale을 포함해 총 16개 자식 프로세스에서 모두 통과했다.

| `build/rhwp-wrap/n045-app`의 로그 | SHA-256 |
| --- | --- |
| `g086-app.log` | `19d4e053aaa6106bce3a5ad7ed9184d041adb14c831c5039f287fc55e5596604` |
| `g086-queue.log` | `41e9fc1b8bb02c35eeacdc32cf8dc42b36d68839988012e7e4fef7f729f6c477` |
| `g086-queue-retry.log` | `d598d5caf32eab629ebc8357de448093f3bea2c1c1dc426563c79265eadff3d5` |
| `g086-baseline-exact.log` | `c750bfa515afc612c4baad292677edfcee6042126821f07363029df0e9520f0b` |
| `g086-baseline-exact-stderr.log` | `b0afdbc67e2e5f4e81bad27ed77dc87f85f6706968d3f5577d635282ddab1a3f` |
| `g086-isolated-app.log` | `f8de71323e023f56f0d95d7af71fc6e2509cda265e078a14877f271c7e45e083` |
| `g086-isolated-queue.log` | `15dad058496ff77c0f57714564a5cfe71e74a8fc1a479c3c8c49710c9fe13a08` |
