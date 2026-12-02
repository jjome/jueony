# Jueony 네이티브 Rust 편집기 인계 (2026-12-02)

이 문서는 이 작업을 처음 이어받는 사람이나 다른 LLM을 위한 인계서다. 앞의 대화나 세션을 몰라도 이 문서만 보고 이어갈 수 있게 썼다.

## 1. 지금 상태

- **저장소:** `github.com/jjome/jueony`(공개). 기준 브랜치는 `main`이다. 2026-12-02에 병렬 작업 결과를 모두 합쳐 push했다(`626cf7c4d`).
- **만드는 것:** HWP·HWPX 문서를 여는 Windows 네이티브 Rust 편집기다. 이전 편집기를 대체하며, 기능 이관 체크리스트 246개 작업 행을 따른다.
- **진행률:** [진행 체크리스트](native-rust-progress.md) 기준이다.

  | 열 | 완료 | 전체 |
  | --- | ---: | ---: |
  | 구현 | 236 | 246 |
  | 검증 | 232 | 246 |
  | Agent 연결 | 115 | 121 |

- **남은 일:**
  - 코드와 시험으로 끝낼 수 있는 것은 G022 검증 하나다(4.1절).
  - 나머지는 외부 환경이 필요한 확인이다. 실제 계정, 실제 기관 양식, 한글 2024, 스크린리더 같은 것들이다(4.2절).

## 2. 저장소 구조와 기준 문서

| 경로 | 내용 |
| --- | --- |
| `apps/editor-native/` | 편집기 앱. Rust 2024판. Win32 창, 메뉴, 모델 Agent, 저장·복구 |
| `engine/rhwp-wrap/` | 문서 엔진 래퍼. **Rust 2021판**이라 `let` chain을 쓸 수 없다 |
| `engine/patches/*.patch` | 고정한 rhwp 엔진(`upstream/rhwp-source`, 커밋 `1a76570e`)에 이름 순서대로 얹는 패치 281개 |
| `docs/148-native-rust-architecture.md` | 설계 |
| `docs/149-native-rust-work-plan.md` | 작업 계획, 완료 기준, "사용자 동작별 완료 기록" |
| `docs/native-rust-migration.csv` | 체크리스트 원본. `kind=TASK` 행 246개 |
| `docs/native-rust-work-status.csv` | 작업 묶음 NR-01~NR-26의 상태 |
| `docs/native-rust-progress.md` | 위 두 CSV에서 다시 그린 진행표. 손으로 고치지 않는다 |
| `docs/native-rust-work/nr-XX.md` | 작업 묶음별 노트. 진행표 스크립트가 일부를 다시 쓴다 |
| `docs/evidence/native-rust/` | 회차별 시험 근거. 최근 기록은 `integration-round19~26-*.md` |
| `scripts/native-verification/change-impact-map.json` | 모든 시험 대상을 모듈 묶음에 배정한 지도. 빠지면 R15 시험이 실패한다 |
| `scripts/native-verification/windows-local/` | 이 PC에서 체크·시험을 돌리는 보조 스크립트(5절) |

체크리스트 CSV의 열은 다음과 같다.

- `native_implementation`, `native_verification`: `DONE`, `PARTIAL`, `PLANNED`, `NOT_RUN`
- `native_agent`: `CONNECTED`, `PARTIAL`, `PLANNED`, `NA`
- `native_evidence`: 근거 링크를 ` · `로 이어 붙인다

## 3. 완료 판정 규칙

1. 한 항목을 `DONE`이나 `CONNECTED`로 바꾸려면 **같은 커밋**에서 세 단계 시험을 모두 돌려야 한다.
   - 래퍼
   - 편집기 Win32 기능(`--features model-loopback-tests,native-isolated-desktop-tests`)
   - 편집기 기본 기능
2. 세 단계에서 그 항목의 시험이 모두 통과하고 실패가 없어야 한다.
   - 항목의 시험은 함수 이름이 `<ID 소문자>_`로 시작한다. 예: `g120_...`.
   - 이름이 다른 관련 시험이 있으면 그것도 본다. G022의 경우 `native_equation_inspector_...`, `native_selected_png_resize_...`가 그렇다.
3. **한글 2024 설치본 대조는 완료 기준에서 뺐다.** 사용자가 2026-12-01에 결정했고, 나중에 전체를 한 번에 확인한다.
   - 근거에는 "한글 2024 대조 후속"이라고 적는다.
