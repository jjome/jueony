# NR-16 통합 검수 · G060 · A051

기준 `b8b1168b`, 후보 `ccac06439eba2570109bd08ea25af1c1a3a72d6f`, 전용 로컬 ref `codex/jueony-integration-b8b1168b`. G060 제품 `f5a87c57`, A051 제품 `b3ab836e`와 근거 `2e4311db`를 순차 적용했다.

관리 worktree는 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`다. Windows GNU Rust 1.93.1, LLVM-MinGW, 기존 오프라인 캐시와 준비 엔진 `51a97fdb577378f1`의 소스 사본은 `C:/Users/jjome/.codex/worktrees/ecc9/jueony/build/rhwp-wrap/integration-2209-source`에 있다. 변경 경로 40개 Git 정규화 블롭과 엔진 패치 254개 SHA-256이 일치했다. 사본 패치의 역적용 검사를 통과했다.

## 재현

각 명령에 `--target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target`을 사용한다.

```powershell
cargo build --locked --offline -j 2 --release --manifest-path apps/editor-native/Cargo.toml
cargo test --locked --offline -j 2 --release --manifest-path apps/editor-native/Cargo.toml --test native_cell_subdivision --test native_n030_document_context -- --nocapture --test-threads=1
cargo test --locked --offline -j 2 --no-run --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo test --locked --offline -j 2 --release --all-targets --no-fail-fast --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
```

기능 테스트는 독립 Win32 데스크톱과 임시 프로필을 사용한다. 모델 회귀는 로컬 합성으로 실행한다. 스크립트와 원시 로그는 관리 worktree의 `build/rhwp-wrap/integration-b8-evidence`에 보존한다.

G060은 한 일반 본문 쪽의 앱 전용 텍스트에 한정한다. A051은 지정 HWPX 비병합 셀의 도메인 포트다. Windows 메뉴, Agent, HWP 또는 복잡 구조로의 A051 확장은 별도 범위다.

## 일반 릴리스와 표적

일반 릴리스와 격리 바이너리의 빌드 종료 코드는 0이다. 일반 실행 파일 SHA-256은 `5ed2f5a3908e7589e043e87287d945692a1022537b39ce8e788aa9bae81f22a7`이다. 새 G060 메뉴 레이블과 기존 G059·N003 레이블을 확인했다. 메뉴 단언은 G059 `1620`, G060 `1621/1622`, N003 `1614`를 포함한다.

- G060은 HWP·HWPX의 실제 메뉴와 확인창에서 취소·탭 전환·오래된 리비전·문서 교체 거절, 성공 후 단일 Undo, 저장 사본 재열기와 원본 유지를 확인했다.
- A051은 HWPX 1×2, 2×1, 2×2의 원래 셀 본문·서식, 새 빈 조각, 이웃과 표 외곽, 원본 바이트 및 한 번의 Undo를 확인했다. 틀린 주소·오래된 리비전·1×1·지원 밖 zone·높이 미달도 거절했다.
- G040의 탭·쉼표·세미콜론 양형식 경로와 N038 v9 레시피 녹화·승인·재생이 통과했다. 실제 표 쪽 나눔 모달은 기본 제외 필터를 명시해 재실행했다. 처음 실행의 표 나눔·저장소 필터 두 건은 본문이 실행되지 않아 성공 집계에서 제외했다.
- G020, N004 내부 승인, N003 출시 메뉴 합성, A043 합성, G059 및 N030 양형식 로컬 조회도 통과했다.

최종 합계는 격리 표적 12건, 별도 도메인 2건이다. 전체 오프라인 릴리스 Cargo는 64개 타깃, 497건 통과, 실패 0건, 기본 제외 28건으로 종료 코드 0이다. 초기 바이너리 필터에서 실행되지 않은 N038 v9의 저장소 원자성·재생 시험은 전체 스위트의 라이브러리에서 통과했다. 개별 결과는 `integration-b8-win32-status.log`, `integration-b8-pagination-win32-status.log`, `integration-b8-domain.log`, `integration-b8-all.log`, `integration-b8-counts.log`에 있다.
