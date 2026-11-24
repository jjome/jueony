# NR-17 N044 복구 후보 순서와 저장 재시도

기준은 `86798a66e981a9f527b99ab66ff2c1918e5ed69a`이다. 복구 저장소의 항목 ID는 무작위이며 문서 리비전은 같은 문서 안에서만 비교할 수 있다. 시작 복구는 게시된 파일의 수정 시각이 최신인 후보부터 무결성을 검증한다. 같은 수정 시각은 ID로 정렬하고, 수정 시각을 읽을 수 없는 항목도 목록에 남긴다. 기존 복구 파일 형식을 그대로 읽는다.

새 Windows 회귀는 각각 합성 HWP와 HWPX 원본과 두 복구 항목을 생성한다. 원본과 최신 초안에 교체를 막는 공유 잠금을 걸어 일반 저장과 최신 초안 갱신을 거절시킨다. 원본 및 이전 게시본의 바이트를 확인하고, 새 저장소 인스턴스로 시작 복구 선택을 다시 실행해 최신 검증 초안을 원본 연결 없이 복원한다. 잠금 해제 후 같은 ID의 오래된 갱신은 거절되고 더 새 리비전으로 다시 게시할 수 있다. 그 리비전으로 원본 저장을 다시 시도하고 재열기 결과를 대조한다.

실행은 worktree의 `build/n044/profiles` 아래 합성 프로필과 `build/n044/target`의 독립 출력을 사용했다. 준비 엔진은 기존 패치 253개의 해시를 확인하고 기준에서 추가된 `native-preview-cached-page-tree.patch`를 적용한 `51a97fdb577378f1`이다. 시작 선택 4건, 저장소 5건, 비표시 Win32 강제 종료 및 양형식 재시작 1건이 통과했다. 로그는 `build/n044/startup.log`, `build/n044/store-final.log`, `build/n044/forced-exit.log`와 `build/n044/engine.log`에 있다.

```powershell
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/n044/target --bin jueony-editor-native -- recovery_prompt::tests --nocapture
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/n044/target --lib -- recovery_store::tests --nocapture
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/n044/target --bin jueony-editor-native -- window::recovery_process_test::forced_editor_exit_restores_both_native_formats --exact --ignored --nocapture
```

마지막 명령은 비표시 데스크톱을 생성할 수 있는 Windows 호스트에서 실행한다. 새 다중 후보 시나리오는 저장소를 다시 열어 시작 선택 로직을 검증했다. 실제 자식 프로세스 종료·재시작은 기존 단일 후보 시나리오를 실행했다. 디스크 전원 손실과 실사용자·공유 계정 ACL, 별도 탭 세션 통합은 이 실행 범위 밖이다.