4. 실제 계정, 기관 양식 원본, 기관 PC, 실제 스크린리더, 실제 임베딩 모델이 필요한 확인도 후속이다. 그 부분 때문에 `PARTIAL`로 남은 항목은 억지로 `DONE`으로 바꾸지 않는다.
5. 결과를 기록할 때 할 일:
   - 근거 문서 `docs/evidence/native-rust/integration-roundNN-YYYYMMDD.md`를 쓴다.
   - CSV 해당 행만 바꾼다.
   - 진행표를 다시 그린다(8절).

## 4. 남은 일

### 4.1 바로 할 일

1. **main 끝에서 전체 회차를 한 번 돌린다.** 순서는 체크 → 래퍼 → 편집기 Win32 → 편집기 기본이다(5절).
   - 마지막 제품 수정 `b35ac1e0d`는 아직 타입 체크도 시험도 하지 않았다. 다른 문서를 열면 이전 문서의 수식·그림·글상자·사각형 선택을 해제하는 수정이다.
2. 다음 두 시험은 27차에서 붙여넣기 단계에서 실패했다. `b35ac1e0d`가 그 원인을 고친 것으로 본다.
   - `window::window_tabs_test::window_table_caption_test::g022_equation_properties_show_script_and_bounds_read_only_in_both_formats`
   - `...::native_equation_inspector_picks_visible_body_bounds_and_preserves_both_formats`

   G022의 세 시험이 모두 통과하면 G022 검증과 NR-15 검증을 `DONE`으로 바꾼다. 셋째 시험 `native_selected_png_resize_modal_recovers_both_formats`는 27차에서 이미 통과했다.
3. 선택 사항: `claude/main-uncommitted-20261202` 브랜치에만 남은 두 문장이 있다. 넣을지는 사용자에게 묻는다.
   - `docs/native-rust-work/nr-07.md`: "현재 완료 범위는 가상 프린터 출력까지이며, 물리 인쇄는 후속 환경 검증으로 이관했다."
   - `docs/native-rust-work/nr-09.md`: "레거시 편집기 성능 비교는 후속 환경 검증으로 이관했다."

   같은 뜻은 `149-native-rust-work-plan.md`의 "후속 환경 검증" 절에 이미 있다. 그 브랜치의 나머지 내용은 main보다 오래된 것이다.

### 4.2 외부 환경이 필요한 일

| ID | 작업 | 상태 | 필요한 것 |
| --- | --- | --- | --- |
| N020 | NR-16 | 검증 부분 | 실제 한글 대화상자 활성화 오류 재현 환경, 스크린리더 |
| N021 | NR-16 | 검증 부분 | 본문·표·특수 영역 전체 단축키의 실제 스크린리더 확인 |
| N023 | NR-16 | 검증 부분 | 실제 큰 DPI·배율·좁은 화면 장비와 스크린리더 |
| N024 | NR-20 | 구현 계획 | 브라우저 인증 링크 기반 실제 계정 연결 |
| N025 | NR-20 | 구현 계획 | 실제 GPT 계정·모델 호출 |
| N026 | NR-20 | 구현 계획 | 실제 Claude 계정 회귀·오류 |
| N027 | NR-20 | 구현 계획 | 실제 Gemini 계정·모델 호출 |
| N028 | NR-20 | 구현 계획 | 기관 HyperCLOVA endpoint·권한·망 |
| N037 | NR-22 | 부분 | 실제 모델로 근거·인용·prompt injection 평가 |
| N040 | NR-23 | 구현·검증 부분, Agent 연결됨 | 실제 기관 양식·공문 원본 |
| N041 | NR-26 | 부분, 미실행 | 독립 한글에서 복합 코퍼스 일괄 검수 |
| N042 | NR-07 | 부분 | 한글·Jueony 인쇄·PDF 조판 비교 |
| N045 | NR-25 | 부분 | 깨끗한 기관 Windows에서 완전 오프라인 실행과 허용 서버 |

이미 `DONE`인 항목에도 외부 확인이 후속으로 남은 것이 있다.

- R15: 같은 엔진 지문으로 하는 한글 비교
- N036: 실제 임베딩 모델 비교
- 이 밖에 한글 2024 대조 전체

## 5. 빌드·시험 환경 (이 Windows PC 기준)

### 5.1 도구와 제약

- **도구:** 저장소의 `.tools`에 있다. git에서 무시되는 폴더다.
  - rustup·cargo, toolchain `1.93.1-x86_64-pc-windows-gnu`
  - llvm-mingw 링커
  - Node `node-v24.22.3-win-x64`
