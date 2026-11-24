# NR-09 73쪽 편집 및 F3 회귀

기준 커밋은 `62f0c52af28fbc4e73b4b080a58c8b64e01e0910`이다. HWP와 HWPX의 73쪽 한글 A4 저반복 합성 문서에서 첫 쪽과 후반 쪽을 검사한다. 현재 편집 경로는 같은 리비전에서 캐럿 계산이 준비한 쪽 트리를 재사용한다. 대조군은 같은 바이너리에서 편집 직후 캐럿 조회와 표시 쪽 렌더를 각각 호출한다. 분기 스위치는 빌드 스크립트가 무시 경로에 복사한 소스에만 적용한다.

## 재현

Windows x64 GNU, Rust 1.93.1, llvm-mingw 20261117을 사용한다. 준비 엔진의 upstream은 `1a76570e833917d15817415a53c09ad61ab3203f`, 준비 ID는 `51a97fdb577378f1`이다. 현재 엔진 패치 254개와 준비 매니페스트의 이름 및 SHA-256을 대조했다. 준비 매니페스트의 SHA-256은 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`, 앱 Cargo.lock의 SHA-256은 `82d9e5fca9e14478ce5f3648f4a5d3497aa08e87e7956fc1fa75621484934496`이다.

준비 엔진을 `build/rhwp-wrap/pinned-rhwp`에 놓고 오프라인 Cargo 캐시와 도구 경로를 설정한 뒤, worktree 루트에서 실행한다.

```powershell
$run = 'build/rhwp-wrap/nr-09-task-12/regression-62f0c52a'
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) "$run/target"
cargo build --manifest-path apps/editor-native/Cargo.toml --lib --offline --locked --release --target x86_64-pc-windows-gnu --jobs 3
./docs/evidence/native-rust/nr-09-long-window-build.ps1 -OriginalWorkspace $preparedWorkspace -CargoTarget $env:CARGO_TARGET_DIR
./docs/evidence/native-rust/nr-09-long-window-run.ps1 -Binary $printedTestBinary
```

`$preparedWorkspace`는 고정 Windows 도구가 설치된 로컬 경로다. `$printedTestBinary`는 빌드 스크립트가 출력하는 디렉터리의 `current-page-window.exe` 경로다. 각 실행은 새 비활성 Win32 데스크톱과 임시 프로필을 사용한다. 형식별로 부모가 합성 입력을 작성·재개방하고 자식 프로세스가 진단 창 한 번, 워밍업 창 한 번, 측정 창 다섯 번을 순차 실행한다. 파일 캐시를 비우지 않는다. 측정 순서는 끔·켬·켬·끔이다.

편집 시간은 커밋된 한글 한 글자의 `WM_CHAR` 전달부터 강제 `WM_PAINT`가 완료될 때까지다. F3 시간은 같은 창의 첫/후반 쪽 편집이 모두 끝난 뒤, 단어 안에 캐럿을 둔 상태에서 F3 키 전달부터 강제 페인트 완료까지다. 진단 창에서는 편집 후 Undo/Redo 텍스트와 캐럿 바이트·쪽·좌표, F3 선택 범위와 캐럿, Esc 해제, Direct2D 클라이언트의 4픽셀 간격 RGB 격자, 입력 원본의 바이트 불변성을 대조한다. CPU는 실행 전체의 시스템 틱으로 계산하고 빌드 프로세스 수는 각 실행 양 끝에서만 센다.

비교 범위는 합성 문서, 자동화 키 메시지와 표적 HWND다. 물리 IME, 실제 사용자의 문서·프로필, 한컴오피스 비교는 범위 밖이다.

## 이전 측정 기준

`a4d65fa7:docs/evidence/native-rust/nr-09-task-12-edit-cost.md`의 저반복 73쪽 HWND 측정은 끔→켬 한 순서였고 헤드리스 실행이 겹쳤다. 편집→프레임 p50은 HWP 첫 쪽 184.771→148.398 ms, 후반 148.453→113.169 ms, HWPX 첫 쪽 129.484→103.777 ms, 후반 131.636→99.390 ms였다. 당시 입력 SHA-256은 HWP `cf2bdd3e4bd29609ee671195d0fbc3b2499546f5e7ee0f66758ff5a111c3742c`, HWPX `36799e894362493e897943e7b4b2bd846af1eb820ab7e4500fe2f2ce51644251`이었다. F3 시간은 이번에 새로 잰다.

## 고부하 교차 실행

2026-11-24 17:14 KST에 시작했다. Windows 빌드 26200, x86-64 AMD 논리 CPU 12개, HWND 클라이언트 1034×761, 96 DPI였다. 같은 테스트 바이너리의 네 실행에서 입력 두 개가 이전과 바이트 단위로 같은 SHA-256을 냈다. HWP는 274,944바이트이며 HWPX는 293,845바이트다.

아래는 실행별 다섯 번의 p50(ms)이다. 각 로그는 최소·p50·p95·최대를 보존한다.

| 형식·쪽 | 편집 끔 1 | 편집 켬 2 | 편집 켬 3 | 편집 끔 4 | F3 끔 1 | F3 켬 2 | F3 켬 3 | F3 끔 4 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| HWP 1 | 372.196 | 580.648 | 368.226 | 474.723 | 14.353 | 18.931 | 18.734 | 33.191 |
| HWP 73 | 314.381 | 349.102 | 266.017 | 412.367 | 13.035 | 44.993 | 35.494 | 28.490 |
| HWPX 1 | 290.857 | 238.250 | 261.964 | 297.488 | 20.719 | 20.575 | 28.886 | 15.370 |
| HWPX 73 | 300.737 | 256.675 | 256.200 | 304.552 | 18.591 | 19.275 | 40.326 | 16.874 |

시스템 CPU 사용률은 순서대로 97.61%, 99.94%, 99.87%, 99.98%였다. 빌드 프로세스 시작→종료 집계는 4→8, 8→8, 8→10, 10→8이었다. 켬에서 편집 p50이 8쌍 중 6쌍에서 11.9–35.5% 낮았고 앞 순서의 HWP 2쌍에서는 11.0–56.0% 높았다. F3 p50은 13.035–44.993ms였다. HWP 첫 쪽의 켬 중앙값이 두 실행에서 368.226ms와 580.648ms로 갈릴 만큼 변동이 컸다. 이 실행만으로 이전 절대 시간 대비 제품 회귀나 F3 성능 차이의 원인을 판정할 수 없다.

## 낮은 부하에서 재실행

17:24 KST에 같은 바이너리로 재실행했다. 직전 5초 CPU 관측은 13.29%, 11.39%, 8.54%였으며 컴파일러 프로세스가 관측되지 않았다. 두 Cargo 프로세스는 첫 실행 중 종료됐다. 실행 전체 CPU는 13.07%, 6.44%, 9.60%, 4.63%, 빌드 프로세스는 2→0, 0→0, 0→0, 0→0이었다. 중간의 단기 동시 실행 여부까지는 판정할 수 없다.

| 형식·쪽 | 편집 끔 1 | 편집 켬 2 | 편집 켬 3 | 편집 끔 4 | F3 끔 1 | F3 켬 2 | F3 켬 3 | F3 끔 4 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| HWP 1 | 197.346 | 147.182 | 146.404 | 170.528 | 5.920 | 6.710 | 5.792 | 5.519 |
| HWP 73 | 157.231 | 111.882 | 111.716 | 137.946 | 5.818 | 5.696 | 5.963 | 5.657 |
| HWPX 1 | 127.374 | 100.981 | 99.769 | 128.717 | 5.817 | 6.004 | 5.766 | 5.982 |
| HWPX 73 | 127.447 | 99.812 | 101.627 | 127.135 | 5.616 | 5.099 | 5.457 | 5.676 |

단위는 ms이며 각 조건의 p50이다. 끔 1 대 켬 2, 끔 4 대 켬 3의 편집 8쌍 모두에서 켬 p50이 14.15–28.84% 낮았다. 켬 편집 p50은 양 형식에서 이전 73쪽의 잠정 절대 시간과 근접했다. F3 p50은 전체 5.099–6.710ms였고, 캐시 모드에 따른 일관된 방향은 관측되지 않았다. 낮은 부하의 교차 실행 4개와 별도 표적 검사 3개가 모두 정상 종료했다. 기능 증거 28개가 네 실행에서 정확히 일치했으며, 고부하 실행의 증거와도 일치했다. 관측한 범위에서 제품 수정이 필요한 결함은 확인하지 못했다.

`73-page-window-ce22621b0205439f91f6f6af93340131/measure-08750773f9ca4a8b957eb9741f4340d5`에 원시 로그가 있다. 같은 상위 디렉터리의 `measurement-quieter.log` SHA-256은 `6aa09882d6828c47ca12acc6aacb14f09165962871a6776c2a00462e2696fbc2`이다.

| 저부하 로그·실행 ID | SHA-256 |
| --- | --- |
| `window-1-off.log` · `zcUcXJ` | `7bd1ef19124afeeebc69630a899dfcbc9c639054ce1174782554a691fe95724c` |
| `window-2-on.log` · `ujKXZD` | `d77e68b8bb36e195e6a69f24155f8cb156b4efbfec085f23acc60ea219de94e5` |
| `window-3-on.log` · `KhLE7Q` | `85a4625a594ac319e05322546bccf33cb96bd24768ab0a61ba93b91573c848e3` |
| `window-4-off.log` · `WmwtKk` | `0671dcd28d1582a7dbc50a69742d93d0db500edde82db129fc843424f6f5fa9d` |

## 기능 회귀와 실행 기록

오프라인 잠금 release 라이브러리 빌드와 표적 Win32 바이너리 빌드는 종료 코드 0이었다. 아래 교차 실행 4개도 모두 종료 코드 0이었다. 실제 창 56개가 모두 정상 파괴됐다. 켬·끔의 입력 및 원본 불변 4건, 편집과 Undo/Redo 캐럿 12건, F3 선택 위치와 캐럿 4건, 선택·해제 프레임 8건이 네 실행에서 정확히 일치했다. 프레임당 RGB 표본은 49,020개였다. F3 선택색 표본은 1쪽 4개와 73쪽 15개였고 Esc 이후에는 둘 다 0개였다. 같은 바이너리의 캐시 켬 모드에서 기존 F3 단어·문장 선택 및 구역 경계, 책갈피 탐색·탭 격리·히스토리, 양 형식의 바탕쪽·이웃 쪽 유지 검사 각 1건도 통과했다.

예비 하니스는 Undo/Redo의 현재 위치 유지·보정 계약과 Direct2D의 본문 RGB를 잘못 가정해 중단됐다. 하니스는 기존 히스토리 캐럿 규칙과 실제 선택 브러시로 수정했고 예비 실행 시간은 집계에서 제외했다. 제품 소스 변경은 없었다.

하니스 커밋은 `1b1289aa8e6a952edd79cc2ab257d8cdf79ba8d3`이다. 무시 경로 `build/rhwp-wrap/nr-09-task-12/73-page-window-ce22621b0205439f91f6f6af93340131/measure-584e54cd0c634660b157444adbd9bb21`에 고부하 원시 로그가 있다. 같은 상위 디렉터리의 `measurement-launch.log`는 부하와 종료 코드를 담는다.

| 산출물·실행 ID | SHA-256 |
| --- | --- |
| `current-page-window.exe` | `3329053f6a9b7b4104e2ae8ee4394cc776884c3f8c41b72af909d6d0fff43095` |
| `regression-62f0c52a/cargo-lib.log` | `776d27557520ec699d358a6f48ea97dfff913a3c0f5b73bb982e5f5363c021775` |
| `regression-62f0c52a/window-launch-build-pixels.log` | `d66c1dc03f090443afa09b5e6124382f98ea0e21e94a7afeef29e765ea11df6b` |
| `window-1-off.log` · `32ymnx` | `6431459e180940a7594547e678cc16f9fc3bc0969b6743fcc560c2abdcd5b6b1` |
| `window-2-on.log` · `cTYNjs` | `1c09b1fc00c765ab7be216df4b98be3c40f85357b921e3d1fa90c81b671b3e26` |
| `window-3-on.log` · `Hd2uFs` | `41759316f58b66b0228e8adbe9a9a456b4a195e438ae2cfe7a0063abc4e92bdb` |
| `window-4-off.log` · `Bp6YVs` | `11b5fb2a2ad73a92c9beffe84f8bbb518f36d653640534a3bca085f548324b1a` |
| `native_f3_and_ctrl_delete_respect_body_section_boundaries.log` | `45a45d02cf465af60e08d70bc8de412be74944bf5af8ef75e268881403cc5ea7` |
| `native_point_bookmark_navigation_and_history_isolate_tabs.log` | `fe90299b77db16ffaef1f2acc3972d2bb7c1b5a702c76be8aa99ef6b9f832751` |
| `solid_background_menu_preserves_master_and_neighbor_in_both_formats.log` | `2f368001289d1d2e7d8fa84464af0e287dde8ac0c9a0ae1092759d724d92aaaa` |
