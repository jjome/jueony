# 네이티브 통합 검수 · N004 · G120 · G088

기준 `9efc550d`, 제품 `ded46bb0d01f4339783a903a54ce3bcaa9254e0b`, 전용 로컬 ref `codex/jueony-integration-9efc550d`. N004 출시 메뉴 `c3c3b9ef`, G120 오래된 구역 서식 대상 거절 `039944d5`, G088 검토 형식 결속 `fc18fea2`를 지정 순서로 적용했다. 공통 `window.rs`는 충돌 없이 합쳐졌으며 기존 메뉴도 유지했다.

관리 worktree `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`의 소스를 기존 오프라인 캐시가 있는 전용 사본 `C:/Users/jjome/.codex/worktrees/ecc9/jueony/build/rhwp-wrap/integration-2209-source`에서 빌드했다. Windows GNU Rust 1.93.1과 LLVM-MinGW를 사용했다.

## 재현

명령에 공통으로 `--target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target`을 사용한다.

```powershell
cargo build --locked --offline -j 2 --release --manifest-path apps/editor-native/Cargo.toml
cargo test --locked --offline -j 2 --no-run --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo test --locked --offline -j 2 --release --all-targets --no-fail-fast --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
```

Win32 검사는 Cargo가 표시한 바이너리를 비활성 데스크톱, 임시 프로필 및 로컬 합성 WinHTTP로 실행한다. 원시 로그와 스크립트는 관리 worktree의 `build/rhwp-wrap/integration-9ef-evidence`에 둔다. 운영 모델·키·사용자 환경은 사용하지 않았다.

소스 사본의 변경 경로 42개에서 Git 정규화 블롭이 일치했다. 준비 엔진 `51a97fdb577378f1`의 패치 254개 이름과 SHA-256도 일치했다. 일반 릴리스와 합성 테스트 바이너리 빌드는 둘 다 종료 코드 0이다. 릴리스 PE SHA-256은 `b29c579288fdf37f4c4519dcea053818f747ea1a5699ce8e26ce3da1fee763ba`이다. N004 `1615`, N003 `1614`, G060 `1621/1622`는 PE 레이블과 메뉴 ID 시험에서 확인했다.

- N004 합성 WinHTTP는 양형식 출시 메뉴에서 승인, 범위·대상 검증, 같은 형식 저장·재열기, 단일 Undo와 원본 보존을 확인했다. 기존 N003·N045도 통과했다.
- G120 구역 기본 탭은 양형식에서 같은 구역의 선택 이동 뒤 거절, 원본·이력과 이웃 구역 유지, 정상 확인 및 Undo/Redo를 확인했다.
- G088은 이전 레시피와 변경 기록 실패 원복, 편집 형식만 교체됐거나 별도 문서가 열린 경우의 승인 거절, 다른 형식에서 새 승인 뒤 실행을 검증했다.
- G060 앱 전용 쪽 텍스트·G059, G040 구분자 3건, G038 스타일 순서·G025 배율, N038 레시피도 격리 표적에서 통과했다.

기존 글꼴 팝업을 포함하는 서식 회귀는 외부 비활성 데스크톱과 테스트의 자체 비활성 데스크톱을 함께 사용한 두 실행에서 타이머 단언이 실패했다. 같은 바이너리와 새 임시 프로필에서 테스트가 자체 비활성 데스크톱만 만들도록 직접 실행해 통과했다. 중복 실행을 제외한 표적 17건이 통과했다.

전체 오프라인 릴리스 Cargo는 65개 타깃, 502건 통과, 실패 0건, 기본 제외 27건, 종료 코드 0이다. A051 HWPX 지정 셀 분할, N038 양형식 저장소 원자성·재생 및 N031/N032 로컬 읽기·재계획 시험이 포함됐다. 실행과 집계는 `integration-9ef-all.log` 및 `integration-9ef-counts.log`에 있다.

별도 `cargo test --locked --offline -j 2 --release --manifest-path engine/rhwp-wrap/Cargo.toml --lib -- table_rows::tests --nocapture --test-threads=1`도 통과했다. G098의 세로 병합 경계, 두 형식 보존과 실패 원복을 포함해 5건 통과했다. 로그는 `integration-9ef-g098.log`다. 외부 제공자 응답, 사용자 프로필, 레거시 G120 중첩 부모·자식 서식 창은 미검증이다.