- **빌드 옵션:** 항상 `--offline --locked --target x86_64-pc-windows-gnu`로 빌드한다.
- **없는 것:**
  - **PowerShell 7(`pwsh`)이 없다.** Windows PowerShell 5.1만 있다. 그래서 `scripts/Build-RhwpWrap.ps1`·`Build-DocumentEngine.ps1`(pwsh 필요)을 쓸 수 없고, 5.1에 없는 API(덮어쓰는 `File.Move` 등)도 쓰지 않는다. 시험 코드가 `pwsh.exe`를 띄우면 실패한다.
  - **Python이 없다.** `scripts/render_native_rust_progress.py` 대신 Node 이식판 `windows-local/render-progress.mjs`를 쓴다.
- **SSD 재설정 위험:** 빌드 중에 NVMe SSD가 재설정될 수 있다. 시스템 로그에 `stornvme` 이벤트 129가 남는다.
  - 빌드와 시험은 **한 번에 하나만** 돌린다.
  - `--jobs 2`로 돌리고, 증분 캐시와 디버그 정보를 끈다.
  - 재설정이 감지되면 빌드를 멈춘다. 종료 코드는 9001이다.
  - 사용자가 PCIe 링크 전원 관리(AC)를 꺼 두었다. **계속 꺼 둔다.** 되돌리는 명령은 `powercfg /setacvalueindex SCHEME_CURRENT SUB_PCIEXPRESS ASPM 2; powercfg /setactive SCHEME_CURRENT`인데, 사용자가 요청할 때만 쓴다.
- **명령 실행 방식:** Windows PowerShell 5.1에서 cargo의 stderr가 오류로 바뀌므로 cargo는 `cmd /c`로 감싼다. 긴 빌드는 `Start-Process`로 분리해 돌린다.

### 5.2 작업 폴더

`build/`, `upstream/`, `.tools/`는 git이 무시한다. 그래서 새 worktree에서는 이 폴더들이 없어 빌드가 되지 않는다.

| 폴더 | 상태 |
| --- | --- |
| 기본 작업 폴더 `build/rhwp-wrap/pinned-rhwp` | **오래됐다**(266개 패치). 여기서 빌드하려면 아래 준비본으로 바꿔야 한다 |
| `.claude/worktrees/integration` | 브랜치 `claude/native-integration-20261201`, main보다 merge 커밋 하나 뒤. `build/rhwp-wrap/pinned-rhwp`가 패치 281개 전부 적용된 현재 준비본이다. `build/target-check`에 체크 캐시가 있다 |
| `.claude/worktrees/verify` | 분리 HEAD. 시험을 돌리는 곳이다. `build/target-test`에 시험 빌드 캐시가 있고, `build/tests/roundNN/`에 회차 기록이 있다 |

가장 쉬운 방법은 integration worktree를 main으로 당겨(`git -C .claude/worktrees/integration merge --ff-only main`) 거기서 체크하는 것이다. 시험은 verify worktree를 그 커밋으로 옮겨(`git -C .claude/worktrees/verify checkout --detach <커밋>`) 돌린다.

### 5.3 보조 스크립트 (`scripts/native-verification/windows-local/`)

| 파일 | 용도 |
| --- | --- |
| `safe-cargo.ps1` | cargo 환경 변수 설정과 SSD 재설정 감시 실행기. 다른 스크립트가 불러 쓴다 |
| `check-native.ps1 -Root <폴더> -TargetDir <폴더> -LogDir <폴더>` | `cargo check --all-targets`를 래퍼, 편집기(기능 켬), 편집기(기본) 순으로. 요약은 `summary.txt` |
| `safe-tests.ps1 -Root <폴더> -LogDir <폴더> -Steps Wrapper,EditorFeatures,EditorDefault [-Select "--test,이름"] [-Filter "n007_"]` | 시험 실행. 편집기 시험은 항상 `--test-threads 1` |
| `check-then-test.ps1 -Integration <체크 폴더> -Verify <시험 폴더> -Label roundNN -TestSteps Wrapper,EditorFeatures,EditorDefault` | 체크가 셋 다 통과하면 `claude/native-integration-checked`를 옮기고 시험 폴더를 그 커밋으로 바꿔 시험한다 |
| `after-round.ps1 -WaitSummary <이전 summary.txt> -Label roundNN -TestSteps ...` | 이전 회차가 `finished`를 쓰면 다음 회차를 시작한다. 이 스크립트가 든 저장소의 `.claude/worktrees/integration`과 `verify`를 쓴다 |
| `item-results.sh "g022 n040" <로그...>` | 항목 ID별 통과·실패 수 |
| `mark-value.mjs <csv> <키 열> <ID들> <근거 링크> <열들> [근거 열] [값]` | CSV에서 해당 행만 바꾼다 |
| `render-progress.mjs <docs 폴더 절대 경로>` | 진행표와 NR 노트를 다시 그린다 |
| `stamp-prepared.mjs <저장소 절대 경로>` | 준비 기록을 실제 적용된 패치에 맞춘다(6절) |

