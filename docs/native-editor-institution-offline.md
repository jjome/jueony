# 기관 배포용 오프라인 키트와 허용 서버 정책

[NR-25 작업 계획](149-native-rust-work-plan.md) · [휴대 패키지 만들기](native-editor-portable-package.md) · [끝점 분류 데이터](../scripts/native-offline/endpoint-classification.json) · [N045 원래 범위](features/16-architecture-and-validation.md#n045)

기관 PC에는 키트 폴더와 별도로 전달한 기관 선언 파일·SHA-256, 기관에서 승인한 Windows x64용 PowerShell 7 실행 환경이 필요하다. 키트에는 PowerShell 런타임이 들어 있지 않다. 키트 안의 도구가 자산 지문, 고지, 실행 파일 경로, 들어 있는 네트워크 주소, 정책 규칙을 검사하고 정책을 적용한 편집기를 연다.

## 검사 계약

| 대상 | 검사 | 실패 처리 |
| --- | --- | --- |
| 패키지·Poppler·기관 자산 | 선언에 적힌 SHA-256과 파일 목록, 고지 파일, 실행 파일 경로 | 누락·추가·변경 파일이 있으면 중단 |
| 키트에 들어 있는 주소 | 모든 파일의 바이트에서 `http(s)://` 문자열(ASCII, UTF-16, 퍼센트 인코딩)과 제품 서비스 호스트 이름을 찾아 `service`·`reference`·`loopback`으로 분류 | 분류표에 없는 호스트가 하나라도 있으면 중단 |
| 모델 전송 끝점 | 패키지에 들어 있는 모델 끝점은 키트에 기관 정책이 있어야 한다. 정책 규칙이 없으면 `denied-by-policy`, 있으면 `allowed-by-policy` | 정책 없는 키트는 중단 |
| 정책 밖 끝점 | Google 데스크톱 로그인처럼 기관 정책이 다루지 않는 끝점은 선언에 서비스 주소로 적거나 `-AcknowledgedEndpointId`로 명시 | 둘 다 없으면 중단 |
| 정책 규칙 | 공급자·모델·주소가 제품이 실제로 보내는 주소와 글자 단위로 같고, 선언의 서비스 주소에 들어 있어야 한다 | 제품 해석기가 거절할 규칙이면 중단 |
| 선언한 서비스 주소 | 이 제품의 끝점이어야 하고 포트·쿼리·조각을 붙일 수 없다. 서비스 호스트를 참고 주소로 선언할 수 없다 | 중단 |

분류표에 호스트를 추가할 때는 제품이 그 주소를 어떻게 쓰는지 소스에서 확인한 뒤 근거를 함께 적는다. 문자열이 붙어 한 호스트처럼 읽힌 경우는 `acknowledgedRunOnLiterals`에 실제 문자열과 근거를 적어야 통과한다.

## 빌드 PC: 선언과 키트 만들기

패키지 매니페스트 SHA-256은 [휴대 패키지 만들기](native-editor-portable-package.md)에서 보관한 값이다. 정책 파일은 [제품 정책 형식](../apps/editor-native/src/model_runtime/institutional_policy.rs)을 따른다. 규칙이 빈 정책은 모든 모델 전송을 막는다.

```powershell
$declaration = & ./scripts/New-NativeEditorInstitutionDeclaration.ps1 `
  -PackageDirectory $packageDirectory -ExpectedManifestSha256 $trustedManifestSha256 `
  -InstitutionPolicyPath $policyFile -IncludeInstitutionTools `
  -ServiceUrl $allowedDestinations -OutputPath build/rhwp-wrap/institution-declaration.json

$kit = & ./scripts/New-NativeEditorOfflineKit.ps1 `
  -PackageDirectory $packageDirectory -ExpectedManifestSha256 $trustedManifestSha256 `
  -InstitutionDeclaration $declaration.Path -ExpectedInstitutionDeclarationSha256 $declaration.Sha256 `
  -InstitutionPolicyPath $policyFile -IncludeInstitutionTools `
  -OutputDirectory build/rhwp-wrap/Jueony-institution-kit
```

`$allowedDestinations`에는 정책 규칙의 `destination`과 같은 문자열을 넣는다. 키트 생성은 자산 감사와 끝점 감사를 모두 통과해야 폴더를 게시한다. 새 빌드에서 처음 실행할 때는 분류표에 없는 호스트가 나와 키트가 게시되지 않을 수 있다. 그때는 두 명령에서 `-IncludeInstitutionTools`를 뺀 선언과 키트(`$kitWithoutTools`)를 만들고 아래 명령으로 목록만 받아 검토한다.

```powershell
& ./scripts/Test-NativeEditorOfflineEndpoints.ps1 -KitDirectory $kitWithoutTools `
  -Declaration $declarationPath -ExpectedDeclarationSha256 $declarationSha256 -InventoryOnly |
  ConvertTo-Json -Depth 8
```

출고 전 감사 보고서를 남기려면 키트 생성 시 `-EndpointReportPath`에 키트 밖의 새 JSON 파일 경로를 지정한다. 미분류 호스트 때문에 게시가 거절돼도 이 파일에서 해당 입력 파일의 SHA-256과 호스트 문자열의 바이트 위치·길이·인코딩을 확인할 수 있다. 파일·호스트마다 전체 관측 횟수와 앞 32개 위치를 기록한다. 인증서 폐기·발급자 조회 주소는 기관의 Windows 인증서 정책과 망 분리 조건을 함께 검토한다.

`$declaration.Sha256`은 키트와 다른 경로로 기관에 전달한다. 선언 파일은 키트 폴더 밖에 둔다.

## 기관 PC: 검사, 오프라인 실행, 허용 서버 확인

Windows PowerShell 5.1만 있는 PC에서는 기관 시작 스크립트와 설치기를 실행할 수 없다. 배포 담당자는 사전 검수한 PowerShell 7 x64를 기관 이미지에 설치하거나, 기관 승인 오프라인 설치 파일과 별도 경로로 받은 SHA-256을 준비한다. 5.1에서도 `Get-FileHash -LiteralPath $approvedInstaller -Algorithm SHA256`로 설치 파일을 대조할 수 있다. 일치하는 설치 파일로 기관 절차에 따라 로컬에 설치한 뒤 해당 위치의 `pwsh.exe`로 아래 명령을 실행한다. 런타임은 기관 키트의 감사 대상과 구분해서 배포한다.

예를 들어 기본 설치 위치는 `C:\Program Files\PowerShell\7\pwsh.exe`다. 승인한 런타임을 다른 폴더에 설치했다면 그 절대 경로를 사용한다. 아래에서 `$kit`은 대상 PC의 키트 디렉터리 경로이고, `$installRoot`는 미리 만든 설치 상위 폴더다. 선언은 키트 바깥의 로컬 파일로 유지한다.

```powershell
# 1. 끝점과 자산 정적 검사. 실행 파일을 시작하지 않는다.
& $kit/Test-NativeEditorOfflineEndpoints.ps1 -KitDirectory $kit `
  -Declaration $declarationPath -ExpectedDeclarationSha256 $declarationSha256 `
  -ReportPath $evidence/offline-endpoints.json

# 2. 네트워크를 모두 끈 상태에서 설치·CLI·편집기 실행.
& $kit/Test-NativeEditorOfflineRun.ps1 -KitDirectory $kit `
  -Declaration $declarationPath -ExpectedDeclarationSha256 $declarationSha256 `
  -InstallRoot $installRoot -HwpFile $sampleHwp -HwpxFile $sampleHwpx `
  -OutputDirectory $evidence/offline-run -RequireNoNetwork

# 3. 기관망에 연결한 뒤 허용 서버까지의 경로 확인.
& $kit/Test-NativeEditorAllowedServers.ps1 -KitDirectory $kit `
  -Declaration $declarationPath -ExpectedDeclarationSha256 $declarationSha256 `
  -Probe -OutputPath $evidence/allowed-servers.json
```

2번은 설치 사전 검사와 설치, `jueony-doc.exe`의 도움말·검사·형식 변환·PDF 내보내기, `jueony-workspace.exe`의 정책 해석, 두 문서의 편집기 열기·닫기를 실행한다. 편집기가 열려 있는 동안 편집기와 자식 프로세스의 TCP 상대 주소를 표집해 루프백이 아닌 상대가 하나라도 있으면 실패로 기록한다. 실행 전체를 오프라인 검증으로 인정하려면 `offline-run.json`의 `status`가 `OFFLINE_RUN_PASS`이고 `assurance`가 `no-network-interface-up`이어야 한다. GUI를 생략했거나 문서 CLI·정책 해석 검사를 실행할 수 없으면 결과는 `OFFLINE_RUN_PARTIAL`이다. 네트워크가 켜진 채 실행하면 `network-presence-observed`로 남는다. 편집기의 원격 TCP 연결 관측 결과는 실행된 문서별 `gui-no-remote-peer-*` 검사에서 확인한다. 프로세스 계층이나 TCP 조회가 실패하면 문서별 검사에 실패 단계와 오류 ID를 기록한다. `-RequireNoNetwork` 실행은 실패하고, 일반 실행은 해당 검사를 `UNVERIFIED`, 전체를 `OFFLINE_RUN_PARTIAL`로 표시한다. 표집 중 원격 상대 주소가 확인되면 두 모드 모두 실패한다. 현재 Windows 사용자 프로필을 쓰므로 출시 증거는 새 계정에서 만든다.

3번의 `-Probe`는 허용된 호스트마다 이름 풀이, TCP 443 연결, Windows 신뢰 저장소로 검증한 TLS 협상만 한다. HTTP 요청·키·문서 내용은 보내지 않는다. `-Probe`를 빼면 허용 목록만 출력한다. 허용 목록 밖 주소를 제품이 전송 전에 거절하는 동작은 제품 시험 `native_institution_policy_guards_model_menu_dispatch`가 다룬다.

## 기관 PC: 편집기 시작

```powershell
& $kit/Start-NativeEditorInstitution.ps1 -Declaration $declarationPath `
  -ExpectedDeclarationSha256 $declarationSha256 -InstallRoot $installRoot
```

시작할 때마다 키트를 다시 감사하고, 검증된 설치본을 정책 파일 경로와 SHA-256과 함께 연다. Poppler를 동봉한 키트에서는 매니페스트와 파일 지문을 확인한 뒤 편집기에 `pdftotext.exe` 경로를 전달한다. 기관 바로 가기로 시작해 PDF 텍스트 사본을 가져올 수 있다. `-CheckOnly`는 편집기를 열지 않고 같은 검사를 한다.

### 관리용 바로 가기 만들기

대상 PC에서 승인한 `pwsh.exe`를 열고 다음 명령을 실행한다. `$shortcutPath`는 키트와 설치본 바깥에 있는 기존 관리 폴더의 새 `.lnk` 경로다. 사전 검사가 통과하면 현재 PowerShell 실행 파일, 검증한 키트의 시작 스크립트, 선언 경로·SHA-256, 설치 상위 폴더를 절대 경로로 저장한다. 키트 생성 시 명시적으로 승인한 정책 밖 끝점이 있었다면 같은 `-AcknowledgedEndpointId` 목록을 전달한다. 이 단계는 편집기를 열거나 설치 파일을 복사하지 않는다.

```powershell
$launcher = Join-Path $kit 'Start-NativeEditorInstitution.ps1'
& $launcher -Declaration $declarationPath -ExpectedDeclarationSha256 $declarationSha256 `
  -InstallRoot $installRoot -CreateShortcutAt $shortcutPath
```

다음부터 사용자는 이 바로 가기를 열면 된다. 런타임·키트·선언을 옮기거나 승인 지문을 바꿀 때는 해당 PC의 새 경로와 지문으로 바로 가기를 다시 만든다.

## 기관 바로 가기 검증

2026-12-03에 Windows에서 공백과 한글이 포함된 임시 경로에 기관 바로 가기(`.lnk`)를 만들고, 저장된 실행 대상·작업 폴더·인수를 다시 읽었다. 바로 가기의 명령에 `-CheckOnly`를 추가해 실행하자 기관 선언과 지문 검사 결과가 `InstitutionStartVerified`로 반환됐고 설치 폴더는 비어 있었다. 이 시험에는 합성 기관 키트를 사용했다. 실제 기관 PC의 망 분리, 운영 서버, 계정 권한 검수는 남아 있다.

중앙 시험 로그 SHA-256은 `6a2d935d2e9f703a7b3227cf88a435f0ca9a9d21893cedf5a0446ea8c417d50d`이다.

## 한계

- 편집기 EXE를 직접 실행하면 정책 환경 변수가 없어 일반 경로로 동작한다. 기관에서는 위 시작 스크립트만 바로 가기로 배포한다. EXE 단독 실행까지 막으려면 앱이 설치 폴더의 기관 표식을 읽도록 고쳐야 하며 이 작업 범위 밖이다.
- 정적 검사는 실행 중에 조립되는 호스트 이름을 볼 수 없다. 오프라인 실행 검사의 TCP 표집으로 보완하지만 표집 간격보다 짧은 연결과 Windows DNS 서비스가 대신 수행한 이름 풀이는 잡지 못한다. 방화벽 로그가 있으면 함께 남긴다.
- 37차에 공식 릴리스와 실제 Poppler를 포함한 51개 파일을 조사했다. 미분류 호스트 17개가 남아 키트 게시가 거절됐다. 깨끗한 기관 Windows에서의 오프라인 실행은 미검수다. [37차 기관용 PDF 도구 검수 기록](evidence/native-rust/integration-round35-37-20261203.md#기관용-pdf-도구)

## 회귀 시험

```powershell
pwsh -File scripts/test-native-editor-offline-endpoints.ps1 `
  -ScratchDirectory build/rhwp-wrap/offline-endpoints-qa
```

합성 PE 헤더에 호스트 문자열을 넣어 10가지 경우(끝점 없음, 정책 없는 모델 끝점, 전체 차단 정책, 정확한 허용 주소, 제품에 없는 주소와 모델, 미분류 호스트, 참고·루프백 분류, 정책 밖 끝점의 명시 승인, 붙은 호스트 문자열, 서비스 호스트의 참고 선언)를 확인한다. 기존 [기관 키트 감사 회귀](../scripts/test-native-editor-institution-kit.ps1)와 [정책 키트 회귀](../scripts/test-native-editor-institution-policy-kit.ps1)는 그대로 통과해야 한다.
