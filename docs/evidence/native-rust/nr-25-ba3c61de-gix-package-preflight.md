# NR-25 ba3c61de Gitoxide 정규 패키지 입력 점검

제품 기준 ba3c61de4e7fa17895aed11e5d02a64769409ef2, 트리 dc638c44961d224e036fdc0b399b5cb7b7a972e1. 제품 Cargo.lock SHA-256은 49d531626da4d68f5f50e99c9497513d38614d12fb39e122fb942097cb7186d7이다. 기존 작업 01의 package-27e4b1bc/source/build/rhwp-wrap/pinned-rhwp에서 준비 매니페스트의 sourceId 2d33cc40da36477e, 256패치, SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539를 읽었다. 캐시의 재빌드와 새 링크는 수행하지 않았다.

접근 가능한 worktree에서 현재 lock 해시를 가진 빌드 영수증으로 발견된 파일은 이번 합성 검수 산출물뿐이었다. 패키저는 엔진과 lock 해시를 대조하지만 정규 앱 소스 커밋과 EXE의 연결을 영수증에서 증명하지 않는다. 정규 인수에는 정확한 빌드 기준 및 GUI·CLI 2종의 SHA-256이 함께 필요하다.

~~~powershell
# 정확한 빌드 인수 경로. 출력은 새 전용 디렉터리를 지정한다.
$pkg = & ./scripts/Package-NativeEditor.ps1 -ReleaseDirectory $verifiedRelease -EngineDirectory $verifiedEngine -BuildEvidence $exactReleaseReceipt -RustCopyright $toolchainCopyright -Version 0.1.0 -IncludeCommandLine -IncludeWorkspaceCommandLine -OutputDirectory $newPayload
$kit = & ./scripts/New-NativeEditorOfflineKit.ps1 -PackageDirectory $pkg.Directory -ExpectedManifestSha256 $pkg.ManifestSha256 -OutputDirectory $newKit
& "$($kit.Directory)/Package-NativeEditor.ps1" -VerifyDirectory $kit.PackageDirectory -ExpectedManifestSha256 $pkg.ManifestSha256
Get-FileHash -LiteralPath (Join-Path $kit.PackageDirectory 'NATIVE-GIX-NOTICES.md')
# 실제 실행한 합성 표적
& ./scripts/test-package-native-editor.ps1 -ScratchDirectory $newSyntheticScratch
~~~

합성 표적 PASS. 포터블 설치에서 Gitoxide 고지 SHA-256 보존을 확인했고 고지 제거 후 동일 매니페스트 검증을 거절했다. 로그 build/nr25/preflight-ba3c61de/notice-regression.log. 실제 Gitoxide 제품 EXE를 패키징하거나 설치하지 않았다.
