# Windows 오프라인 휴대 설치와 업데이트

[NR-25 작업 계획](149-native-rust-work-plan.md) · [휴대 설치 스크립트](../scripts/Install-NativeEditorPortable.ps1) · [패키지 생성 및 검증](native-editor-portable-package.md)

별도로 확보한 매니페스트 SHA-256으로 로컬 휴대 패키지를 확인한다. Windows x64와 PowerShell 7에서 선택한 기존 로컬 폴더 아래에 `Jueony-<버전>-win-x64`를 만든다. 같은 설치 폴더에 여러 버전을 둘 수 있다. 새 버전을 열기 전까지 기존 실행 경로와 파일 연결은 그대로 사용된다. [Windows 사용자용 연결 파일](native-editor-file-association.md)

## 설치

저장소가 없는 Windows x64 환경으로 옮길 때는 준비 환경에서 설치 키트를 만든다. 대상에는 PowerShell 7이 필요하다. 키트에는 검증된 패키지와 설치·검증·연결 파일 생성 스크립트가 들어간다. 스크립트는 신뢰할 수 있는 소스에서 확보하고, 패키지 지문은 별도 경로로 전달한다. 지문은 `package` 폴더에 적용된다.

```powershell
$kit = & ./scripts/New-NativeEditorOfflineKit.ps1 `
  -PackageDirectory $packageDirectory `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -OutputDirectory $kitDirectory

# 대상 환경에서 키트 폴더를 현재 위치로 설정한 뒤 실행한다.
$installed = & ./Install-NativeEditorPortable.ps1 `
  -PackageDirectory ./package `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -InstallRoot $installRoot
```

`$packageDirectory`는 검증할 릴리스 폴더다. `$trustedManifestSha256`은 따로 보관한 지문이며 `$installRoot`는 설치할 기존 로컬 폴더다. 부모 경로나 패키지 파일에 재분석 지점이 있으면 설치할 수 없다. 새 버전 폴더가 이미 있으면 기존 데이터를 보존하고 실패한다.

```powershell
$installed = & ./scripts/Install-NativeEditorPortable.ps1 `
  -PackageDirectory $packageDirectory `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -InstallRoot $installRoot

& ./scripts/Package-NativeEditor.ps1 `
  -VerifyDirectory $installed.Directory `
  -ExpectedManifestSha256 $trustedManifestSha256
```

성공하면 설치 폴더, 버전, 확인 지문 및 편집기 경로를 반환한다. 패키지에 CLI가 있으면 그 경로도 반환한다. 설치 스크립트의 쓰기 범위는 지정한 설치 폴더의 새 버전과 해당 설치의 스테이징 폴더다. 실제 편집기 실행은 기존 Windows 사용자 프로필 규칙을 따른다. [프로필 위치](../apps/editor-native/.dosa/profile_directory.md)

## 기관 자산 선언으로 키트 게시 제한

준비 환경에서 기관 배포용 키트를 만들 때 `-InstitutionDeclaration`과 `-ExpectedInstitutionDeclarationSha256`를 함께 지정할 수 있다. [기관 자산 선언 형식](evidence/native-rust/nr-25-n045-institution-kit.md)

```powershell
$kit = & ./scripts/New-NativeEditorOfflineKit.ps1 `
  -PackageDirectory $packageDirectory `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -OutputDirectory $kitDirectory `
  -InstitutionDeclaration $absoluteDeclarationPath `
  -ExpectedInstitutionDeclarationSha256 $trustedDeclarationSha256
```

생성기는 복사된 앱 패키지, 동봉한 Poppler, 설치 스크립트와 선언의 자산 목록을 스테이징에서 검사한다. 불일치하면 최종 키트 폴더를 게시하지 않는다. 성공 시 `InstitutionDeclarationSha256`을 반환한다. 선언은 배포 관리자가 별도로 승인하고 전달하는 파일로 유지한다. Poppler를 동봉할 때는 기존 두 Poppler 인수도 지정한다.

기관 배포용 정책을 동봉하려면 키트 생성에 `-InstitutionPolicyPath $absolutePolicyPath`도 지정한다. 승인된 선언의 자산 목록에 `institution/policy.json`과 정책의 SHA-256을 넣고, `runtimePaths.institutionPolicy`에 같은 상대 경로를 지정한다. 생성기는 정책을 스테이징에 복사한 뒤 선언의 지문과 승인 목적지를 확인한다. 성공 결과의 `InstitutionPolicyPath`는 동봉된 경로를 반환한다. 이 단계에서는 정책을 앱이나 사용자 세션에 적용하지 않는다.

