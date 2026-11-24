# NR-09 73쪽 장문 입력과 쪽 경계 선택 치환

제품 기준은 `1fd5fe4f33734d15f6e2a3e500836f4675b60456`이다. 동일 Windows 호스트에서 73쪽 A4 저반복 합성 HWP·HWPX와 같은 생성기의 짧은 컨트롤을 비교한다. 첫 워밍업을 제외하고 형식과 조건별로 창을 다섯 번 새로 열었다. 문서는 부모가 생성 후 다시 열어 검사하며 OS 파일 캐시는 비우지 않는다. 비활성 Win32 데스크톱과 실행별 임시 프로필을 사용한다.

윈도우를 열고 측정 대상 문단을 찾아 경계 앞에 캐럿을 놓는다. 입력 위치는 측정 시간이 시작하기 전에 맞춘다. 첫 작업은 한글 한 글자 입력과 Undo다. 이어 같은 위치에서 Shift+Right로 16개 문자를 선택해 다음 쪽으로 넘어간 뒤, 같은 글자를 입력해 선택을 치환하고 Undo한다. 선택은 한 문단 안에서 쪽 경계를 넘는다. 같은 HWND에서 각 키의 페인트를 완료한 뒤 다음 키를 보낸다. 입력과 Undo 후 본문 및 표시 쪽·캐럿의 정합성을 확인하고, 원본 파일은 전체 실행 뒤 바이트로 대조한다.

`dispatch`는 `WM_CHAR` 동기 처리, `frame`은 입력 메시지 전달부터 HWND 강제 페인트 완료까지다. `paint`는 각 시도의 프레임 시간에서 해당 시도의 메시지 처리 시간을 뺀 값이다. `shift_frame`은 Shift+Right 16회와 각각의 페인트를 합산한다. Undo는 `WM_COMMAND`부터 프레임까지다. 진단용 첫 창에서는 `GetUpdateRect`로 강제 리페인트 전 update region의 경계 사각형을 기록한다. 내부 레이아웃 호출 수와 DWM 화면 표시 완료 시점은 이 하니스에서 계측하지 않는다.

래퍼의 `replace_body_scalars`는 선택 치환에서 삭제 후 삽입을 호출한다. 고정 엔진 소스를 보면 두 네이티브 본문 경로는 각각 문단 리플로, 구역 위치 갱신과 필요 시 페이지 나누기를 실행한다. 이는 소스에서 확인한 진입 범위다. 매번 다시 배치한 내부 쪽 수는 측정값으로 간주할 수 없다. 앱의 `page_after_caret`은 편집 후 캐럿 쪽 하나를 요청하고, 기존 표시 쪽과 같을 때만 그 리비전의 페이지 트리 재사용을 허용한다.

## 재현

Rust 1.93.1, llvm-mingw 20261117, Windows x64 GNU 잠금 릴리스로 빌드했다. 준비 엔진 ID는 `51a97fdb577378f1`, 매니페스트 SHA-256은 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`이다. 매니페스트와 현재 엔진 패치 254개의 이름과 SHA-256을 대조했다. Cargo.lock SHA-256은 `3e3ab438f314a51d964e19a6333508a05d18d512889da6c8c2a759a5c4a5d2eb`이다.

기존 오프라인 캐시를 worktree에 복사하고 도구 경로를 설정한다. 실행 스크립트는 장문·컨트롤·컨트롤·장문 순으로 동일 바이너리를 실행하며 시스템 CPU와 시작·종료 시점의 빌드 프로세스 수를 기록한다. 아래 타깃 경로는 이전 로컬 벤치의 격리 캐시를 재사용한다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'build/rhwp-wrap/nr-09-task-12/b138a0c8/target'
git apply --unidiff-zero docs/evidence/native-rust/nr-09-1fd5fe4f-edit-timing.patch
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked --release --target x86_64-pc-windows-gnu --jobs 2 --bin jueony-editor-native --features native-window-performance,native-isolated-desktop-tests --no-run
./docs/evidence/native-rust/nr-09-1fd5fe4f-edit-run.ps1 -Binary $cargoReportedTestBinary
git apply --reverse --unidiff-zero docs/evidence/native-rust/nr-09-1fd5fe4f-edit-timing.patch
```

