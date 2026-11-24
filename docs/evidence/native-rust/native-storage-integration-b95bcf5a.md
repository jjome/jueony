# 네이티브 저장 통합 · G101 / G103 / G097

기준은 `1fd5fe4f33734d15f6e2a3e500836f4675b60456`, 제품 커밋은 `b95bcf5ae485e797122d17f91bda310bf200b6b8`이다. `codex/jueony-storage-integration-1fd5fe4f`에서 G101 레코드 `63ae8e1d`, G101 자식 프로세스 `cba51318`, G103 Save As `39b2febb`, G097 보호 시험 `fa3110be`를 순차 적용했다. 각 자식 복구/Shell 및 Save As 시험을 함께 보존했다. `preview.rs`의 G088 지점은 기준과 동일하며, 파일의 제품 변경은 복구 스냅샷 메타데이터 추가다.

관리 worktree는 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`다. Windows GNU Rust 1.93.1, LLVM-MinGW와 고정 준비 엔진 `51a97fdb577378f1`이 있는 소스 사본 `C:/Users/jjome/.codex/worktrees/ecc9/jueony/build/rhwp-wrap/integration-2209-source`에서 실행했다. 변경된 검증 사본 경로 11개의 Git 정규화 블롭과 엔진 매니페스트의 패치 254개 해시가 모두 일치했다. G097은 합성 겹침 HWP 사본을 사용했다. SHA-256은 `7efc35816157338223ac3a7e2a0df61a572e56a55affbf47f3010f845e6ab524`이다.

## 재현

아래 명령은 `--target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target`과 함께 실행한다.

```powershell
cargo build --locked --offline -j 2 --release --manifest-path apps/editor-native/Cargo.toml
cargo test --locked --offline -j 2 --release --all-targets --no-fail-fast --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
cargo test --locked --offline -j 2 --no-run --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
```

Win32 런처는 Cargo가 보고한 테스트 바이너리를 비활성 데스크톱과 표적별 합성 TEMP·TMP·APPDATA·LOCALAPPDATA에서 실행한다. G097 표적의 `G097_SYNTHETIC_HWP`는 위 해시의 사본을 가리킨다. 스크립트, 출력, 종료 코드 및 해시는 관리 worktree의 `build/rhwp-wrap/integration-storage-evidence`에 보존한다.

## 릴리스와 Windows 표적

기본 오프라인 릴리스와 격리 테스트 바이너리가 종료 코드 0으로 빌드됐다. 기본 릴리스 앱의 SHA-256은 `bb7b7861196113b9fcea276a3aa965263ff5f4fe8316a9ac492e2c0f470e7ed7`이다. 격리 런처 9회에서 테스트 13건이 통과했다.

- G101에서 HWP·HWPX 편집기 자식이 타이머로 복구본을 게시했다. 그 자식만 강제 종료되어 각각 종료 코드 1을 반환했다. 두 형식 모두 다른 업무의 새 자식에서는 복구가 노출되지 않았고, 소유 업무의 새 자식에서는 복구한 뒤 실제 Shell 저장을 취소하고 다시 확정했다. 별도 재열기 자식은 저장 사본의 형식과 본문을 확인했다. 초기 공유 잠금 거절의 원본과 테스트가 의도적으로 바꾼 뒤의 원본을 각 SHA-256으로 대조했다.
- G103은 HWP→HWP, HWP→HWPX, HWPX→HWP, HWPX→HWPX의 실제 Shell 필터·확정·취소, 제목·파일 경로·형식 바인딩, 일반 재저장과 미바인딩 복구 출력의 재열기를 확인했다. 기존 대상 거절은 선택 경로를 저장 포트에 전달해 검증했다. 원본과 대상 바이트, 버전과 Undo/Redo를 비교했다.
- G097은 고정 해시의 겹침 HWP에서 공유 잠금, 동일 바이트의 외부 파일 ID 교체, 점유 대상, 없는 폴더에 대한 실패 후 파일 ID·바이트·이력과 임시 파일 부재를 확인했다.
- G104는 양형식 폐기 실패에서 공유 위반 32와 ACL 거절 5를 실제 임시 파일로 확인했다. 실패 후 열린 탭·선택·Undo·복구 바이트 보존과 재시도 뒤 창 닫힘을 대조했다. G088 레시피 게시 실패 원복, 소유권·승인 검사와 바탕쪽 메뉴 편집도 통과했다.

실제 사용자 파일·운영 프로필 및 설치 제품을 사용하지 않았다. G097은 해당 HWP 겹침 시료 범위다.

## 전체 오프라인 Cargo

재실행은 종료 코드 0으로 끝났다. 58개 타깃에서 448건 통과, 실패 0건, 기본 제외 29건이다. 스키마 1·2 열기·재시도와 신규 3의 필드 변조·미지원 버전·개정 충돌 격리, 게시 전 readback, 별도 프로세스 및 사본 재열기를 확인했다. 첫 전체 실행은 컴파일 중 종료 코드 없이 끊겨 `integration-storage-all-interrupted.log`에 보존했다. 성공 집계는 제품 소스와 캐시를 유지한 재실행의 `integration-storage-all.log`에만 근거한다.