## 설치 전 읽기 전용 점검

기관망으로 키트를 옮긴 뒤 설치하지 않고 로컬 패키지의 지문과 설치 예정 위치를 확인하려면 `-CheckOnly`를 지정한다. 실제 설치와 같은 패키지 검증, 로컬 경로 검사, 같은 버전 폴더의 충돌 검사를 수행한다.

```powershell
$plan = & ./Install-NativeEditorPortable.ps1 `
  -PackageDirectory ./package `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -InstallRoot $installRoot `
  -CheckOnly
$plan.PlannedDirectory
```

`PreflightPassed`는 검사 시점의 패키지와 경로가 조건을 충족했다는 뜻이다. 설치 폴더를 만들지 않으므로 대상의 실제 쓰기 권한이나 남은 공간, 편집기 실행 가능 여부는 확인하지 않는다. 설치할 때는 같은 인수에서 `-CheckOnly`를 빼면 검사를 다시 수행한 뒤 설치한다.

## 설치 직후 편집기 열기

실제 설치 명령에 `-LaunchEditor`를 추가하면 검증된 버전 폴더에서 편집기를 바로 시작하고 `EditorProcessId`를 반환한다. 같은 PowerShell에서 검증해 설정한 Poppler와 설치 명령에 전달한 기관 정책 경로·지문은 편집기 프로세스에 상속된다. 기존 설치를 다시 검증해 열려면 `-ReuseVerifiedInstall -LaunchEditor`를 함께 지정한다. `-CheckOnly`와는 함께 쓸 수 없다. 프로세스 시작이 실패해도 검증을 마치고 게시한 설치는 유지된다.

## 이미 설치된 동일 패키지 사용

자동화에서 설치 명령을 다시 실행할 때 `-ReuseVerifiedInstall`을 지정하면 동일한 버전 경로의 설치를 재사용할 수 있다.

```powershell
$installed = & ./Install-NativeEditorPortable.ps1 `
  -PackageDirectory ./package `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -InstallRoot $installRoot `
  -ReuseVerifiedInstall
$installed.Reused
```

기존 폴더는 동일한 신뢰 매니페스트 지문, 파일 목록, 각 파일의 SHA-256을 다시 확인한 뒤 반환한다. 지문이 다르거나 파일이 변경됐으면 실패한다. 재사용 시에는 파일을 복사하거나 기존 설정을 변경하지 않는다. 새 버전 경로가 없으면 정상 설치를 수행한다. `-CheckOnly`와 함께 사용하면 기존 설치가 확인됐을 때 `ExistingInstallVerified`를 반환한다. 이 옵션을 생략하면 동일 버전 경로는 기존대로 충돌로 처리한다.

## 사용 계약과 로컬 IPR

1. 기존 패키지 검증기로 입력 매니페스트의 신뢰 지문, 파일 목록, 각 파일의 바이트와 GUI 실행 파일을 검증한다.
2. 설치 루트에 새 `.jueony-install-*` 폴더를 만들고 검증된 매니페스트의 파일만 복사한다. 복사된 폴더를 같은 신뢰 지문으로 다시 검증한다.
3. 같은 설치 루트에서 새 버전 이름으로 폴더를 이동한다. 새 이름이 점유되면 이동에 실패하며 기존 폴더는 보존된다.

새 버전은 폴더 이동이 완료된 뒤에 실행 경로로 사용할 수 있다. 게시 전에 설치가 중단되면 기존 버전에서 계속 작업할 수 있다. 강제로 프로세스를 종료하면 해당 실행의 스테이징 폴더가 남을 수 있다. 새로 설치를 시도하면 별도 스테이징 폴더를 사용한다. 이전 버전으로 돌아갈 때는 기존 실행 파일 경로를 사용한다.

## 업무 가져오기 CLI

패키지 생성 시 `-IncludeWorkspaceCommandLine`을 지정하면 `jueony-workspace.exe`가 해시 검증 대상에 포함된다. `-IncludeCommandLine`으로 추가하는 문서 CLI와 함께 사용할 수 있다. 설치 결과의 `WorkspaceCommandLineExecutable`에서 설치된 경로를 얻는다.

