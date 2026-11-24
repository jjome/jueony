# NR-09 73쪽 편집 동기 구간 분해

기준은 `a9741abaf109d03f29804e6949d8295a74478a87`이다. [이전 73쪽 비교](nr-09-1fd5fe4f-edit-scope.md)에서 장문 치환은 351–578ms, 메시지 뒤 페인트는 10–15ms였다. 당시 공유 CPU 부하는 69.81–81.99%였다. 이 계측은 같은 73쪽 및 4쪽 합성 HWP/HWPX 입력과 실 HWND의 한글 입력·Shift 선택·Undo 검사를 사용한다.

- `history_snapshot`과 `rollback_snapshot`은 각각 Undo 히스토리와 원자 편집 실패 복구를 위한 네이티브 스냅샷 생성이다.
- `insert_text_at_caret_native_layout` 및 `delete_text_native_layout`은 문단 리플로 시작부터 구역 위치 계산, 재조판 및 필요 시 페이지 나누기 호출이 끝날 때까지다. 반복 수렴 구간은 키 입력별로 합산한다.
- `caret`는 수정 이후 캐럿 조회, `projection`은 그 뒤 표시 쪽 투영이다. `reuse`는 기존 쪽과 캐럿 쪽이 같아 기존 캐시 재사용 경로를 요청했는지를 나타낸다.

