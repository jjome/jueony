# NR-16 통합 검수 · A043 · G020 · N030 · N004

기준 `a9741abaf109d03f29804e6949d8295a74478a87`, 제품 `7b6e1bb9fae9c5ab2784d130ff7e830e3d6e914a`, 전용 로컬 ref `codex/jueony-integration-a9741aba`. A043 `44a8e020`, G020 `478287bd`, N030 `24216b28`, N004 `7c77c787`를 순차 적용했다. 기존 Agent 테스트 모듈과 A043 모듈을 보존했고 N004는 내부 승인 테스트 모듈에 등록했다. 정규 메뉴 정의에는 변경이 없다.

초기 제품 빌드와 격리 표적은 통과했다. R10 통합 테스트가 소스 파일을 경로로 포함하는 경우 A043 모듈을 찾지 못해 E0583이 발생했다. 최종 제품은 테스트 전용 선언에 해당 파일의 경로를 명시한다. 두 실행 로그를 구분해 보존한다.

보관 상태였던 기존 전용 worktree `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`를 복원했다. Windows GNU Rust 1.93.1과 LLVM-MinGW를 사용하는 고정 빌드 사본 `C:/Users/jjome/.codex/worktrees/ecc9/jueony/build/rhwp-wrap/integration-2209-source`의 변경 경로 42개 Git 정규화 블롭이 제품 커밋과 일치했다. 사본 패치는 역적용 검사도 통과했다.

## 재현

아래 명령에 공통으로 `--target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target`을 사용한다.

```powershell
cargo build --locked --offline -j 2 --release --manifest-path apps/editor-native/Cargo.toml
cargo test --locked --offline -j 2 --release --manifest-path apps/editor-native/Cargo.toml --test native_n030_document_context -- --nocapture --test-threads=1
cargo test --locked --offline -j 2 --release --manifest-path apps/editor-native/Cargo.toml --test native_r10_context_boundary -- --nocapture --test-threads=1
cargo test --locked --offline -j 2 --no-run --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo test --locked --offline -j 2 --release --all-targets --no-fail-fast --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
```

격리 Win32는 위에서 빌드한 테스트 바이너리를 표적별 합성 프로필과 비활성 데스크톱으로 실행한다. 기존 모델 회귀는 합성 로컬 응답만 사용한다. 원시 로그, 명령과 해시는 관리 worktree의 `build/rhwp-wrap/integration-a9741-evidence`에 보존한다.

A043은 HWPX 일반 구역의 합성 내부 승인에 한정한다. N004는 내부 승인 경로이고, N030은 로컬 조회 계약이다. 출시 메뉴 및 실제 모델 전송은 이 세 기능의 추가 범위에 포함되지 않는다.
