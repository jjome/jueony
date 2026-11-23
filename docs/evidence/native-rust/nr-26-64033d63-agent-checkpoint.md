# NR-26 64033d63 채팅 모델과 Agent 승인

작업 17 · R15 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

기준 커밋은 `64033d632d10a478f51bf5d4ce926368a7a78d9e`다. Git 아카이브의 커밋 ID를 확인했다. 아카이브 SHA-256은 `7c9bb24458427dc16669e70a35f2c35132b46140432b8aa851f0b3d1675995c1`이다. 앱·래퍼 잠금 파일, 엔진 준비 스크립트와 253개 패치가 기존 검증 캐시와 일치했다. [고정 엔진 및 아카이브 절차](nr-26-ae5f0b50-checkpoint.md)

## 채팅별 모델과 Agent 계약

`build/task17/64033d63/exact/editor-lib-tests.exe chat_model --test-threads=1`은 5건 통과했다. 활성 채팅, 공급자와 모델 선택의 스코프, 다른 프로세스에서 설정을 기록한 뒤 오래된 승인 거절, 손상된 설정 거절을 확인했다.

`build/task17/64033d63/exact/editor-app-tests.exe agent_review::tests --test-threads=1`은 12건 통과했다. 승인 전 편집 금지, 취소, 오래된 문서·버전·범위 거절, 승인 재사용 거절, 보호 대상 실패 시 롤백, HWP·HWPX의 단일 Undo를 확인했다.

## 격리 Win32 실행

이 절의 명령은 당시 커밋 `e4217511`의 실행기를 기준으로 한다. 이후 각 형식·시나리오를 독립 자식 프로세스로 실행해 11건의 동작과 종료 코드 0을 확인했다. [자식 프로세스 재검수](nr-26-caret-agent-find-recheck.md#격리-agent--64033d63)

아카이브의 앱 테스트에만 다음 변경을 적용한 임시 소스를 만든다. 각 테스트 스레드는 `CreateDesktopW`로 만든 별도 데스크톱에 `SetThreadDesktop`으로 연결한 뒤 창을 생성한다. 두 형식으로 같은 도구 검수 시나리오를 돌리고, 시나리오마다 원본 파일의 전체 바이트를 재확인한다. 창 종료로 큐에 남은 `WM_QUIT`은 다음 시나리오를 시작하기 전에 제거한다. 합성 공급자 포트와 임시 검수 프로필을 사용한다.

```powershell
$root = 'build/task17/64033d63'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" -IsolatedDesktopTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/overlay-cleanup"
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/overlay-cleanup" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/overlay-cleanup-build" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests
$gui = (Resolve-Path "$root/overlay-cleanup-build").ProviderPath
$env:TEMP = "$gui/tmp"
$env:TMP = $env:TEMP
& "$gui/editor-app-tests.exe" native_model_agent_menu_integration --ignored --nocapture --test-threads=1
& "$gui/editor-app-tests.exe" native_agent_review_queue_integration --ignored --nocapture --test-threads=1
```

`native_model_agent_menu_integration`은 통과했다. 두 채팅에 합성 Claude·Gemini 모델을 지정하고 다시 전환했다. 검토 도중 모델 설정 버전이 바뀌자 오래된 승인으로 공급자를 호출하지 않았다. 메뉴를 통해 합성 응답을 받아 도구 검토를 취소하거나 승인했으며, 승인으로 적용된 편집은 Undo로 복원됐다.

`native_agent_review_queue_integration`은 HWP·HWPX 각각 Escape, 닫기, 오래된 문서 버전, 승인·Undo, 소유 창 닫기의 모든 동작 및 원본 바이트 검사를 끝냈다. Windows가 테스트 데스크톱의 최종 `CloseDesktop` 호출에 `ERROR_BUSY`(0x800700AA)를 반환해 테스트 프로세스는 101로 종료됐다. 스레드를 원래 데스크톱으로 복귀시키고 데스크톱을 생성한 스레드에서 약 1초 동안 정리를 재시도했을 때도 같은 결과였다. 이 테스트의 종합 상태는 부분 검증이다.

| `build/task17/64033d63` 아래 로그 | SHA-256 |
| --- | --- |
| `exact/chat-model.log` | `34397b8804b0b30b64556cf71b1dddbf43396897a41999422bcd4ae9f6b30542` |
| `exact/agent-review.log` | `4f1f5ab693005e2572bd3570a3f9f25135603e35542a008fac836c398270ac66` |
| `overlay-cleanup-build/native_model_agent_menu_integration.log` | `9d2405429596957e1514f230cb5da88e18edb26d40a6a73cdaf5e9c2a97d722e` |
| `overlay-cleanup-build/native_agent_review_queue_integration.log` | `063f9a2a1412e59f2e6eff381fd0f2d90eeaae6aa9cc417c5c96f08dae4ee304` |
| `exact/emoji-regression.log` | `b030ea0986ce24d90a31c0767b8e63b1a60e7262968494303068d0d9bd4b2f91` |

## 중첩 셀 이모지 엄격 회귀

`nested_cell_snapshot.rs`의 `--require-end-caret`는 두 형식의 검사와 원본 보존을 끝까지 실행한 뒤, 문단 끝 이모지 뒤 캐럿의 화면 좌표가 없으면 실패한다. `64033d63`에서 HWP와 HWPX 모두 주소는 복원됐고 화면 좌표는 반환되지 않았다. 엄격 검사 실행은 기대한 실패 메시지 `Missing geometry after the final emoji in nested.hwp, nested.hwpx`와 종료 코드 101을 남겼다. 본문 중간 캐럿과 네 셀 F5 스냅샷은 계속 통과했다. [기존 중첩 검수의 도구 설정](nr-26-81d2abc5-checkpoint.md#재현)

기존 빌드 도구로 `scripts/native-verification/nested_cell_snapshot.rs`를 `$exact/libjueony_editor_native.rlib`에 연결한다. 합성 입력은 아카이브의 `apps/editor-native/tests/fixtures/nested-cell-state.hwpx`다.

```powershell
& "$exact/nested-strict.exe" "$source/apps/editor-native/tests/fixtures/nested-cell-state.hwpx" `
  build/task17/64033d63/emoji-regression --require-end-caret
```

## 실환경 상태

외부 Agent 실계정, 한글 2024, 물리 인쇄·스풀러, 화면 읽기·실제 IME, 오프라인 클린 설치와 최종 출시 판정은 `NOT_RUN`이다.