## 2026-11-25 Windows 실행

오프라인 릴리스 시험 빌드와 네 실행이 모두 종료 코드 0이었다. 장문은 33번 문단(0부터)의 37→38쪽, 4쪽 컨트롤은 3번 문단의 3→4쪽을 선택했다. 두 형식 모두 입력·Undo 후 대상 문단의 텍스트와 표시 쪽의 캐럿을 검증했으며 원본 바이트는 유지됐다. 장문 입력 해시는 [이전 73쪽 증거](nr-09-b138a0c8-tail-navigation.md)와 동일했다. 컨트롤 HWP SHA-256은 `a2abe95e5ec2d789729392d40ff042e7f5c7f311eac462ced6156f2baa0adefd`, HWPX는 `2cdb9ef33112ab2c3695939b4d64235fbcfdfb85827957a812b2c0394d514d6c`이다.

| 실행·형식 | CPU · 빌드 프로세스 시작→종료 | 단일 입력 | Shift 16회 | 선택 치환 | 치환 Undo |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 장문 HWP | 81.99% · 10→8 | 359.981 | 267.170 | 578.241 | 365.660 |
| 1 장문 HWPX | 81.99% · 10→8 | 226.916 | 238.061 | 395.131 | 311.580 |
| 2 컨트롤 HWP | 69.81% · 8→6 | 31.421 | 101.839 | 61.477 | 25.177 |
| 2 컨트롤 HWPX | 69.81% · 8→6 | 64.403 | 163.285 | 103.029 | 48.247 |
| 3 컨트롤 HWP | 71.78% · 6→7 | 28.853 | 86.561 | 54.732 | 24.666 |
| 3 컨트롤 HWPX | 71.78% · 6→7 | 69.529 | 190.699 | 132.907 | 65.641 |
| 4 장문 HWP | 74.95% · 7→6 | 300.416 | 167.851 | 447.366 | 279.025 |
| 4 장문 HWPX | 74.95% · 7→6 | 206.696 | 150.396 | 350.866 | 259.383 |

단위는 프레임까지의 p50(ms)이다. 장문 선택 치환의 메시지 처리 p50은 338.634–565.816ms, 이후 페인트는 9.662–14.973ms였다. 입력과 Undo의 update region은 모두 전체 1034×761 클라이언트였다. 치환 직전 표시 쪽은 38쪽이고, 입력과 Undo 뒤에는 37쪽이었다. 장문·컨트롤의 총 쪽 수는 각 진단 샘플에서 유지됐다.

공용 빌드 부하가 달라 전용 호스트의 절대 시간으로 사용할 수 없다. 두 장문 실행 모두 컨트롤보다 느렸으며, 지연은 주로 페인트 전 동기 경로에서 발생했다. 이 경계에는 히스토리 스냅샷, 모델 편집, 캐럿과 페이지 투영이 함께 들어간다. 삭제·삽입을 합치거나 redraw 범위를 좁힐 때 Undo 및 캐시 정확성을 유지한다는 근거가 부족해 제품 수정은 적용하지 않았다. 저부하 대조와 물리 IME는 미실행이다.

원시 로그 폴더는 `build/rhwp-wrap/nr-09-task-12/b138a0c8/edit-c60bfdd543a44165b026e0e86ae06b30`이다. 빌드·실행 요약은 상위 폴더의 `1fd5fe4f-retry-build.log`와 `1fd5fe4f-edit-launch.log`에 있다.

| 산출물 | SHA-256 |
| --- | --- |
| 시험 바이너리 | `fc0a294abc39938be2cc115f9792d9de5275f3e8ca0ceea851e03de0bd63836f` |
| `edit-1-long.log` | `b52d7e01734a6bec31035d449d8452c0354b7c35fff7e55dc679d9cba5f2945e` |
| `edit-2-control.log` | `e1b05e4421cfff2fed11450d7bb874232b1f89317df54fe666f41d33ce7adc71` |
| `edit-3-control.log` | `aff27b42121f5d82d32c31616e8e20e6c709c13af1483e0af0f9ef56eb50e7b4` |
| `edit-4-long.log` | `969163b33bd6310072551751829541b14d0f944e426f15aa9604c21eddc06f1f` |
