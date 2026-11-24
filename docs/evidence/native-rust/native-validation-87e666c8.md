# 누적 Windows 검증 · 87e666c8

제품 `87e666c8e7d408fb15c926f63af4493b3aa39da8`, 트리 `f41a2f9f431372bb1bf592649de681e32e67715e`, 로컬 ref `codex/jueony-validation-87e666c8`. 제품 소스를 변경하지 않았다. 이전 독립 소스에 적용한 변경 경로 60개의 Git 블롭을 대조했다. 정식 엔진 `14adbbf83c779371`의 패치 255개와 매니페스트 SHA-256 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`를 재검증했다.

Windows GNU Rust 1.93.1, LLVM-MinGW, 기존 오프라인 Cargo 캐시를 사용했다. 관리 worktree의 무시 경로 `build/rhwp-wrap/validation-dd`에 소스, 출력 로그 및 실행 도구가 있다. 이전 `dd2b6e79`는 N039의 `window.rs:3246:48`에서 E0599, `3251:43`에서 E0282와 종료 코드 101을 기록했다. 첫 87 후보 실행은 상위 Git 작업트리의 경로 때문에 일부 스냅샷 파일이 갱신되지 않아 검증에서 제외했다. `GIT_CEILING_DIRECTORIES`로 상위 탐색을 차단하고 변경 블롭을 확인한 실행만 새 기준의 결과다.

## 일반 Cargo

```powershell
cargo check --release --all-targets --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir <validation-d58>/target
cargo check --release --bins --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir <validation-d58>/target
```

N039의 두 오류는 재발하지 않았다. 정확한 87 제품의 기본 바이너리 체크는 종료 코드 0이다. 전체 타깃은 종료 코드 101이며, `tests/win32_pdf_reference_dialog.rs:45:89`에서 `select_workspace_citation`이 `Result<(Vec<u8>, LinkedFileIdentity), LinkedFolderError>` 콜백을 요구하지만 테스트가 전달한 `WorkspaceStore::read_linked_document`는 `Result<Vec<u8>, LinkedFolderError>`를 반환해 E0271이 발생했다. 로그는 `87-verified-check.log`와 `87-bins.log`다.

## PDF 통합 테스트 호환 수정

별도 ref `codex/jueony-fix-87-pdf-test`의 `15563473d0be06254e7d1aa18ee0b3450bbbd57e`는 PDF 통합 테스트에 제품과 같은 `WorkspaceStore::read_linked_original_snapshot` 콜백을 전달한다. 제품 API, 두 번째 쪽 선택, 명시 승인·취소, 3회 모달 방문 및 원본 PDF 바이트 불변 단언은 그대로다. 수정 파일의 Git 블롭을 스냅샷에서 대조했다.

수정 후 같은 일반 `cargo check --release --all-targets`가 종료 코드 0으로 통과했다. 로그는 `87-pdf-fix-check.log`에 있다. 255패치 엔진의 기존 릴리스 rlib와 의존성만 재사용해 최신 래퍼·앱 라이브러리·PDF 테스트를 직접 빌드했다. `87-pdf-build.ps1` 및 `87-pdf-probe/build-input-sha256.json`에 이 빌드의 재현 정보가 있다. 앞선 별도 기능 프로브는 래퍼의 현재 `sha2` 의존성을 전달하지 않아 중단됐으며, PDF 프로브는 해당 의존성을 전달해 빌드했다.

고정 로컬 Poppler와 합성 PDF를 사용해 폐기 프로필과 비활성 Win32 데스크톱에서 `pdf-integration.exe --exact win32_pdf_search_preview_and_explicit_approval --ignored --test-threads=1 --nocapture`를 실행했다. 종료 코드 0, 1건 통과, 0건 실패였다. 원시 로그는 `87-pdf-run.log`, 바이너리·도구·합성 PDF의 SHA-256은 `87-pdf-inputs.sha256`에 있다. 초기 PDF 실행 예약의 PowerShell 조건 인자 해석 오류는 테스트를 시작하지 않았으며, 동일 바이너리를 직접 실행해 성공했다.