Rust 1.93.1, Windows GNU 릴리스와 llvm-mingw 20261117을 사용한다. 고정 엔진 ID `51a97fdb577378f1` 및 준비 매니페스트 SHA-256 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`의 패치 이름·내용 254개를 기준 소스와 대조했다. 계측 소스는 기준 커밋을 내보낸 별도 무시 경로에서만 생성한다.

```powershell
$scratch = Join-Path (Get-Location) 'build/rhwp-wrap/nr09-phases'
$source = ./docs/evidence/native-rust/nr-09-a9741aba-phase-probe.ps1 -Scratch $scratch
$env:CARGO_TARGET_DIR = Join-Path $scratch 'target'
cargo test --manifest-path "$source/apps/editor-native/Cargo.toml" --offline --locked --release --target x86_64-pc-windows-gnu --bin jueony-editor-native --features native-window-performance,native-isolated-desktop-tests --no-run
./docs/evidence/native-rust/nr-09-1fd5fe4f-edit-run.ps1 -Binary $isolatedTestBinary
./docs/evidence/native-rust/nr-09-a9741aba-phase-summary.ps1 -Log $singleRunLog
```

기존 실행기가 기대하는 `build/rhwp-wrap/nr-09-task-12/b138a0c8` 아래에 시험 바이너리를 복사해 `$isolatedTestBinary`로 지정한다. 고정 도구 경로, 복사한 오프라인 Cargo 캐시와 준비 엔진이 필요하다. 로그 출력과 타이머 비용이 있으므로 위상 계측 바이너리의 전체 지연을 일반 제품 릴리스의 개선률로 해석할 수 없다. UI 강제 페인트 완료는 모니터 표시 시점과 별개다.

## 첫 교차 실행

오프라인 릴리스 빌드와 장문·컨트롤·컨트롤·장문 실행 4회가 종료 코드 0이었다. 시스템 CPU는 30.53%, 63.22%, 52.83%, 65.75%, 빌드 프로세스 수는 1→4, 4→1, 1→0, 0→1이었다. 같은 73쪽 입력의 SHA-256, 원본 바이트, 37→38쪽 Shift 선택, 한글 치환과 Undo 이후 문단·캐럿·페인트를 확인했다.

아래는 장문 두 실행에서 얻은 위상별 p50의 범위(ms)다. 열별 중앙값은 따로 구했다.

| 형식·동작 | 히스토리 / 복구 스냅샷 | 삭제 레이아웃 | 삽입 레이아웃 | 캐럿 | 쪽 투영 |
| --- | ---: | ---: | ---: | ---: | ---: |
| HWP 단일 입력 | 0.465–0.586 / 0.582–0.592 | — | 121.831–128.910 | 58.136–66.846 | 0.039–0.044 |
| HWP 선택 치환 | 0.397–0.462 / 0.319–0.395 | 126.229–132.423 | 79.330–94.108 | 58.699–67.501 | 29.402–36.442 |
| HWPX 단일 입력 | 0.512–0.522 / 0.631–0.749 | — | 95.580–144.559 | 91.050–120.259 | 0.073–0.076 |
| HWPX 선택 치환 | 0.359–0.422 / 0.314–0.334 | 79.133–168.619 | 73.480–154.408 | 62.168–126.321 | 31.440–57.668 |

4쪽 컨트롤에서 삭제 레이아웃 p50은 5.084–13.616ms, 삽입은 5.325–15.181ms였다. 컨트롤 HWPX의 서로 다른 실행에서는 치환 캐럿이 26.516–58.666ms, 쪽 투영은 28.397–65.301ms로 변했다. 시스템 전체 CPU 평균만으로 개별 시도의 스케줄링 영향을 제거할 수 없다.

두 형식에서 반복된 큰 비용은 치환의 삭제·삽입 레이아웃과 캐럿 조회였다. 스냅샷은 각 1ms 미만이었다. 편집 뒤 다른 쪽으로 이동하는 경우에 기존과 동일하게 재사용 조건이 거짓이어서 재투영 비용이 더 생겼다. 삭제·삽입 레이아웃을 합치는 변경은 엔진 편집 계약을 건드리며, 다른 쪽 재사용의 정합성은 이 계측만으로 입증할 수 없다. 제품 패치는 적용하지 않았다.

같은 바이너리에서 D2D HWND 타깃 복구(2,902 픽셀 일치)와 HWP/HWPX F3·구역 경계 회귀도 각각 통과했다. 물리 IME는 미실행이다.

부하가 줄어드는 시점을 기대해 같은 바이너리로 교차 실행을 한 차례 더 수행했다. 네 실행 모두 통과했으나 CPU는 62.34%, 96.72%, 98.54%, 99.97%였고 빌드 프로세스는 7→7, 7→9, 9→13, 13→20이었다. 따라서 무경합 대조에는 쓰지 않았다. 원시 로그는 `build/rhwp-wrap/nr-09-task-12/b138a0c8/edit-3189f8736ccc44fba35d4fa4a2ae1f6b`이며 `second-run.log`의 SHA-256은 `9c41f2ba8345ef028c9ac951b76141b0d6141fce5aaa2611683f3ab393dfd1ea`다.

원본 로그는 `build/rhwp-wrap/nr-09-task-12/b138a0c8/edit-26e8d9d79d6d4bdebc77ec9ca72f1c7d`에 있다. `build/rhwp-wrap/nr09-phases`에는 빌드·실행·별도 회귀 로그가 있다.

| 산출물 | SHA-256 |
| --- | --- |
| `phases.exe` | `8d855304744711575e550e0e0f28bfc493c2f1350dd8690dca46bb31a4be95e6` |
| `build.log` | `6d965cf997ac007df07afd83111912946314944d9fae1a7b8f0f929d0ea4aabd` |
| `run.log` | `6bec5c4f3ff6a34acd67e0ea0587eb0521053f07935888cdc3bd0b979960b3a3` |
| `edit-1-long.log` | `b297bfef2c4674a8b1c56602ddb3e8e91e17fa1aedfe913b8e8cdc55531b3c3f` |
| `edit-2-control.log` | `2d1520106a8f0cac2026087a03f8cea7b7aad05e672ce93a0e2ed7e5504a660a` |
| `edit-3-control.log` | `f1da1b32f9ee376da1479845fa3b65780506b7e32bde3d71c5a4befc5cfd9477` |
| `edit-4-long.log` | `828f7aae2c52c6a7eb8c7058aec7023c3f59e3df78267ec291374d7300b9fa52` |