```powershell
& $installed.WorkspaceCommandLineExecutable --help
& $installed.WorkspaceCommandLineExecutable preview $exportAbsolutePath
& $installed.WorkspaceCommandLineExecutable import $exportAbsolutePath $profileAbsolutePath $reviewedDigest
& $installed.WorkspaceCommandLineExecutable inspect $profileAbsolutePath
```

격리 검수에서는 합성 익스포트와 worktree의 전용 임시 대상 폴더를 사용한다. 미리보기의 업무 요약과 SHA-256을 확인한 뒤 가져오기 인수로 전달한다.

## 기관 전송 정책 오프라인 점검

관리자가 제공한 정책을 배포하기 전에 업무 CLI의 `inspect-institution-policy`로 확인할 수 있다. 이 명령은 정책 파일의 절대 로컬 경로를 받고, 앱이 실제 요청에 쓰는 정책 해석 규칙으로 검증한다.

```powershell
& $installed.WorkspaceCommandLineExecutable inspect-institution-policy $absolutePolicyPath
```

출력에는 정책 바이트의 SHA-256, 전체 차단 여부, 목적지 수와 목적지별 모델 항목 수가 들어간다. 배포 관리자가 별도로 제공한 지문과 비교한다. 이 명령은 정책을 설치하거나 사용자 설정을 저장하지 않으며 서버에 연결하지 않는다. 실제 앱에서는 관리자가 기존 `JUEONY_INSTITUTION_POLICY` 설정으로 해당 파일을 지정한다.

설치할 때 `-InstitutionPolicyPath` 및 `-ExpectedInstitutionPolicySha256`를 함께 지정하면, 신뢰 지문과 일치하는 기존 정책 파일을 성공한 설치 또는 동일 패키지 재사용 뒤 현재 PowerShell 세션에 연결한다.

```powershell
$installed = & ./Install-NativeEditorPortable.ps1 `
  -PackageDirectory ./package `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -InstallRoot $installRoot `
  -InstitutionPolicyPath $absolutePolicyPath `
  -ExpectedInstitutionPolicySha256 $trustedPolicySha256
$installed.InstitutionPolicy
```

나중에 이 세션에서 시작하는 편집기가 `JUEONY_INSTITUTION_POLICY` 경로와 `JUEONY_INSTITUTION_POLICY_SHA256` 신뢰 지문을 상속한다. 앱은 한 번 열어 읽은 정책 바이트의 SHA-256을 확인하고 그 바이트를 해석한다. 지문 형식이 잘못됐거나 파일이 없거나 지문이 달라지면 전송을 차단한다. 기존에 정책 경로만 지정하는 배포도 계속 지원한다. 정책 파일과 설치 패키지에는 쓰지 않으며 Windows 사용자나 시스템 환경에도 저장하지 않는다. `-CheckOnly`는 같은 정책 파일을 확인하고 경로와 지문을 반환하되 세션 설정을 적용하지 않는다. 정책의 해석과 요청별 허가 여부는 실제 앱에서 기존 정책 규칙으로 검사한다.

## PDF 참고자료

기본 휴대 키트에서 PDF 참고자료를 쓰려면 신뢰할 수 있는 로컬 `pdftotext.exe`와 실행에 필요한 DLL을 준비한다. 키트 생성 시 `-PopplerDirectory`와 별도로 확보한 `-ExpectedPopplerManifestSha256`을 함께 지정하면 준비 파일이 선택 의존성으로 복사된다. 입력은 하위 폴더가 없는 디렉터리다. `pdftotext.exe`, 필요한 DLL, `THIRD_PARTY_NOTICES.txt`, `poppler.json`을 준비한다. 매니페스트는 `{"schema":1,"files":[{"name":"pdftotext.exe","sha256":"…"}]}` 형식으로, 자신을 제외한 전체 파일의 SHA-256을 나열한다. 키트 생성기가 읽는 입력은 로컬 파일이며 도구를 다운로드하지 않는다.

아래 진단은 해시를 대조한 다음 현재 Windows에서 합성 PDF의 첫 페이지를 추출한다. 편집기를 시작할 PowerShell 세션에서 `-ConfigureSession`을 지정하면 검증된 절대 경로가 `JUEONY_PDFTOTEXT`에 설정된다. PATH에서 EXE를 찾을 수 있어도 명시 설정 전에는 PDF 참고자료를 표시하지 않는다.

```powershell
$pdf = & ./Test-NativeEditorPoppler.ps1 -Directory ./poppler `
  -ExpectedManifestSha256 $trustedPopplerManifestSha256 -PdfFixture $syntheticPdf -ConfigureSession
