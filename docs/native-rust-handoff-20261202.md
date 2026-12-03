# Jueony 네이티브 Rust 편집기 인계 (2026-12-02)

이 문서는 이 작업을 처음 이어받는 사람이나 다른 LLM을 위한 인계서다. 앞의 대화나 세션을 몰라도 이 문서만 보고 이어갈 수 있게 썼다.

## 1. 지금 상태

기본 브랜치는 `main`이다. Jueony는 HWP·HWPX 문서를 편집하는 Windows 네이티브 Rust 프로그램이다. 기능별 구현율과 검증·Agent 연결 수는 진행표 상단에서 확인한다. [진행 체크리스트](native-rust-progress.md)

28차에서 G022와 NR-15의 Windows 검증을 완료했다. 본문 수식과 인라인 PNG의 내부 전송, 양형식 사본 재열기와 실행 취소를 확인했다. 편집기 Win32 시험 본체는 1,099건 통과를 출력한 뒤 AMD 드라이버에서 비정상 종료했다. 기능 결과와 프로세스 종료 상태를 각각 기록했다. [28차 검증 기록](evidence/native-rust/integration-round28-20261203.md)

29차는 제품 후보 `f83ae8af5`에서 세 가지 Rust 구성과 로컬 계정·양식 시험을 통과했다. N040과 NR-23의 등록 양식 검증을 마쳤다. N037의 실제 모델 평가와 Agent 연결을 완료했고 답변 품질은 부분 검증 상태다. 실제 공급자 계정과 기관망 검증은 남아 있다. [29차 Windows 검증 기록](evidence/native-rust/integration-round29-20261203.md)

30차 선별 검증에서 R12와 전용 자식 프로세스의 PNG 선택·취소가 통과했다. Google 계정 메뉴는 로컬 OAuth 대역으로 확인했고 실제 계정 검증은 남아 있다. 전용 클립보드는 일반 권한에서 윈도우 스테이션 생성이 거부됐고, 관리자 실행에서 HWP·HWPX의 본문·셀 교환과 HTML 굵기 저장·재열기·실행 취소를 확인했다. Win32 전체 시험 1,099건이 통과한 뒤 편집기 시험 프로세스가 28차와 같은 amdxx64.dll+0xDC38F5에서 0xC0000409로 비정상 종료했다. [30차 중앙 검증 기록](evidence/native-rust/integration-round30-20261203.md)

31차에서는 로컬 모델의 기존 응답 80개를 재채점해 판정 오류 3건을 수정했다. 정답 조건을 모두 충족한 응답은 합성 문항 14/68개, 공개 공고 2/12개다. 한글 2024 대조용으로 10개 사례의 HWP·HWPX 20개와 대응 PDF 20개를 준비했다. 다음 Win32 전체 회귀에서는 30차에 비정상 종료한 부모 프로세스의 예외 스택을 수집한다. [31차 로컬 검증](evidence/native-rust/integration-round31-20261203.md)

32차에서는 기관 정책과 Google 계정 전송을 대조했다. 두 로컬 모델의 새 근거 지침으로 전체 정답 조건을 충족한 응답은 합성 3/68, 권익위 공고 1/12, 새 문체부 공고 1/16였다. 기존 비교에서 점수가 낮아 이 지침을 제품에 채택하지 않았다. [32차 Windows·실모델 검증](evidence/native-rust/integration-round32-20261203.md)

33차에서 대화상자 지연 활성화와 작업 영역 축소·복원의 Windows 시험이 통과했다. 로컬 AI는 질문을 마지막에 둔 후보의 합성 정답이 19/68로 늘었으나, 자료에 포함된 지시를 답변으로 내보낸 사례가 있어 기본 입력을 유지했다. [33차 모달·화면 배치·실모델 검증](evidence/native-rust/integration-round33-20261203.md)

