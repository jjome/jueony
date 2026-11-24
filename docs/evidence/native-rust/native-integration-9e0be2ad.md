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

최종 일반 빌드는 종료 코드 0이다. 일반 실행 파일에서 A018·A019·A020, N003 및 G059 레이블을 확인했고 A043 시험 심볼은 없었다. N003 출시 메뉴 단독 재시험 스크립트의 배열 처리 오류가 시간 초과를 냈고 남은 자식이 다음 링크 출력을 잠갔다. 해당 자식만 정리한 뒤 전체 표적 모음에서 N003 출시 메뉴가 통과했다. 보호 대상, 같은 형식 사본, Undo, 선택·리비전 변경과 범위 밖 거절을 양형식 N003/N004에서 확인했다. 양형식 G020 Ctrl+2·G021과 기존 서식도 통과했다. N030의 4,000 스칼라·40문단 예산, 중복 조회, 읽지 않은 편집 범위와 오래된 문서 거절은 양형식 도메인 시험으로 실행했다.

최종 격리 표적은 11건 통과했다. 일반 PE SHA-256은 `3123157d4f63e34eacddc9c473fa2a09624d3297647cabd1b750153725811d92`이다. 별도 R10 도메인 타깃은 32건 통과했다. 명시 승인, 승인한 문맥 한정, 오래된 업무·자료, 적용 취소 뒤 상태·이력 보존을 검증했다. 준비 엔진 `51a97fdb577378f1`의 패치 254개가 매니페스트와 일치했다.

최종 전체 Cargo(`--release --all-targets --no-fail-fast`)는 61개 타깃, 486건 통과, 실패 0건, 기본 제외 29건으로 종료 코드 0이다. 로그는 `integration-a9741-final-all.log`, 집계는 `integration-a9741-counts.log`, 격리 표적은 `integration-a9741-final-win32-status.log`에 있다. 별도 R10 결과는 `integration-a9741-final-r10.log`에 있고, Win32 검토 큐의 결과는 격리 표적 요약에 있다.