예를 들어 integration 폴더에서 한 회차를 돌리려면 다음처럼 한다.

```powershell
Start-Process powershell.exe -WindowStyle Hidden -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File "<저장소>\scripts\native-verification\windows-local\check-then-test.ps1" -Integration "<저장소>\.claude\worktrees\integration" -Verify "<저장소>\.claude\worktrees\verify" -Label round28 -TestSteps "Wrapper,EditorFeatures,EditorDefault"'
```

이 PC에서 걸리는 시간은 대략 다음과 같다.

| 단계 | 시간 |
| --- | --- |
| 체크 3종 | 4~6분 |
| 래퍼 시험 | 17~22분 |
| 편집기 Win32 시험 | 약 160분 |
| 편집기 기본 시험 | 약 100분 |

진행 중인 로그를 볼 때 주의할 점이 있다.

- 열려 있는 로그 파일은 탐색기나 `Get-ChildItem`의 크기 표시가 늦게 바뀐다. 내용은 파일을 직접 읽어 확인한다.
- 격리 자식 프로세스에서 실패한 시험은 `FAILED`가 다른 줄에 찍힌다. 그래서 실패는 각 실행 파일 끝의 `failures:` 목록으로 센다. `item-results.sh`가 그렇게 센다.
- 앱 바이너리 안의 시험은 약 80분 걸리고, 실패 메시지는 그 바이너리가 끝나야 로그에 나온다.

## 6. 엔진 패치와 준비 기록

새 엔진 패치는 `engine/patches/`에 추가한다. 이름 순서로 적용되므로 기존 관례대로 `z` 접두를 더 길게 붙여 맨 뒤에 둔다. 공식 준비 스크립트를 쓸 수 없어서 준비본에 손으로 얹는다.

```powershell
git apply --directory=build/rhwp-wrap/pinned-rhwp engine/patches/<새 패치>.patch
```

이 명령은 준비본이 있는 worktree 폴더에서 실행한다.

손으로 얹고 나면 **준비 기록 `build/rhwp-wrap/pinned-rhwp/.jueony-prepared.json`도 맞춰야 한다.** 그러지 않으면 R15 시험이 "prepared engine was built from another patch set"으로 실패한다. 순서는 다음과 같다.

1. 준비본이 기준 커밋에 모든 패치를 얹은 것과 같은지 확인한다.
   - `git -C upstream/rhwp-source archive 1a76570e <패치가 건드리는 최상위 폴더들>`를 빈 임시 폴더에 푼다.
   - 모든 패치를 이름 순서로 `git apply`한다.
   - `diff -rq`로 `src`, `crates`, `vendor`, `Cargo.toml`을 비교한다. `tests` 폴더는 원래 다르다.
2. 같으면 `node scripts/native-verification/windows-local/stamp-prepared.mjs <저장소 절대 경로>`를 실행한다. 기록에 모든 패치를 적고 `sourceId`를 `Build-DocumentEngine.ps1`과 같은 공식으로 다시 계산한다. 이 공식은 이전 값 `d92435920afca0e9`를 그대로 재현했다.

## 7. 코드 규칙과 자주 걸린 함정