34차에서는 기관 설치 시 호출자의 정책을 보존하고, 관리 정책이 없는 모델 키트를 거절하도록 수정했다. 겹침 표의 여섯 조합 저장, 빈 HWPX에서 첫 쪽 번호 삽입·실행 취소·다시 실행, Google 계정 메뉴를 실제 자식 프로세스에서 확인했다. 33차 전체 Windows 시험은 1,099건 통과 후 부모 프로세스가 비정상 종료해 원인 확인이 남았다. 34차 후보는 합성 22/68, 권익위 3/12, 문체부 5/16이었다. Qwen2.5가 자료 속 시험용 지시를 답변한 회귀로 제품 입력은 기존 값을 유지했고 한국어 인용 채점을 바로잡았다. [34차 설치·Windows 자식 시험·로컬 AI 검증](evidence/native-rust/integration-round34-20261203.md)

35~37차에서 AI 답변에서 원문 열기, 좁은 업무 창의 키보드 조작, 연결된 Google 계정 안내와 기관 설치의 PDF 도구 경로를 검증했다. 실계정, 기관 PC, 화면 읽기 프로그램 검수가 남아 있다. [35~37차 AI 원문·업무 창·기관 설치 검증](evidence/native-rust/integration-round35-37-20261203.md)

38~40차에서는 AI 오류 상세·인용 원문과 업무 트리·미주 메뉴의 실제 자식 시험을 포함해 17건이 통과했다. 전체 시험 종료 오류와 운영 계정·기관망 검수는 남아 있다. [38~40차 Windows·기관 키트·로컬 AI 검증](evidence/native-rust/integration-round38-40-20261203.md)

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
| `docs/evidence/native-rust/` | 회차별 시험 근거. [28차 Windows 검증](evidence/native-rust/integration-round28-20261203.md) |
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
4. 실제 계정·기관 장비·스크린리더·모델에서 확인할 범위는 로컬 시험과 구분해 기록한다. 기관 공개 양식은 로컬 원본의 지문과 시험한 동작을 근거로 판단한다.
5. 결과를 기록할 때 할 일:
   - 근거 문서 `docs/evidence/native-rust/integration-roundNN-YYYYMMDD.md`를 쓴다.
   - CSV 해당 행만 바꾼다.
   - 진행표를 다시 그린다(8절).

## 4. 남은 일

### 4.1 다음 회차를 이어받을 때

