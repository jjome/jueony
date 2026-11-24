# NR-16 · G018 / N035 / A020 통합 검수

기준은 `06c2ea6e`, 제품 커밋은 `d260fe93ea411128c0ad59209097bae6f8463b23`이다. 전용 로컬 ref `codex/jueony-integration-0129`에서 G018 `71df73e6`, N035 `232d2fbb`, A020 합성 wire `a0454058`의 변경만 순차 적용했다. 기준에 있는 내부 A020 삭제 승인 구현과 쪽/머리말 메뉴를 사용했다.

Windows GNU Rust 1.93.1, LLVM-MinGW, 고정 준비 엔진 `51a97fdb577378f1`과 오프라인 캐시를 사용했다. 관리 worktree는 `C:/Users/jjome/.codex/worktrees/jueony-01-recovery/jueony`다. 빌드는 기존 캐시가 있는 소스 사본 `C:/Users/jjome/.codex/worktrees/ecc9/jueony/build/rhwp-wrap/integration-2209-source`에서 실행했다. 직전 소스 기준 `71df73e6`의 사본에 적용한 패치가 역적용 검사에 통과했다. 변경 경로 34개의 Git 정규화 블롭과 준비 엔진의 패치 254개 SHA-256이 모두 일치했다.

## 재현

아래 명령에 공통으로 `--target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/target`을 사용한다.

```powershell
cargo build --locked --offline -j 2 --release --manifest-path apps/editor-native/Cargo.toml
cargo test --locked --offline -j 2 --release --all-targets --no-fail-fast --manifest-path apps/editor-native/Cargo.toml -- --test-threads=1
cargo test --locked --offline -j 2 --no-run --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
```

격리 검수 런처는 Cargo가 표시한 바이너리를 비활성 Win32 데스크톱과 표적별 합성 TEMP·TMP·APPDATA·LOCALAPPDATA에서 실행한다. 명령, 개별 로그 및 해시 목록은 관리 worktree의 `build/rhwp-wrap/integration-0129-evidence`에 보존한다.

## 출시·합성 경로

일반 릴리스와 합성 테스트 빌드가 종료 코드 0으로 끝났다. 일반 실행 파일 SHA-256은 `f5344b6809d0ff34d59e0ae4c8b67876c36da1b05b59fd8caa913881d3d678a4`이다. 일반 PE에 A018·A019, 현재 본문 쪽 삭제 및 머리말 서식 메뉴 문구가 들어 있다. A020 제공자 메뉴, 이전 시험 메뉴와 A020 루프백 전용 도구 설명 문구는 일반 PE에 없다. 합성 A020 전송은 로컬 WinHTTP와 두 시험 기능을 사용하는 빌드에서 실행했다.

## 표적 결과

격리 실행 20회에서 21개 테스트가 통과했다. 메뉴 집합은 A018 `1599`, A019 `1610`, G059 `1620`과 머리말 가운데 정렬/굵게 매핑을 확인했다.

- A020은 HWP/HWPX 각각 11개 wire 사례에서 전송 취소·정책 오류 시 연결 없음, 허용된 슬롯 0, 이름·주소·복수 호출 등 잘못된 응답 거절, 검토 취소와 승인 후 다른 캐럿 거절을 확인했다. 정상 삭제는 같은 형식 사본 검사 뒤 적용됐다. 저장 전 원본과 저장·재열기 뒤 본문/이웃 책갈피를 확인했고 Undo 한 번으로 돌아왔다. 내부 A020 승인, A018·A019 출시 메뉴, N045 정책 및 N037 참조 자료 취급도 통과했다.
- N035는 업무·폴더 ID와 개정 번호가 같은 두 합성 프로필에서 잘못된 프로필의 원문 읽기가 0회임을 확인했다. 세션 재개에서 선택한 두 자료 중 변경·삭제를 찾아 예전 인용을 철회했고, 재추가한 파일을 새 원문으로만 승인했다. 전경 선택 순서, 승인 자료 원본 변경 재검사 및 실제 Win32 연결 자료 새로 고침도 통과했다.
- G018은 두 형식에서 계산·채우기 성공/무변경, 취소, 잘못된 범위, 지원 밖 구역, Agent의 범위 밖 명령 및 외부 수정된 원본 보호를 검사했다. 거절 뒤 파일 바이트·리비전·Undo를 대조했다. G059의 실제 쪽 삭제 메뉴, 직접/상속 머리말 서식과 본문 포커스 복원 및 탭 격리도 양형식에서 통과했다.

실제 키·계정·기관망·사용자 프로필 또는 파일을 사용하지 않았다. N035의 재개 검사는 저장소와 인용 세션을 다시 여는 표적이며 프로세스 종료 후 GUI 재개는 별개다.

## 전체 오프라인 회귀

`--release --all-targets --no-fail-fast` 결과는 58개 타깃, 통과 439건, 실패 0건, 기본 제외 29건이며 종료 코드는 0이다. 각 타깃의 최상위 결과를 집계했다. 개별 결과는 `integration-0129-cargo-all.log`와 `integration-0129-cargo-counts.log`, Win32 결과는 `integration-0129-win32-status.log`, PE 확인은 `integration-0129-pe.log`에 기록했다.
