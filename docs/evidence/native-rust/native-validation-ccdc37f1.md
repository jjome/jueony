# 누적 Windows 검증 · ccdc37f1 R10 테스트 호환

기준 `ccdc37f1bd2dbc357ae357d918dda138ab012e1b`, 트리 `9d77f31bee4c29fce615cd2d5514c95748684880`. 기준의 로컬 ref는 `codex/jueony-validation-ccdc37f1`, 테스트 전용 후보는 `codex/jueony-fix-ccdc-r10-shim`의 `29212aaae3826a2b163b4931f0183ba5e67ad785`다.

선행 기준의 정확한 `adf39eb1` 결과는 별도 로컬 ref `codex/jueony-validation-adf39eb1`의 `412f169614969ba6ec6ddbf85df69b310725aaa8`에 보존했다. 해당 기준의 일반 `--bins`는 종료 0이며, 전체 타깃은 R10 테스트의 E0432 두 건과 E0425 세 건으로 종료 101이었다.

`ccdc37f1`은 `2d4e87b1`의 `document_tabs` 테스트 선언을 포함했다. 정확한 자체 스냅샷에서 E0432는 사라졌고 E0425 세 건으로 종료 101이었다. 이 기준의 `--bins` 단독 체크는 실행하지 않았다. 위치는 `model_job.rs:21:56`, `model_job.rs:40:50`, `model_session.rs:41:50`이다. R10의 `preview` 대역이 새 A044 타입을 제공하지 않는 경우다.

호환 후보는 R10에서 구성할 일이 없는 `SolidBackgroundAgentReview`를 비어 있는 테스트 enum으로 선언했다. 실제 A044 코드, 모델 API, R10 단언은 변경하지 않았다. 후보에서 동일 오프라인 전체 타깃 체크가 종료 0으로 통과했다.

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW, 255패치 엔진 `14adbbf83c779371`. 관리 worktree의 `build/rhwp-wrap/validation-adf`에 동일 캐시로 검사한 독립 소스와 원시 로그를 둔다. 기준으로 갱신한 12개 경로와 호환 후보의 변경 파일을 Git 블롭으로 대조했다. 엔진 매니페스트 및 패치 255개가 일치했다.

```powershell
cargo check --release --all-targets --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir <validation-d58>/target
```

기준 로그는 `ccdc-check.log`, 후보 성공 로그는 `ccdc-fixed-check.log`다. 기존 `9cfcb7a` 패키지 빌드를 반복하지 않았다.


## Windows 실행

호환 후보의 Windows GNU R10 통합 바이너리를 `ccdc-r10-build.ps1`로 빌드했다. 기존 255패치 엔진 rlib를 재사용하고 후보의 래퍼와 에디터 라이브러리를 다시 컴파일했다. 새 임시 프로필에서 `r10-integration.exe --nocapture --test-threads=1` 실행 결과 43건 통과, 실패·건너뜀 0건, 9.17초였다. N030의 HWP/HWPX 승인 범위·같은 형식 사본 재열기·한 단계 Undo, R10의 참조 승인·실패·업무 변경 거절, A009/A033의 합성 승인이 포함됐다.

실행 파일 SHA-256은 `33617c3d29bf51b106235f8f56ed481c1d21cbad93a7f594ed85554db7cf5225`다. 원시 로그는 `ccdc-r10-build.log`, `ccdc-r10-test.log`이며 입력 해시는 `ccdc-r10-binaries/build-input-sha256.json`에 있다. 전체 Cargo 실행과 별도 실제 Win32 A009/A033/N009/A044/v4 표적은 미실행이다.