- **편집 금지 판:** `engine/rhwp-wrap`은 2021판이다. `if let ... && ...` 같은 let chain을 쓰지 않는다.
- **시그니처 변경:** 함수 시그니처를 바꾸면 시험 코드의 호출부까지 찾아 고친다. `use super::*`를 쓰는 하위 시험 모듈이 있으면 import를 지우기 전에 확인한다.
- **Win32 시험 데스크톱:** `on_worker_desktop`·`on_test_desktop`에는 캡처 없는 함수 포인터만 넘긴다. 클로저가 변수를 잡으면 컴파일이 안 된다.
- **`native_r10_context_boundary` 시험 대상:** `#[path]`로 src 모듈 일부를 스텁과 함께 포함한다. 새 모듈이나 바뀐 의존이 이 대상에서도 컴파일되는지 본다.
- **변경 영향 지도:** 새 시험 파일을 만들면 `scripts/native-verification/change-impact-map.json`에 등록한다. 빠지면 `r15_every_test_target_on_disk_is_in_the_change_impact_map`이 실패한다.
- **메뉴 ID:** `document_menu.rs`, `window_menu_dispatch.rs`, `window_model_agent_test.rs`는 여러 작업이 줄을 덧붙이는 파일이다. 합칠 때 양쪽을 모두 살리고, 메뉴 ID가 겹치지 않는지 본다.
- **시험 데스크톱 정리:** 격리 시험 데스크톱에 Windows TSF 시스템 스레드(`MSCTF.dll`, `msctfmonitor.dll`)가 붙어 데스크톱을 닫지 못할 때가 있다. `e1f5fc4d9`부터 공용 정리 코드는 TSF 스레드만 남은 경우 기록만 하고 넘어간다. 시험이 만든 스레드가 남으면 지금도 실패로 처리한다.
- **cargo 멈춤:** 25차에 cargo가 `r11_macro_rename` 시험 실행 직전에 자식 프로세스 없이 15분 멈춘 적이 한 번 있다. 그 cargo를 멈추고 그 파일부터 `-Select`로 다시 돌리면 된다.
- **커밋 메시지:** 영어로, 무엇을 왜 바꿨는지 문장으로 쓴다. 기존 로그를 참고한다.
- **git stash:** 공유되므로 그냥 `git stash`는 쓰지 않는다. 임시 커밋을 따로 만드는 편이 낫다.

## 8. 체크리스트 갱신 절차

통합 브랜치나 main에서 다음 순서로 한다.

1. 근거 문서 `docs/evidence/native-rust/integration-roundNN-YYYYMMDD.md`를 쓴다. 최근 예는 `integration-round25-20261202.md`, `integration-round26-20261202.md`다. 담을 내용:
   - 커밋
   - 단계별 통과·실패·무시 수
   - 실패의 원인과 고친 커밋
   - 기록한 항목과 남은 외부 확인
2. CSV를 고친다.
   ```
   node scripts/native-verification/windows-local/mark-value.mjs docs/native-rust-migration.csv legacy_id G022 "[통합 NN차 세 시험 통과(한글 2024 대조 후속)](evidence/native-rust/integration-roundNN-YYYYMMDD.md)" native_verification native_evidence DONE
   ```
   작업 묶음의 모든 행이 끝났으면 `docs/native-rust-work-status.csv`도 같은 방식으로 고친다. 키 열은 `work_id`, 근거 열은 `evidence`다.
3. 진행표를 다시 그린다: `node scripts/native-verification/windows-local/render-progress.mjs <저장소 절대 경로>/docs`.
4. 바뀐 CSV, 진행표, NR 노트, 근거 문서를 함께 커밋한다.

## 9. 브랜치 현황

- **`main`:** 기준이다. 모든 결과가 들어 있다.
- **`claude/native-integration-20261201`:** 병렬 작업을 모으던 통합 브랜치다. main의 마지막 merge 커밋만 빠져 있다.
- **`claude/native-integration-checked`:** 마지막으로 타입 체크를 통과한 커밋이다(`8e9ae2cb0`).
- **`claude/main-uncommitted-20261202`:** 합치기 전 main 작업 폴더에 커밋 안 된 채 있던 편집의 보존본이다. 4.1절 3번 외에는 쓸 것이 없다.
- **`codex/native-implementation-first`:** 다른 도구로 하던 이전 구현 브랜치다(worktree `C:/Users/jjome/.codex/worktrees/jueony-nr10-validation/jueony`). main과 갈라져 있으며 합치지 않았다. 손대지 않는다.
- **`.claude/worktrees/`의 작업 worktree들:** 병렬 세션 15개가 쓰던 것으로, 작업은 모두 main에 들어 있다. 지워도 된다.

## 10. 하지 말 것

- 사용자가 요청하지 않으면 원격에 push하지 않는다. 저장소가 공개다.
- `codex/native-implementation-first`를 고치지 않는다.
- 시험으로 확인하지 않은 항목을 체크리스트에서 `DONE`으로 바꾸지 않는다.
- 빌드나 시험을 두 개 이상 동시에 돌리지 않는다.
