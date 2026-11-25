# N030 Agent 본문 목록의 구역별 탐색

기준 `3fd60da4ab59334c9392d70a2b16c13a4936d0f7`, 후보 `codex/n030-body-list-3fd60da4`. 엔진 준비 매니페스트 `2d33cc40da36477e`의 256패치 SHA-256을 대조했다.

목록은 개정 확인 뒤 기존 편집 가능 본문 문단 판정을 요청한 구역에만 적용한다. 결과 순서와 다음 오프셋은 기존과 같고, 40개 주소와 다음 항목 확인용 한 건까지만 수집한다. 다른 구역 문단, 표 셀 정렬과 셀 경로를 순회하지 않는다. 시간 개선 수치는 측정하지 않았다. 읽기·편집 승인과 4천자·40문단 읽기 예산 코드는 그대로 유지한다.

회귀는 기존 전체 소스 목록을 본문 주소로 필터한 결과를 기준으로 삼는다. 중첩 표 자료와 두 구역에 본문 40개 이상 및 표 셀 64개가 있는 합성 자료를 HWP/HWPX에서 비교한다. 기존 테스트는 Unicode 읽기 예산, 승인 범위, 오래된 리비전, 문서 닫기와 Undo를 검사한다.

공식 Windows GNU 도구를 사용한다. 전용 대상은 `build/rhwp-wrap/n030-body-list/target`이다. 공용 빌드 캐시와 편집기 바이너리 링크는 사용하지 않는다. 로그는 같은 상위 디렉터리 아래에 기록한다.

```powershell
$target = 'x86_64-pc-windows-gnu'
$out = 'build/rhwp-wrap/n030-body-list'
$common = @('--offline','--locked','--jobs','1','--manifest-path','apps/editor-native/Cargo.toml','--target',$target,'--target-dir',"$out/target")
cargo check @common --test native_n030_document_context
cargo build @common --lib
$debug = (Resolve-Path "$out/target/$target/debug").Path
$tempfile = Get-ChildItem "$debug/deps" -Filter 'libtempfile-*.rlib' | Select-Object -First 1
rustc --edition 2024 --test apps/editor-native/tests/native_n030_document_context.rs --target $target -C "linker=$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER" -L "dependency=$debug/deps" -L "dependency=$out/target/debug/deps" --extern "jueony_editor_native=$debug/libjueony_editor_native.rlib" --extern "tempfile=$($tempfile.FullName)" -o "$out/n030-test.exe"
& "$out/n030-test.exe" --nocapture --test-threads=1
```

통합 시 `host.rs`의 추가 위치는 소스 주소 조회 옆이다. 확인한 병행 변경은 페이지 편집 부근이다. 앱 `lib.rs` 변경은 없으며 래퍼 `lib.rs`의 새 메서드는 기존 본문 문단 이터레이터 바로 뒤에 있다.

타입 검사와 라이브러리 빌드가 통과했다. 독립 N030 하니스 2건이 HWP/HWPX 모두에서 통과했다. 결과는 `check.log`, `lib.log`, `runtime.log`에 있다. 첫 하니스 링크는 호스트 매크로 경로 누락으로 실패했고 위 명령에 그 경로를 추가해 통과했다.
