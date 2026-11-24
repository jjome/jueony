# NR-09 73쪽 HWND 쪽 경계 Undo

검수 기준은 `c3a3efbd3335d2613b5775719bcba6f52cc4d00a`다. 기존 격리 소스 경로에 기준의 앱·래퍼를 다시 내보내고, 준비 엔진 `51a97fdb577378f1`과 이전 위상 측정의 계측 엔진 및 빌드 캐시를 재사용했다. 두 모드는 같은 오프라인 Windows GNU 릴리스 시험 바이너리를 사용한다. 준비 엔진 패치 목록과 제품 파일에는 변경을 넣지 않는다.

실 HWND에서 37→38쪽 Shift+Right 선택을 한글로 치환한 뒤 Ctrl+PageDown으로 38쪽을 표시한다. 타이머는 Undo 명령 전달부터 강제 페인트 완료까지다. 성공한 캐럿이 37쪽을 가리킬 때 대조 모드는 트리를 새로 만들고 실험 모드는 기존 슬롯의 트리를 요청한다. 같은 쪽과 캐럿 실패의 처리는 그대로다. 진단 창은 Undo의 문단과 캐럿 및 표시 쪽 내용을 확인하고, 복원 화면에서 RGB 격자 지문을 낸다. 복원본은 합성 임시 경로에 저장 후 다시 연다. 원본은 하니스가 바이트로 대조한다.

```powershell
./docs/evidence/native-rust/nr-09-c3a3efbd-hwnd-prepare.ps1 -Source build/rhwp-wrap/nr09-phases/source
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'build/rhwp-wrap/nr09-phases/target'
cargo test --manifest-path build/rhwp-wrap/nr09-phases/source/apps/editor-native/Cargo.toml --offline --locked --release --target x86_64-pc-windows-gnu --jobs 2 --bin jueony-editor-native --features native-window-performance,native-isolated-desktop-tests --no-run
./docs/evidence/native-rust/nr-09-c3a3efbd-hwnd-run.ps1 -Binary $isolatedTestBinary
```

기존 Rust 1.93.1, llvm-mingw 20261117, 오프라인 Cargo 캐시를 사용한다. 시험 바이너리를 `build/rhwp-wrap/nr-09-task-12/b138a0c8` 아래에 복사해 실행기에 넘긴다. 실행기는 강제→재사용→재사용→강제 순이며, 실행마다 비활성 데스크톱과 임시 로컬 프로필을 만든다. 측정은 형식별 워밍업 겸 진단 창 1회와 새 HWND 5회다. p95는 이 표본 크기의 최댓값이며 DWM 화면 표시 지연은 계측 범위 밖이다. 같은 엔진 계측 출력의 영향은 두 모드에 공통이고, 실제 제품 바이너리의 절대 응답 시간과는 구별한다.

## 관측 결과

오프라인 빌드와 HWND 교차 실행 4회는 종료 코드 0이었다. 73쪽 합성 HWP/HWPX의 입력 해시는 이전 시험과 같았다. 실제 Shift 선택의 시작·끝 바이트와 38쪽 도달, Undo 이후 선택 해제·본문 복원 및 37쪽 복귀를 검사했다. 네 실행의 원본·캐럿·표시 쪽 투영·픽셀·저장 지문 10개가 일치했다. Undo 캐럿은 37쪽의 바이트 5552, 좌표·높이는 607.4 / 986.3 / 13.3이었다. 복원 창의 RGB 표본 49,020개가 일치했고 선택색 표본은 0개였다. 두 형식의 Undo 저장 결과를 다시 열어 73쪽과 대상 문단을 확인했다. HWPX Undo 저장 바이트는 두 모드에서 일치했으며 원본 HWPX의 해시와는 달랐다. 원본 파일은 양 형식 모두 변경되지 않았다.

| 순서 | CPU · 빌드 프로세스 시작→종료 | HWP p50 / p95 (ms) | HWPX p50 / p95 (ms) |
| --- | --- | ---: | ---: |
| 강제 1 | 90.77% · 11→5 | 439.211 / 508.868 | 274.559 / 317.087 |
| 재사용 2 | 80.29% · 5→13 | 257.868 / 286.989 | 416.920 / 463.757 |
| 재사용 3 | 87.55% · 13→8 | 378.143 / 427.820 | 264.042 / 308.708 |
| 강제 4 | 71.57% · 8→3 | 364.825 / 561.281 | 275.036 / 354.768 |

HWP는 앞쪽 쌍에서 중앙값이 내려가고 뒤쪽 쌍에서 올라갔다. HWPX는 반대 방향이었다. p95도 두 형식에 일관된 개선을 보이지 않았다. CPU 71.57–90.77%와 가변 공용 빌드 부하에서 유의미한 프레임 개선을 확정할 수 없어 제품 후보를 보류했다. 저부하 재실행, 물리 IME, Redo의 실 HWND와 전체 73쪽 투영 대조는 미실행이다.

원본 로그 위치는 `build/rhwp-wrap/nr-09-task-12/b138a0c8/edit-f5a13944144f4da891490e20d13817da`다. 바이너리 SHA-256은 `82d2008047c3ad0dd331be46fcd51110666ab637b76fa2b5110f9cacd02a556e`, `build/rhwp-wrap/nr09-phases/c3-hwnd-run.log` SHA-256은 `b5d5301b4af9cf3ec98725392312881f1461b7e0bfe98a2e47d1d6ebc44a45c8`이다.