& $installed.EditorExecutable
```

키트 생성 결과의 `PopplerDirectory`와 `PopplerVerifier`는 키트에 실제 포함된 자산과 검증기 위치를 반환한다. `-ConfigureSession`은 지문 확인과 요청한 합성 PDF 진단이 모두 성공한 뒤 현재 PowerShell 세션에만 절대 경로를 설정한다. `-PdfFixture`를 생략하면 실행 없이 지문을 확인하고 경로를 연결한다. 연결 후에 자산을 교체했다면 다시 검증한다.

PDF 검색에는 활성 업무·채팅과 합성 또는 승인된 자료가 있는 연결 폴더가 필요하다. PDF 검색·발췌는 로컬에서 수행된다. AI 외부 전송은 별도의 승인 경로를 거친다.

## 격리 검수

아래 테스트에는 실제 휴대 릴리스 패키지와 검수용으로 작성한 HWP·HWPX가 필요하다. 기존 패키지와 입력은 읽기만 하며 실행에는 새 검수 폴더의 사본을 사용한다. 두 버전 레이블의 검증은 같은 릴리스 실행 파일을 사용한다.

```powershell
& ./scripts/test-native-editor-portable-install.ps1 `
  -PackageDirectory $packageDirectory `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -HwpFixture $hwpFixture -HwpxFixture $hwpxFixture `
  -ScratchDirectory build/rhwp-wrap/jueony-portable-install-qa
```

테스트는 잘못된 지문, 변조된 입력 파일과 기존 버전의 중복 설치를 거절하는지 확인한다. 새 버전의 사본 검증을 마치고 게시하기 직전에 테스트 자식 프로세스만 강제 종료한다. 이전 복사본의 지문과 두 형식의 실제 CLI 열기를 다시 확인하고, 새 설치를 재시도해 양쪽 버전을 검증한다. Windows가 검수 폴더 내부 정션 생성을 허용하면 입력·설치 루트의 링크 거절도 확인한다.

`-GuiSmoke -DisposableProfileRoot $profileRoot`는 대화형이고 폐기 가능한 Windows 검수 프로필에서 사용한다. 실제 Windows `LocalApplicationData` Known Folder가 지정한 프로필 루트와 같거나 그 하위에 있고 기존 Jueony 데이터가 없을 때 합성 문서 경로로 각 설치판 창을 열고 문서 제목을 확인한다. GUI 스모크에는 명시한 문서 시작 인수를 지원하는 릴리스가 필요하다. 해당 Windows 격리 환경과 재분석 지점 생성 권한을 사용할 수 없는 검수에서는 각각 `NOT_RUN`으로 남긴다. [명시적 문서 시작 계약](../apps/editor-native/.dosa/launch_arguments.md)

`-ProfileSmoke`를 `-GuiSmoke`와 함께 지정하면 합성 schema 1 보기·업무 스냅샷을 같은 폐기 프로필에 만들고 GUI에서 실제 저장을 시도한다. 합성 HWPX 복구 스냅샷도 시작 복구 메뉴에서 열어 새 HWPX로 저장하고, CLI로 원본과 저장본을 대조한다. 보기·업무 검사는 보기 설정 저장 명령을 제공하는 릴리스와 Known Folder 내 원자적 파일 교체 권한이 필요하다. 성공한 스냅샷과 복구 문서는 검수 폴더에 남긴다.

탭과 쪽 나누기 명령을 제공하는 릴리스에서는 `-GuiSmoke -TabbedPageBreakSmoke`로 새 탭의 쪽 나누기를 검사할 수 있다. 원본을 연 뒤 빈 탭에 쪽 나누기를 삽입하고 새 HWPX로 저장한다. CLI에서 저장본이 2쪽인지 확인하고, 새 탭을 닫은 뒤 원래 문서 제목과 원본 해시를 대조한다.

실제 Windows 릴리스 바이트의 두 시험 버전에서 검증한 설치를 게시 직전에 중단했다. 이전 버전으로 HWP·HWPX를 다시 열고, 재시도해 새 버전을 설치했다. `build/rhwp-wrap/test-native-editor-portable-install.log` SHA-256은 `88a1a217289ef41f15c634eb5a7d19cad6a39fc75a9e1313ccce5a42807b92b3`다. 실제 GUI와 정션 검사는 보고서에 미실행으로 표시했다.
