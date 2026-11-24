# NR-19 G124 다량 병합·한 칸 표 읽기 선택

기준은 `d7ca0929a174fa4b85bf791007d73a9e5150e1c8`이다. 제품의 선택·감사 기능은 기존 구현을 사용한다. 변경은 합성 양식 생성기, Win32 표적 검사 및 시험 전용 관측 함수다.

## 재현

검증된 준비 엔진과 Windows GNU Rust 1.93.1, LLVM-MinGW, 격리한 Cargo 캐시를 사용한다. `$target`은 작업 트리의 오프라인 빌드 출력, `$run`은 작업 트리 안의 새 증거 경로다. 실행하는 PowerShell 프로세스의 TEMP·TMP·APPDATA·LOCALAPPDATA·USERPROFILE을 합성 폴더로 지정한다.

```powershell
cargo build --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-doc --example verify_administrative_audit
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir $target --bin jueony-editor-native --features native-isolated-desktop-tests
$bin = "$target/x86_64-pc-windows-gnu/debug"
$env:JUEONY_G124_CLI = "$bin/jueony-doc.exe"
$env:JUEONY_G124_FIXTURE = "$run/selection-seed.hwpx"
$env:JUEONY_G124_OUTPUT = "$run/window-selection-complete"
./scripts/New-NativeAdministrativeSelectionFixture.ps1 -Output $env:JUEONY_G124_FIXTURE
& "$bin/examples/verify_administrative_audit.exe" $env:JUEONY_G124_CLI "$run/selection-independent"
& $testExe --exact window::window_tabs_test::native_administrative_merged_and_single_cell_selection_is_read_only --ignored --test-threads=1 --nocapture
```

`$testExe`는 Cargo가 보고한 테스트 실행 파일의 절대 경로다. 테스트 스레드는 검수기가 생성한 비활성 Win32 데스크톱에 연결한 뒤 창을 만든다. 실행 계정에 데스크톱 생성 권한이 필요하다.

## 같은 파일에서 비교한 값

- 합성 HWPX의 두 열에 걸친 행을 복제해 병합 원점 다섯 개를 만들고, 별도 텍스트 한 칸 표를 추가했다. 시험은 한 칸 표의 문구를 형식별로 다르게 저장한 뒤 새 HWP·HWPX 파일을 각각 열었다. 처음에는 편집 API로 반복 병합을 시도했으나 이미 병합된 표의 추가 병합은 지원 범위 밖이라 합성 XML 생성기로 바꿨다.
- 각 파일의 CLI `inspect`는 1쪽, 표 2개, 직접 셀 3개를 반환했다. `audit`의 원본 형식·쪽 수와 투영 상한 상태를 확인했다. 독립적으로 연 문서의 페이지에는 별도 병합 영역 다섯 개가 있었으며 앱에서 그 페이지와 일치했다. CLI는 집계와 감사 결과를 제공하며, 셀의 가시 글줄과 선택 소유자는 읽기 포트와 실제 창에서 확인했다.
- 병합 좌표 `(0,0)`부터 `(4,0)`를 순서대로 클릭하고, 다른 표에도 있는 `(0,0)`과 섞이지 않도록 소유 표와 행·열을 비교했다. 대응 가시 글줄 `병합0`부터 `병합4`의 기준선과 x 좌표가 해당 병합 영역에 들어가는지 확인했다. 한 칸 표에서는 클릭과 오른쪽 화살표 뒤의 TSF 텍스트·선택 위치, 셀 소유자, 캐럿 위치를 대조했다.
- 새 탭의 ID가 원래 탭과 다르고 병합·셀 선택이 비어 있음을 확인했다. 탭을 역순으로 순환하면 원래 탭 ID와 한 칸 표의 텍스트로 돌아왔다. 형식별 검사 뒤 빈 탭을 닫았다. 두 문서와 합성 시드의 바이트가 유지됐고 앱의 미저장 상태도 생기지 않았다.

별도로 `d7ca0929`의 기존 독립 행정 문서 실행기를 기존 픽스처로 재실행했다. 실제 사용자 문서·프로필·키, 프린터, 한컴 한글 또는 기관 환경은 사용하지 않았다.

## 실행 결과

공개 CLI·독립 검사기와 Win32 표적 바이너리의 오프라인 빌드가 종료 코드 0을 반환했다. 독립 행정 문서 검사기는 `PASS`, 실제 Win32 표적은 양형식의 합성 다량 병합·텍스트 한 칸 시나리오를 통과했다. 아래 증거는 작업 트리의 무시 경로에 있다.

- 독립 결과 `build/g124/selection-independent/result.json`, SHA-256 `6c92870826ebd4470f8e0fa5cb3fe368fecf4c361d9cc0ffd725ad1afe554e02`
- 앱 표적 로그 `build/g124/window-selection-complete.log`, 1 통과·0 실패
- 같은 입력의 CLI 원문 JSON 네 개와 검사 전후 유지된 HWP/HWPX `build/g124/window-selection-complete`
- 빌드 로그 `build/g124/selection-cli-build.log`, `build/g124/selection-window-build.log`
