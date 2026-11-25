# NR-11 A012 기본 문단 번호 로컬 승인

기준은 `740c4399c81b1927c03a891125cf40c167ef5193`이다. 준비 엔진 `2d33cc40da36477e`의 256개 패치 SHA-256을 대조했다.

AI 메뉴 `1673`은 기존 수동 생성 창으로 형식·수준·시작값을 받는다. 문서·탭·업무·문단과 UTF-8 캐럿을 고정하고 기존 ModelSession의 별도 편집 승인과 단회 적용 메시지를 사용한다. 공급자 요청이나 모델 키 접근을 만들지 않는다. 일반 본문에 접힌 캐럿이 있고 수동 기본 번호 생성 포트가 지원하는 목록 없는 문단만 허용한다. 번호 생성과 적용은 기존 수동 도메인 편집 한 번으로 처리한다.

승인 소비 직전 편집기·탭·리비전·캐럿을 비교한다. 같은 형식의 폐기용 사본에 먼저 적용해 정의 수와 새 문단의 참조, 문단 텍스트·스타일과 재열기 레이아웃을 검증한다. 합성 하니스는 HWP·HWPX에서 취소, 승인 전 소비와 중복 소비 거절, 다른 탭·캐럿·리비전 거절을 확인하고, 적용 후 사본 재열기의 새 번호 ID·이웃 번호와 스타일·본문, 원본 바이트 및 한 Undo를 대조한다.

```powershell
$cargoArgs = @('--offline','--locked','-j','1','--manifest-path','apps/editor-native/Cargo.toml',
    '--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/a012-target')
cargo check @cargoArgs --bin jueony-editor-native --test native_r10_context_boundary
cargo build @cargoArgs --lib
```

메뉴 ID 기존 233개 보존 및 1673 고유성, 일반 바이너리와 R10 타입 검사 통과. 합성 하니스 표적 1건 통과, 실패 0건이며 HWP·HWPX를 각각 실행했다. 타입 로그는 build/rhwp-wrap/a012-check.log, 합성 로그는 build/rhwp-wrap/a012-harness.log 이며 SHA-256은 4e51910740ee28712da54504a0f791185bc0cc5a80414b1b2b8506a2c1b59e80 이다. 초기 수동 링크는 호스트 proc-macro 경로 누락으로 실패했고, 대상과 호스트 dependency 경로를 모두 제공해 해결했다.

Win32 메뉴의 타입 검사와 별개로 R10 소스의 합성 A012 표적만 테스트 실행 파일로 링크한다. Win32 GUI 바이너리 링크와 실제 모달 조작, 네트워크 공급자, 릴리스 빌드는 이번 범위 밖이다.

재현 하니스 PowerShell 스크립트

```powershell
$ErrorActionPreference = 'Stop'
$target = 'build/rhwp-wrap/a012-target'
$cargoArgs = @('--offline','--locked','-j','1','--manifest-path','apps/editor-native/Cargo.toml',
    '--target','x86_64-pc-windows-gnu','--target-dir',$target)
cargo build @cargoArgs --lib --message-format=json > build/rhwp-wrap/a012-artifacts.jsonl
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$artifacts = Get-Content build/rhwp-wrap/a012-artifacts.jsonl | ForEach-Object { ConvertFrom-Json $_ } |
    Where-Object reason -eq 'compiler-artifact'
$specs = @{
    jueony_editor_native = '0.1.0'; rhwp_wrap = '0.1.0'; sha2 = '0.10.9'; tempfile = '3.27.0'
    serde = '1.0.229'; serde_json = '1.0.151'; zip = '8.6.0'; roxmltree = '0.21.1'; windows = '0.62.2'
}
$externs = foreach ($name in $specs.Keys) {
    $version = $specs[$name]
    $files = @($artifacts | Where-Object {
        $_.target.name -eq $name -and ($_.package_id -like "*#$version" -or $_.package_id -like "*@$version")
    } | ForEach-Object filenames | Where-Object { $_ -like '*.rlib' })
    if ($files.Count -ne 1) { throw "Cannot find a unique $name $version rlib: $files" }
    '--extern'
    "$name=$($files[0])"
}
$deps = (Resolve-Path "$target/x86_64-pc-windows-gnu/debug/deps").Path
$hostDeps = (Resolve-Path "$target/debug/deps").Path
$exe = 'build/rhwp-wrap/a012-harness.exe'
$rustArgs = @('--target','x86_64-pc-windows-gnu','--edition','2024','--test','-L',"dependency=$deps",'-L',"dependency=$hostDeps",
    '-C',"linker=$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER",
    'apps/editor-native/tests/native_r10_context_boundary.rs','-o',$exe)
rustc @rustArgs @externs
if ($LASTEXITCODE) { exit $LASTEXITCODE }
& "./$exe" synthetic_a012_numbering_creation_requires_single_approval --nocapture --test-threads=1
exit $LASTEXITCODE
```
