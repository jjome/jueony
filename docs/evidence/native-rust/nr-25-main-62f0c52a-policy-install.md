# NR-25 62f0c52a 정규 Windows 릴리스의 선택 정책 설치 검수

앱과 래퍼 기준은 `62f0c52af28fbc4e73b4b080a58c8b64e01e0910`이다. 준비 엔진의 소스 ID `51a97fdb577378f1`, 매니페스트 SHA-256 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`과 패치 254개의 지문을 확인했다. 다른 로컬 worktree의 준비 엔진을 읽기 전용 원본으로 사용하고 지정 worktree 내부에 복사했다. Rust 1.93.1과 고정 LLVM MinGW, 복사한 로컬 Cargo 캐시를 사용한다.

```powershell
cargo build --manifest-path apps/editor-native/Cargo.toml --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --lib --bins
```

`Package-NativeEditor.ps1 -IncludeCommandLine -IncludeWorkspaceCommandLine`으로 정규 앱, 문서 CLI, 업무 CLI를 묶는다. `New-NativeEditorOfflineKit.ps1`로 키트를 만들고 같은 패키지 지문으로 아래 검수 절차를 실행한다. 검수기는 기존 빌더로 별도 키트를 만들며 정책 파일을 키트 자산으로 보관한다.

정규 릴리스 빌드는 종료 코드 0으로 19분 25초에 끝났다. 이전 버전 바이너리는 재사용하지 않았다. 이 키트의 패키지 매니페스트 SHA-256은 `6188d9a98e92d3088f9bed529f8e63e396c0d049a7a691acf8b29e41ab275cf8`이다. [빌드 영수증](nr-25-62f0c52a/verification-editor-build.json)

```powershell
$run = 'build/nr25/main-62f0c52a'
$receipt = Get-Content "$run/kit-result.json" -Raw | ConvertFrom-Json
$fixtures = 'C:/Users/jjome/Documents/work/projects/jueony/jueony/build/rhwp-wrap/native-portable-install-qa-0307fd33/합성 문서'
$policy = Join-Path $run 'synthetic-policy.json'
'{"version":1,"rules":[{"provider":"open_ai","model":"synthetic","destination":"https://api.openai.com/v1/responses","uploads":["prompt"]}]}' | Set-Content -LiteralPath $policy -Encoding utf8NoBOM
$options = @{
    PackageDirectory = $receipt.PackageDirectory
    ExpectedManifestSha256 = $receipt.ManifestSha256
    PolicyFixture = $policy
    ScratchDirectory = "$run/policy-install-new"
    HwpFixture = Join-Path $fixtures '테스트 문서.hwp'
    HwpxFixture = Join-Path $fixtures '테스트 문서.hwpx'
    GuiSmoke = $true
}
./scripts/test-native-editor-institution-policy-kit.ps1 @options
```

GUI 경로는 시작 직전에 Windows Shell이 보고한 LocalAppData가 비어 있는 Codex 폐기 Known Folder인지 확인한다. 별도 worktree 임시 경로에 복사한 합성 문서만 편집기로 열고, 원본 및 사본을 해시로 비교한다. 이 격리는 같은 Windows 호스트와 시스템 런타임을 사용한다. 새로 설치한 Windows, 망 분리, 다른 계정과 시스템 의존성이 없는 장치는 별도 검수다.

## 결과

- 정책 미포함 키트가 통과했다. 정책 바이트 변조, 누락, 미선언 서비스 경로는 설치 전에 거절됐다.
- 승인 선언으로 임시 설치를 실행했다. 정책은 키트에 남았고 입력과 같은 SHA-256 `44b5be9eacc374be31be04f39cee9796f0fe5e59acc8c20cb725af08d00c3cf9`을 유지했다. 패키지와 설치본의 공지 8개 및 설치 인벤토리를 검증했다.
- 설치 문서 CLI가 HWP와 HWPX를 각각 2쪽으로 읽었다. 설치 GUI도 별도 폐기 Known Folder에서 두 문서 사본을 열고 정상 종료했다. 합성 원본은 기존 경로에 남았고 원본과 사본의 해시가 유지됐다.

검수 스크립트 종료 코드는 0이었다. 사용자 환경 변수, 정책 활성화, 등록·서명, 실계정 및 외부 접속은 이 실행에서 사용하지 않았다. [설치 로그](nr-25-62f0c52a/install.txt)
