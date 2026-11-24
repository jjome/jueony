# 네이티브 Windows 누적 검수 · ed408191

제품 기준 `ed408191e9856f8cebb44af3d5c635f0199f882c`, 비교 기준 `ded46bb0`, 전용 로컬 ref `codex/jueony-validation-ed408191`. 분기 이후 제품 파일을 수정하지 않았다. 복원한 관리 worktree는 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`다.

Windows GNU Rust 1.93.1과 LLVM-MinGW를 사용했다. 준비 엔진과 오프라인 캐시를 가진 별도 사본 `C:/Users/jjome/.codex/worktrees/ecc9/jueony/build/rhwp-wrap/integration-2209-source`에서 빌드한다. 엔진 `51a97fdb577378f1`의 254개 패치만 사용한다. G042의 255개 패치 엔진 전환은 별도 범위다.

## 재현

공통 옵션은 `--target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target`이다.

```powershell
cargo build --locked --offline -j 2 --release --manifest-path apps/editor-native/Cargo.toml
cargo test --locked --offline -j 2 --no-run --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo test --locked --offline -j 2 --release --all-targets --no-fail-fast --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
```

실제 Win32 검사는 Cargo가 보고한 바이너리를 비활성 데스크톱과 표적별 합성 프로필에서 실행한다. 모델 입력은 로컬 합성 응답을 사용한다. 재현 런처·원시 로그·해시는 관리 worktree의 `build/rhwp-wrap/validation-ed-evidence`에 보존한다.

변경 경로 55개 Git 정규화 블롭과 준비 엔진 패치 254개가 모두 일치했다. 두 빌드는 종료 코드 0이다. 일반 PE SHA-256은 `fd37f2001690592ee0678ec2e226c56a2aa63b01383d081c38e6a49b94b61e52`이다.

- G034는 승인 도중 교체된 입력 거절, 취소·기존 파일·손상 파일 보호 및 열린 탭·재시작 복원을 검증했다. G038·G020은 기본 스타일 순서·키, 저장 재열기와 Undo를 확인했다.
- A041의 실제 HWPX 쪽 메뉴와 HWP/HWPX의 G060 텍스트·G062 굵기 붙여넣기 메뉴, 원본·이웃 쪽 보존과 한 Undo가 통과했다. 메뉴 ID 검사도 통과했다.
- G006 늦은 모델 응답은 합성 로컬로 실행했다. 최초 필터에 붙인 `--ignored`는 기본 활성 시험을 선택하지 않았고, 같은 바이너리에서 해당 옵션을 제거한 재실행이 통과했다.
- N029는 양형식의 병합 주 셀 분할·교체 출시 메뉴에서 합성 응답으로 비교와 승인을 검사했다. A051 내부 셀 분할 승인도 격리 표적으로 통과했다.

격리 실행 로그의 최상위 하니스 통과 합계는 13건이다. 여기에는 G034의 재시작 프로브 엔트리 1개가 포함된다. 기능과 메뉴 검사는 12건이다. 운영 모델·실제 계정·사용자 파일/프로필 및 설치본 검수는 이번 범위 밖이다.

전체 오프라인 Cargo(`--release --all-targets --no-fail-fast`)는 66개 타깃, 514건 통과, 실패 0건, 기본 제외 27건으로 종료했다. A048 내부 행 분할, A051 비병합 셀 분할, G062 굵기 보존 및 N038 단일 인라인 PNG 레시피가 통과했다. 전체 결과는 `validation-ed-all.log`, 집계는 `validation-ed-counts.log`다.
