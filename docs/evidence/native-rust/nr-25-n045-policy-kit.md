# NR-25 N045 선택형 기관 정책의 키트 보존

기준 `b3d0c0a6`의 기존 오프라인 키트·사전 검사에 다음 선택적 계약을 적용한다. 기관 관리자가 관리하는 기존 UTF-8 정책 파일을 설치 전 키트의 `institution/policy.json`에 복사한다. 해당 파일의 SHA-256을 `assets`에, 동일 경로를 `runtimePaths.institutionPolicy`에 기록한다. 승인된 정책 목적지 각각을 `externalUrls`에 `kind: service`로 명시한 뒤 키트 밖의 선언 지문을 따로 승인한다. 빈 `rules`는 주소 선언 없이도 검증할 수 있다.

```powershell
pwsh -NoProfile -File scripts/Test-NativeEditorInstitutionKit.ps1 -KitDirectory <kit> -Declaration <approved.json> -ExpectedDeclarationSha256 <trusted-sha256>
```

기존 검사기가 모든 자산 지문과 URL 문법을 확인한다. 정책을 선택한 경우 사전 검사기는 같은 파일의 바이트 지문을 확인하고 버전 1의 각 목적지가 신뢰된 서비스 URL 선언과 정확히 일치하는지 대조한다. 성공 결과의 `InstitutionPolicyPath`는 키트 기준으로 해석한 로컬 절대 경로다. 이 절차는 배포 전 파일과 주소 대조다. 제공자·모델·업로드 유형의 허용은 [기존 제품 정책](nr-25-institutional-policy.md)이 판단한다.

일반 설치기는 기존과 같이 앱 패키지만 설치한다. 정책은 키트 쪽 관리 자산으로 보존한다. 운영자가 해당 경로를 쓸 때는 정책 파일이 보호되는 관리 위치에 키트를 보관하고, 별도 승인된 실행 구성에서 검증된 절대 경로를 사용한다. 사전 검사와 설치는 환경 변수, Windows 프로필, 파일 권한이나 방화벽을 설정하지 않는다.

## 검수 재현

기존 [정규 Windows 패키지](nr-25-n045-institution-kit.md)의 매니페스트 `ab4ee239b59cebd4719f56b378615ef7d18c947edfc7ed4c2c56eaad78835843`를 사용했다. 이 패키지는 기존 설치·보존 검수 입력이며 이번 기준의 앱을 재빌드하지 않았다.

```powershell
$p = 'C:/Users/jjome/Documents/work/projects/jueony/jueony/build/rhwp-wrap'
$r = (New-Item build/n045-policy-b3d0c0a6 -ItemType Directory -Force).FullName
$fixture = Join-Path $r 'synthetic-policy.json'
'{"version":1,"rules":[{"provider":"open_ai","model":"synthetic","destination":"https://api.openai.com/v1/responses","uploads":["prompt"]}]}' | Set-Content -LiteralPath $fixture -Encoding utf8NoBOM
$opts = @{
    PackageDirectory = Join-Path $p 'Jueony-0.1.0-win-x64-qa-e3e5e42d'
    ExpectedManifestSha256 = 'ab4ee239b59cebd4719f56b378615ef7d18c947edfc7ed4c2c56eaad78835843'
    PolicyFixture = $fixture
    ScratchDirectory = Join-Path $r 'run-new'
}
./scripts/test-native-editor-institution-policy-kit.ps1 @opts
```

일반 키트의 결과에는 정책 경로가 없었다. 합성 정책의 변조, 누락, 같은 호스트의 미선언 경로는 각각 설치 전 거절됐다. 승인된 키트에서는 기존 설치가 통과했고 키트 정책과 입력 원본의 SHA-256 `44b5be9eacc374be31be04f39cee9796f0fe5e59acc8c20cb725af08d00c3cf9`가 유지됐다. 설치 후에도 사전 검사를 다시 통과했다. [설치·거절 로그](nr-25-n045-policy-kit.txt)

실제 정책 활성화, 사용자 키, 기관망, 서명과 배포는 검수하지 않았다.

기존 `test-native-editor-institution-kit.ps1`도 새 임시 폴더에서 재실행했다. 정책 미포함 기본·선택 Poppler 및 기존 거절 검수 14건이 통과했다.
