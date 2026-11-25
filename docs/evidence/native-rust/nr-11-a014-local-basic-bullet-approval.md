# NR-11 A014 기본 글머리표 로컬 승인

기준 `d8e45f4ae5690757c0bc5a87b945c596ea61713e`. 공식 준비 엔진 `2d33cc40da36477e`의 패치 256개 SHA-256을 대조했다. 기존 오프라인 Windows GNU 캐시를 전용 작업트리로 복사했다.

정규 AI 메뉴 `1674`에서 수동 A014와 같은 새 문자 목록을 사용한다. 현재 일반 본문에 접힌 캐럿이 있고 기존 포트의 새 문자 조건을 만족해야 한다. 선택 후 문서·탭·업무·캐럿을 대조하고, 선택한 글머리표를 보여주는 별도 편집 승인을 받는다. A012와 동일한 ModelSession과 단회 적용 메시지를 사용한다. 모델 연결은 생성하지 않는다.

적용 직전에 편집기와 리비전·캐럿 상태를 다시 확인한다. 같은 형식의 폐기용 사본에 새 기본 글머리표 정의를 추가해 적용하고, 저장·재열기의 정의 ID·문자 매핑과 대상 문단 참조, 문단 본문·스타일 및 레이아웃을 대조한다. 이후 기존 수동 도메인 편집을 한 번 호출한다.

```powershell
$cargoArgs = @('--offline','--locked','-j','1','--manifest-path','apps/editor-native/Cargo.toml',
    '--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/a014-target')
cargo check @cargoArgs --bin jueony-editor-native --test native_r10_context_boundary
cargo build @cargoArgs --lib --message-format=json > build/rhwp-wrap/a014-artifacts.jsonl
& ./build/rhwp-wrap/a014-harness.ps1
```

경량 하니스는 R10을 테스트 실행 파일로 링크하고 `basic_list_create::`의 A012 회귀 및 A014 표적을 실행한다. 양형식의 별도 승인, 취소, 탭·캐럿·리비전 변경, 지원 밖 문자와 기존 번호 문단, 새 정의 참조, 이웃과 원본의 보존, 같은 형식 재열기, 한 Undo를 검사한다. 실제 설치 GUI, 외부 공급자, 전체 앱 링크와 기본 시험은 별도 범위다.

일반 바이너리와 R10 타입 검사 및 라이브러리 빌드 종료 0. 정적 메뉴 검사는 기존 ID 236개와 수동 및 A012 디스패치를 보존하고 1674 고유성을 확인했다. 합성 표적 2건 통과, 실패 0건. 로그는 build/rhwp-wrap/a014-check.log, a014-menu.log, a014-harness.log이며 하니스 로그 SHA-256은 f22a014d3f2e2c3415c1f1547e40f9fe7740165cad858fbc99cb92bdbc8c8779 이다.

```powershell
$ErrorActionPreference = 'Stop'
$target = 'build/rhwp-wrap/a014-target'
$artifacts = Get-Content build/rhwp-wrap/a014-artifacts.jsonl | ForEach-Object { ConvertFrom-Json $_ } |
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
$exe = 'build/rhwp-wrap/a014-harness.exe'
$rustArgs = @('--target','x86_64-pc-windows-gnu','--edition','2024','--test','-L',"dependency=$deps",'-L',"dependency=$hostDeps",
    '-C',"linker=$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER",
    'apps/editor-native/tests/native_r10_context_boundary.rs','-o',$exe)
rustc @rustArgs @externs
if ($LASTEXITCODE) { exit $LASTEXITCODE }
& "./$exe" basic_list_create:: --nocapture --test-threads=1
exit $LASTEXITCODE
```
