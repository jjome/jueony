# Windows 네이티브 휴대 패키지

[NR-25 작업 계획](149-native-rust-work-plan.md) · [패키지 스크립트](../scripts/Package-NativeEditor.ps1) · [Windows 회귀 스크립트](../scripts/test-package-native-editor.ps1)

Windows x64 릴리스 파일을 새 폴더에 모은다. PowerShell 7을 실행하는 빌드 PC에 고정 엔진, GNU Rust 도구, Cargo 잠금과 릴리스 빌드 결과가 있어야 한다. 패키지 단계는 로컬 파일만 읽으며 새 폴더를 만든다. 대상 PC에서는 패키지의 편집기 실행 파일을 열 수 있다. 복구·업무·모델 키 데이터는 앱이 사용하는 Windows 사용자 프로필 경로를 따른다. [사용자 데이터 경로](../apps/editor-native/.dosa/profile_directory.md)

## 재현

구형 업무는 편집기의 **업무 및 채팅 → 이전 업무 가져오기**에서 사용자가 지정한 UTF-8 v1 JSON으로 가져온다. 공개 형식 식별자는 `jueony-webview-workspace-export`다. 오프라인 검증용 `jueony-workspace.exe`는 별도 빌드 대상이며, 현재 패키지의 `-IncludeCommandLine`은 문서용 `jueony-doc.exe`를 포함한다. [구형 업무 파일 형식과 CLI 도움말](evidence/native-rust/nr-18-legacy-profile-import.md)

저장소 루트에서 같은 체크아웃의 잠금 파일과 릴리스 산출물을 사용한다. `-OutputDirectory`의 부모는 기존 로컬 폴더, 출력은 비어 있는 새 이름이어야 한다. `-Version`에는 릴리스 기록의 버전을 넘긴다. CLI를 포함하려면 같은 빌드의 `jueony-doc.exe`가 있어야 한다.

```powershell
pwsh -File scripts/Build-RhwpWrap.ps1 -Action Build -Component Editor -Release -Offline

$package = & ./scripts/Package-NativeEditor.ps1 `
  -ReleaseDirectory build/rhwp-wrap/target/x86_64-pc-windows-gnu/release `
  -EngineDirectory build/rhwp-wrap/pinned-rhwp `
  -BuildEvidence build/rhwp-wrap/verification-editor-build.json `
  -RustCopyright .tools/rustup/toolchains/1.93.1-x86_64-pc-windows-gnu/share/doc/rust/COPYRIGHT-library.html `
  -Version 0.1.0 `
  -OutputDirectory build/rhwp-wrap/Jueony-0.1.0-win-x64 `
  -IncludeCommandLine
```

빌드가 준비한 영수증의 `release` 프로필, Windows x64 대상, rhwp 커밋·소스 ID·패치 수 및 엔진 매니페스트와 `Cargo.lock`의 SHA-256을 확인한다. 최종 EXE 바이트의 지문은 패키지 단계에서 측정한다. 출력에는 GUI EXE와 선택한 CLI EXE, 빌드 영수증, 엔진 매니페스트, `Cargo.lock`, Jueony·rhwp·Rust 라이브러리·vendored `svg2pdf` 원문 고지가 들어간다. 파일명, 크기와 SHA-256을 ASCII 순서로 `package.json`에 기록한다. 입력이 같으면 출력 경로와 관계없이 매니페스트 바이트가 같다.

빌드 호스트는 `$package.ManifestSha256` 값을 패키지와 별도로 신뢰하는 릴리스 기록에 보관한다. 동일한 검증 스크립트를 사용해 대상 폴더의 상태를 확인할 수 있다. `-ExpectedManifestSha256`을 생략하면 폴더와 그 폴더의 매니페스트 간 일치 여부를 확인한다. 알고 있는 지문을 함께 넘기면 매니페스트 자체도 대조한다. 검증은 EXE를 시작하거나 파일을 쓰지 않는다.

```powershell
& ./scripts/Package-NativeEditor.ps1 `
  -VerifyDirectory $package.Directory `
  -ExpectedManifestSha256 $package.ManifestSha256

# GUI 실행 또는 CLI 초기 동작 확인
& (Join-Path $package.Directory 'jueony-editor-native.exe')
& (Join-Path $package.Directory 'jueony-doc.exe') --help
```

## 사용 계약과 로컬 IPR

| 의도 | 절차 |
| --- | --- |
| 실제 배포할 파일을 정한다 | 명시한 릴리스의 지정 EXE와 대응하는 고정 엔진·잠금·라이선스 파일만 수집한다. 입력은 기존 로컬 일반 파일이어야 한다. |
| 입력과 기존 대상을 보존한다 | 새 대상의 같은 부모에 스테이징 폴더를 만들고 읽기 검증 뒤 디렉터리를 이동한다. 실패하면 생성한 스테이징 파일을 정리하며 기존 대상을 덮어쓰지 않는다. |
| 결과를 검사한다 | 고정 파일 집합, SHA-256, 파일 크기, 옮긴 엔진 증거와 PE32+ 헤더를 확인한다. 재분석 지점, 추가 파일, 잘못된 파일명과 다른 대상 아키텍처를 거절한다. |

```powershell
pwsh -File scripts/test-package-native-editor.ps1 `
  -ScratchDirectory build/rhwp-wrap/portable-package-qa
```

회귀 실행은 새 검증 폴더를 남긴다. 합성 PE 헤더는 파일 무결성과 입력 검증을 위한 자료다. 실제 릴리스의 앱 실행과 하위 Windows 버전 검증은 릴리스 검수에서 수행한다.

## Windows x64 실제 릴리스 검증

공식 오프라인 release 빌드 다음, GUI 및 CLI를 모두 포함한 0.1.0 패키지의 파일 지문과 알려진 매니페스트 SHA-256 `ab4ee239b59cebd4719f56b378615ef7d18c947edfc7ed4c2c56eaad78835843`을 대조했다. PATH에 Windows 기본 디렉터리만 두고 배포 폴더의 CLI 도움말과 실제 HWP·HWPX의 1~2쪽 조회를 실행했다. 두 문서 모두 2쪽, 둘째 쪽 표 1개와 셀 4개를 반환했고, 양쪽 실행 파일과 원본 문서 바이트가 유지됐다.

합성 배치 회귀 로그 `build/rhwp-wrap/test-native-portable-package.log` SHA-256은 `4524ef7f477ce9e431a428e80bdc3e16550586cee0b1f56a28489c4c7f574995`다. 실제 release 검증 로그 `build/rhwp-wrap/native-portable-package-release-smoke.log` SHA-256은 `5533cd20406f036968205f596d1999f03ef4b72091b5b5443b174e508c1806cd`다.

## 설치 및 업데이트 검수

기관 배포용 키트의 주소 분류, 허용 서버 정책, 오프라인 실행 검사와 정책을 물린 시작 절차는 [기관 배포용 오프라인 키트와 허용 서버 정책](native-editor-institution-offline.md)에 있다.

별도 Windows 사용자 또는 새 VM에서 실행 파일 서명, 네트워크를 끈 새 문서·HWP·HWPX 열기·저장, 글꼴 폴백, 파일 연결과 이전 사용자 프로필의 데이터 처리 방식을 검증한다. 업데이트 도입 시 서명된 릴리스 기록, 중단 후 이전 버전 실행, 상태 파일 호환성과 제거 절차를 검증한다. 실제 실행 파일과 전이 의존 라이선스의 최종 대조는 배포 구성의 검사 절차를 따른다. [라이선스 구성 검수](06-license-inventory.md)
