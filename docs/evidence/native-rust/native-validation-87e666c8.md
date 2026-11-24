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

## 격리 Windows 회귀

검증된 엔진 rlib와 수정 후보 래퍼를 재사용해 `87-win-retry-build.ps1`로 격리 앱 테스트 바이너리를 만들었다. 첫 링크 시도에서 새 PDF 코드의 `miniz_oxide`·`pdf_writer`가 누락되어 재시도 스크립트에 Cargo 매니페스트와 같은 릴리스 의존성을 추가했다. `87-win-retry.ps1`로 G063 탭 사이 PNG 본문 쪽, A043 출시 로컬 승인, A049 수동 및 출시 로컬 승인, N013 스타일 번호 배정, 메뉴 ID를 순차 실행해 6건이 통과했다. 결과는 `87-win-retry-win32-status.log`, 실행 파일 해시는 `87-win-retry.sha256`다.

같은 바이너리( SHA-256 `7df847f14c77c12e49398ca2b185fd14c640c7435ca4312780c510871cb05f7a`)에서 G127 메모리 GDI 행렬, 2쪽·4쪽 PDF 사본의 순서·용지·빈 슬롯, 실제 Win32 미리보기 3개 표적이 통과했다. 최초 런처에서는 PowerShell의 중복 타입 선언이 시험 전에 실패했고, 독립 PowerShell 프로세스에서 재실행했다. `87-run-g127.ps1`, `87-g127-final.log` 및 `87-g127-final` 아래 개별 로그가 재현 근거다. 물리 프린터, 실제 제공자·사용자 환경, 전체 Cargo 테스트 실행을 포함하지 않는다.
