# NR-16 통합 검수 · A008 · N016 · G088

기준은 `d92ba07a`, 제품 커밋은 `0be6e25a50d8a8ff128a504404a530d11f8f77b2`다. 전용 로컬 ref `codex/jueony-integration-0229`에서 A008 합성 승인 `aa70465a`, N016 검수 근거 `c47ca5de`, G088 레시피 파일 실패 원복 `3edd83b3`을 순차 적용했다. `c47ca5de`는 근거 문서만 수정하며 기준에는 앞선 N016 구현이 없었으므로, 그 근거가 지정한 `e676eb1b`의 셀 소유권 수정과 테스트도 적용했다.

관리 worktree `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`는 작업 시작 시 보관 상태에서 복원했다. Windows GNU Rust 1.93.1, LLVM-MinGW, 고정 준비 엔진 `51a97fdb577378f1` 및 기존 오프라인 캐시가 있는 별도 사본 `C:/Users/jjome/.codex/worktrees/ecc9/jueony/build/rhwp-wrap/integration-2209-source`에서 빌드했다.

## 재현

아래 명령에 `--target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target`을 공통으로 사용한다.

```powershell
cargo build --locked --offline -j 2 --release --manifest-path apps/editor-native/Cargo.toml
cargo test --locked --offline -j 2 --release --all-targets --no-fail-fast --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
cargo test --locked --offline -j 2 --no-run --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
```

Win32 표적은 Cargo가 표시한 바이너리를 비활성 데스크톱과 표적별 합성 TEMP·TMP·APPDATA·LOCALAPPDATA에서 실행한다. 재현 스크립트와 결과는 관리 worktree의 `build/rhwp-wrap/integration-0229-evidence`에 보존한다.

## 검증 경계

A008은 Windows 합성 승인 포트다. 한 일반 본문의 현재 위치·스타일·편집기·문서 리비전을 확인하고 동일 형식 사본을 다시 읽는다. 다른 문단이 같은 스타일 정의를 공유하면 그 문단의 다음 Enter에도 영향을 줄 수 있다. 이 경우의 전체 참조 열거, 출시 Agent 메뉴 및 실제 제공자 전송은 이번 변경과 검증 범위 밖이다.

## 일반 릴리스와 격리 Windows

관리 worktree와 빌드 사본의 변경 경로 34개에서 Git 정규화 블롭이 일치했다. 준비 엔진 매니페스트의 패치 254개 SHA-256이 모두 일치했다. 초기 빌드는 빠진 N016 소유권 구현을 확인한 뒤 중단했다. 최종 기록은 N016을 포함한 빌드와 바이너리만 집계한다.

일반 오프라인 릴리스와 합성 테스트 빌드는 종료 코드 0이다. 일반 PE SHA-256은 `3e1022713791aa880e5d1e6569094649ab25164b1890ef522b77abaf721d8218`이다. A018·A019·A020 및 G059 출시 문구가 들어 있고 A008 합성 승인 테스트 심볼이 없다. 메뉴 ID 테스트로 1599·1610·1611·1620 매핑을 확인했다. 격리 실행 18회에서 20개 테스트가 모두 통과했다.

- A008은 HWP·HWPX에서 잘못된·보호된 스타일 또는 소유권·리비전 변경을 거절하고 같은 형식 사본의 저장·재열기, 원본 바이트 및 Undo/Redo를 대조했다. 별도 Win32 표적에서 기본 Enter의 다음 문단 스타일과 이력을 확인했다.
- N016은 같은 값의 인접한 두 셀을 클릭해 본문 누름틀 선택과 셀 블록이 각 소유 범위에 남는지 검사했다. HWP·HWPX 재시작 뒤 셀 블록과 본문·각주 선택을 복원했고 각 원본 바이트를 대조했다. 미주 재시작, 본문 누름틀 모달, 탭·표 편집도 통과했다.
- G088은 읽기를 허용하고 레시피 교체만 차단한 공유 모드에서 바탕쪽 문서의 위치·포커스/캐럿·리비전·Undo/Redo가 보존되는지 확인했다. 승인·취소, 이름 중복 경쟁과 같은 형식 사본 저장·재열기도 확인했다.
- G104는 두 형식의 합성 복구 파일에서 Windows 32 공유 위반과 Windows 5 ACL 거절을 각각 재현했다. 실패 후 열린 탭, 변경 중인 선택, 이력, 복구 바이트를 보존했고 재시도에서 폐기 및 HWND 닫힘을 확인했다.
- A018·A019·A020 출시 메뉴는 로컬 합성 WinHTTP와 N045에서 확인했다. 내부 A020 삭제 승인, 내부 N003 셀 분할 승인 및 사본 검사 실패의 원본·이력 보존도 통과했다.

실제 사용자 파일·계정·키와 외부 제공자, G088의 강제 종료 또는 재부팅 복구는 이번 검증 범위 밖이다.

전체 오프라인 릴리스 Cargo는 58개 타깃, 446건 통과, 0건 실패, 기본 제외 29건으로 종료 코드 0이다. 복구 스키마 1·2가 HWP·HWPX 양형식에서 함께 열렸고, 글상자 복구 메타데이터의 봉투 결속도 통과했다. 전체 결과, 집계, 스키마 단언과 격리 표적은 각각 `integration-0229-final-cargo-all.log`, `integration-0229-final-cargo-counts.log`, `integration-0229-final-schema.log`, `integration-0229-final-win32-status.log`에 있다.
