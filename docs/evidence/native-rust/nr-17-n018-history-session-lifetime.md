# N018 재실행과 편집 이력 수명

고정 기준은 `332ca5c72b38efdd9a3cacf24f6aefbd8fe7e6e5`이다. HWP·HWPX 저장과 시작 복구는 문서 내용을 복원한다. 실행 취소·다시 실행은 열린 편집기 세션의 메모리 이력이며 디스크 원본이나 복구 레코드에 저장하지 않는다. 모델 편집 승인 객체도 직렬화하지 않는다. 실제 배치 승인 경계는 문서 ID·개정·선택 범위 외에 편집기 인스턴스 자체를 검사한다.

같은 세션에서 새 이름 저장과 일반 저장 사이에 Undo/Redo가 동작한다. 별도 Win32 프로세스에서는 같은 경로를 열고, 다른 업무로 전환해 같은 경로를 열고, 그 경로를 별도 파일로 교체해 연다. 정상 재열기에서 저장된 본문을 확인하고, 교체는 새 본문과 새 파일 지문으로 구분한다. 모든 새 열기에서 이전 이력은 비어 있다. 두 형식의 스키마 3 강제 종료 복구 및 다른 업무의 복구 비노출은 기존 격리 Win32 테스트로 확인한다.

도메인 회귀는 이전 배치 승인을 테스트 내부에서 의도적으로 유지한다. 같은 디스크 바이트와 동일한 수치 문서 ID·개정을 가진 새 편집기 및 스키마 3에서 복원한 편집기에 각각 적용해 거절, 빈 Undo/Redo, 문서 및 원본 보호를 확인한다. 실제 프로세스 간 승인 객체를 전송하지 않는다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/n018/target --features native-isolated-desktop-tests --bin jueony-editor-native --no-run
```

위 명령이 만든 EXE에서 `saved_history_restart_starts_empty_in_both_formats --nocapture`, `forced_editor_exit_restores_both_native_formats --ignored --nocapture`, `n018_old_approval_cannot_apply_to_reopened_or_restored_document --nocapture`를 실행한다. `TEMP`와 `TMP`는 `build/n018/profiles`로 격리했다. 운영 문서, 프로필, 모델 키는 사용하지 않았다.

준비 엔진의 고정 ID와 패치 대조 결과는 `build/n018/engine.log`에, 오프라인 빌드는 `build/n018/build.log`에 있다.

Windows GNU 오프라인 빌드와 세 표적이 모두 통과했다. 정상 저장 재실행은 `build/n018/saved.log`, 스키마 3 강제 종료 복구는 `build/n018/recovery.log`, 이전 승인 거절은 `build/n018/approval.log`다. 두 형식 모두 새 편집 뒤의 Undo/Redo는 작동했고 이전 세션 이력은 복원되지 않았다. 외부에서 교체된 원본 파일과 별도 저장된 사본의 바이트를 보존했다. 기존 제품 계약이 충족되어 회귀와 근거만 추가했다. 전체 네이티브 묶음과 독립 한글은 실행하지 않았다.

## 정상 종료와 새 프로세스 사이의 동명 교체

기준 `f970732cf455f4dff9fda136402b41b08ee729aa`. 기존 Win32 표적은 재실행한 편집기 안에서 파일 경로를 처음 연 뒤 테스트 코드가 교체하고 같은 창에서 다시 열었다. 후속은 편집기가 정상 종료된 뒤 부모 하니스가 HWP·HWPX 두 저장 파일을 같은 경로에 교체하고 별도 프로세스를 시작한다. 이 프로세스의 첫 열기에서 교체 본문·경로·형식·깨끗한 상태와 빈 Undo/Redo를 확인한다. 부모는 교체 파일과 보존한 이전 파일의 바이트가 같은지 각각 비교한다.

기존 승인 표적에도 같은 경로에 새 파일을 배치하는 단계를 추가했다. 이전 승인 객체는 테스트 내에서만 보관하고 교체 파일이나 이전 초안에서 새로 열린 문서에 적용하면 `StaleDocument`가 나와야 한다. 실제 프로세스 간에는 승인 객체를 전송하지 않는다. 복구 직후의 신규 편집 및 Undo/Redo는 기존 양형식 강제 종료 표적에서 검증됐다. 표 셀·각주 등 특수 선택 영역에서 새 재실행 후 최초 편집의 Undo는 별도 범위다.

```powershell
& $isolatedExe --exact window::recovery_process_test::saved_history_restart_starts_empty_in_both_formats --include-ignored --test-threads=1 --nocapture
& $isolatedExe --exact agent_review::tests::n018_old_approval_cannot_apply_to_reopened_or_restored_document --include-ignored --test-threads=1 --nocapture
```

후속 후보는 제품 동작 변경 없이 시험만 보강한다. `git diff --check`를 수행했고 새 타입 검사·링크·실행은 통합 슬롯에 남아 있다.