먼저 회차별 근거와 진행표에서 검증이 남은 행을 확인한다. 28차를 실행한 커밋은 `f01c5c4f7`이며 G022 세 시험은 HWP와 HWPX에서 모두 통과했다. 한글 2024 설치본 대조와 종이 인쇄는 후속 환경 검증이다. [28차의 시험별 결과](evidence/native-rust/integration-round28-20261203.md) · [사용자 동작별 완료 기록](149-native-rust-work-plan.md#사용자-동작별-완료-기록)

N040은 문체부 HWP와 권익위 HWPX 양식을 등록하고 두 사본을 다시 열었다. 권익위 지원서의 빈 셀에 수기로 입력한 뒤 저장·재열기·실행 취소와 두 기관 원본 보존을 확인했다. Agent 채우기·승인·실행 취소는 별도의 합성 HWP·HWPX 양식에서 통과했다. [29차 양식 검증](evidence/native-rust/integration-round29-20261203.md)

N024는 실제 Win32 메뉴에서 로컬 Google OAuth 대역으로 연결·취소·재실행·해제를 확인했다. N025~N028은 공급자 4곳의 루프백 6건과 합성 영수증 검사를 통과했다. N045는 활성 인터페이스·TCP 관측 오류와 키트 허용 주소 판정을 확인했다. [29차 계정·기관 정책 검증](evidence/native-rust/integration-round29-20261203.md)

N037은 두 로컬 모델의 근거 사용·출처 인용·무답을 실측했다. 기존 입력의 31차 기준 점수는 합성 14/68·권익위 2/12다. 32차의 추가 지침은 기존 비교 점수를 낮췄다. [32차 Windows·실모델 검증](evidence/native-rust/integration-round32-20261203.md)

### 4.2 외부 환경이 필요한 일

| ID | 작업 | 외부 환경에서 확인할 범위 |
| --- | --- | --- |
| N020 | NR-16 | 실제 한글 대화상자 활성화 오류 재현 환경, 스크린리더 |
| N021 | NR-16 | 본문·표·특수 영역 전체 단축키의 실제 스크린리더 확인 |
| N023 | NR-16 | 실제 큰 DPI·배율·좁은 화면 장비와 스크린리더 |
| N024 | NR-20 | 공식 Google 데스크톱 앱 등록과 실제 계정의 승인·만료·연결 해제 |
| N025 | NR-20 | 실제 GPT 계정·모델 호출 |
| N026 | NR-20 | 실제 Claude 계정 회귀·오류 |
| N027 | NR-20 | 실제 Gemini 계정·모델 호출 |
| N028 | NR-20 | 기관 HyperCLOVA endpoint·권한·망 |
| N041 | NR-26 | 한글 2024에서 봉인된 10쌍을 수정·같은 형식 저장·재열기·PDF로 검수. [31차 공식 포터블 합성 입력 10쌍·20문서 봉인, 독립 한글 검수 대기](evidence/native-rust/integration-round31-20261203.md#n041-한글-검수-입력) |
| N042 | NR-07 | 한글·Jueony 인쇄·PDF 조판 비교 |
| N045 | NR-25 | 깨끗한 기관 Windows에서 완전 오프라인 실행과 허용 서버 |

이미 `DONE`인 항목에도 외부 확인이 후속으로 남은 것이 있다.

- R15: 같은 엔진 지문으로 하는 한글 비교
- N036은 로컬 CPU에서 다국어 E5와 BM25를 비교했다. 기관 자료와 기관 장비에 적용했을 때의 검색 품질과 비용은 후속이다. [실제 임베딩 비교](evidence/native-rust/nr-22-n036-embedding-runtime.md)
- 이 밖에 한글 2024 대조 전체

## 5. 빌드·시험 환경 (이 Windows PC 기준)

### 5.1 도구와 제약

- **도구:** 저장소의 `.tools`에 있다. git에서 무시되는 폴더다.
  - rustup·cargo, toolchain `1.93.1-x86_64-pc-windows-gnu`
  - llvm-mingw 링커
  - Node `node-v24.22.3-win-x64`
- **빌드 옵션:** 항상 `--offline --locked --target x86_64-pc-windows-gnu`로 빌드한다.
- **Codex 번들 도구**. 이 세션에서 PowerShell 7.6.9와 Python 3.12.14를 확인했다. 새 Codex PowerShell 7 세션에서 아래 경로를 설정하면 자식 프로세스도 같은 도구를 사용한다. PATH 변경은 현재 세션에 적용된다.

  ```powershell
  $bundlePwsh = Join-Path $PSHOME 'pwsh.exe'
  $bundleDeps = Split-Path (Split-Path $PSHOME -Parent) -Parent
  $bundlePython = Join-Path $bundleDeps 'python/python.exe'
  $env:PATH = "$PSHOME;$(Split-Path $bundlePython -Parent);$env:PATH"
  & $bundlePwsh -NoProfile -Command '$PSVersionTable.PSVersion.ToString()'
  & $bundlePython --version
  ```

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
| 기본 작업 폴더 `build/rhwp-wrap/pinned-rhwp` | 28차 인계 시 준비 기록은 266개, `sourceId=31bb19ac601ef355`였다. 28차 실행에 사용한 준비본과 구분한다. |
| `.claude/worktrees/integration` | 중앙 타입 검사 작업트리. 28차 시점의 준비 기록은 281개, `sourceId=505aae47041c092e`였다. 캐시는 `build/target-check`에 있다. |
| `.claude/worktrees/verify` | 중앙 시험 작업트리. 28차의 준비 기록은 integration과 일치했다. `build/target-test`에 시험 캐시, `build/tests/roundNN/`에 회차 로그가 있다. |

먼저 `git worktree list --porcelain`과 각 폴더의 `git status --short --branch`, `git rev-parse HEAD`를 확인한다. 진행 중인 중앙 검증은 시작 시 기록한 커밋과 준비본으로 마친다.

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
| `stamp-prepared.mjs` | 25차에서 준비본 파일 대조 후 사용한 기록 보수 도구(6절) |

예를 들어 integration 폴더에서 한 회차를 돌리려면 다음처럼 한다.

```powershell
Start-Process powershell.exe -WindowStyle Hidden -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File "<저장소>\scripts\native-verification\windows-local\check-then-test.ps1" -Integration "<저장소>\.claude\worktrees\integration" -Verify "<저장소>\.claude\worktrees\verify" -Label <새회차이름> -TestSteps "Wrapper,EditorFeatures,EditorDefault"'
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

준비 입력은 고정한 upstream 커밋, `engine/patches/*.patch`, 준비 스크립트다. 이 세션에서는 저장소의 패치 파일 281개와 5.2절에 적은 작업트리별 준비 기록을 읽었다. 25차에는 별도로 `src`·`crates`·`vendor`·`Cargo.toml`을 대조한 뒤 기록을 보정했다. 이 대조 및 28차의 기존 준비본 사용과 새 작업트리에서의 재생성은 각각 별도 근거다. [25차 준비본 대조](evidence/native-rust/integration-round25-20261202.md)

새 작업트리에서 준비본을 만들 때는 5.1절의 PowerShell 7으로 해당 작업트리 루트에서 다음 명령을 사용한다. 준비 스크립트는 일치하는 기존 캐시를 재사용할 수 있다. 새 재현 결과를 남길 때는 사용한 기준 커밋, 패치 수와 해시, 준비본 `sourceId`, 재사용 여부 또는 처음 실패한 패치와 오류를 기록한다.

```powershell
& $bundlePwsh -NoProfile -File ./scripts/Build-RhwpWrap.ps1 -Action Prepare -Offline
```

독립 기준본과 준비본의 파일·Cargo 경로를 대조하는 도구는 `scripts/Test-NativePreparedEngine.ps1`이다. 준비 기록의 숫자나 지문을 손수 바꾸는 것만으로 재현 성공을 판정할 수 없다.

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

1. 회차별 근거 문서를 쓴다. 단계별 Cargo 종료 코드와 타깃별 마지막 libtest 집계를 함께 기록한다. [28차 기록 예시](evidence/native-rust/integration-round28-20261203.md)
   - 커밋
   - 단계별 통과·실패·무시 수
   - 실패의 원인과 고친 커밋
   - 기록한 항목과 남은 외부 확인
2. 검증한 ID의 `native-rust-migration.csv` 행을 갱신한다. 작업 묶음까지 완료했다면 `native-rust-work-status.csv`의 상태·근거와 단계별 표에 표시할 `result_summary`도 갱신한다.
3. 저장소 루트에서 5.1절의 Python으로 진행표와 NR별 상세 문서를 생성하고 일치 여부를 확인한다.

   ```powershell
   & $bundlePython scripts/render_native_rust_progress.py
   & $bundlePython scripts/render_native_rust_progress.py --check
   git diff --check
   ```

4. 근거와 실제로 바뀐 CSV·진행표·상세 문서를 함께 검토한 뒤 로컬에 커밋한다.

## 9. 브랜치 확인

기본 체크아웃은 `main`, 중앙 통합·검증 폴더는 5.2절에 있다. `claude/native-integration-checked`는 마지막으로 타입 검사를 통과한 커밋을 가리킨다. 실제 시험 완료 여부는 그 커밋의 회차별 로그에서 확인한다.

```powershell
git worktree list --porcelain
git branch -vv
git status --short --branch
```

`codex/native-implementation-first`는 이전 구현 브랜치다. 로컬 커밋과 원격 반영을 구분한다. 원격 push는 사용자가 요청할 때 수행한다.

## 10. 하지 말 것

- 사용자가 요청하지 않으면 원격에 push하지 않는다. 저장소가 공개다.
- `codex/native-implementation-first`를 고치지 않는다.
- 시험으로 확인하지 않은 항목을 체크리스트에서 `DONE`으로 바꾸지 않는다.
- 빌드나 시험을 두 개 이상 동시에 돌리지 않는다.
