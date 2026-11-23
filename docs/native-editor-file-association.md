# Windows 사용자용 Jueony 연결 파일

[NR-25 작업 계획](149-native-rust-work-plan.md) · [연결 파일 생성기](../scripts/New-NativeEditorAssociation.ps1) · [휴대 패키지](native-editor-portable-package.md)

명시한 HWP·HWPX 시작 인수를 지원하는 Windows x64 휴대 패키지로 연결 파일을 만든다. 생성기는 별도로 보관한 SHA-256을 기존 패키지 검증기에 전달한다. 검사에 통과한 GUI 실행 파일의 절대 경로를 사용한다. 생성과 테스트 단계에서는 패키지 EXE를 실행하거나 Windows 레지스트리에 가져오지 않는다. [편집기 시작 인수](../apps/editor-native/.dosa/launch_arguments.md)

## 생성

패키지를 실제로 보관할 로컬 폴더에서 확인한다. 출력은 기존 로컬 부모 폴더 아래의 새 이름이어야 한다. 패키지 경로에 들어 있는 `%`는 Windows Shell의 인수 치환과 겹치므로 경로에 `%`가 없는 위치를 사용한다.

```powershell
$files = & ./scripts/New-NativeEditorAssociation.ps1 `
  -PackageDirectory $packageDirectory `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -OutputDirectory build/rhwp-wrap/jueony-open-with
```

새 폴더에 `register-jueony-open-with.reg`와 `remove-jueony-open-with.reg`가 함께 들어간다. 두 파일은 UTF-16LE BOM과 Windows CRLF 줄바꿈을 사용한다. 스크립트는 새 폴더와 두 파일 경로를 반환한다. 두 파일을 쓴 뒤 같은 부모 안에서 폴더 이름을 바꾸며 기존 출력은 덮어쓰지 않는다. 휴대 패키지를 이동하면 등록 파일의 실행 경로도 달라지므로 새 위치에서 다시 생성한다. 제거 파일은 같은 사용자에서 이 ProgID로 등록한 연결을 정리하는 용도다.

## 사용 계약과 로컬 IPR

| 파일 | 레지스트리에 적용했을 때의 범위 |
| --- | --- |
| `register-jueony-open-with.reg` | `HKEY_CURRENT_USER\Software\Classes\Jueony.NativeEditor.Document.1`을 등록한다. `shell\open\command`는 `"EXE" "%1"` 형태로 실행 파일과 문서 인수를 각각 인용한다. `.hwp`·`.hwpx`의 `OpenWithProgids`에는 Jueony ProgID 이름의 빈 값을 추가한다. `AllowSilentDefaultTakeOver`가 기본 처리기 자동 결정에서 이 ProgID를 제외한다. |
| `remove-jueony-open-with.reg` | `.hwp`·`.hwpx`의 `OpenWithProgids`에서 Jueony 이름의 값만 없애고 Jueony ProgID 키를 제거한다. |

현재 사용자 `Software\Classes`는 Windows가 파일 연결을 조회할 때 병합하는 사용자 범위다. 생성 파일의 변경 범위는 Jueony ProgID와 그 이름을 가진 두 `OpenWithProgids` 값으로 한정한다. 확장자의 기본값, `UserChoice`, 한컴 및 다른 응용 프로그램의 키, 컴퓨터 전체 설정은 이 범위에서 제외한다. [Open With 등록](https://learn.microsoft.com/en-us/windows/win32/shell/how-to-include-an-application-on-the-open-with-dialog-box) · [ProgID 설정](https://learn.microsoft.com/en-us/windows/win32/shell/fa-progids) · [Shell 명령 인용](https://learn.microsoft.com/en-us/windows/win32/shell/fa-verbs) · [사용자 클래스 병합](https://learn.microsoft.com/en-us/windows/win32/sysinfo/merged-view-of-hkey-classes-root)

## 검수

```powershell
& ./scripts/test-native-editor-association.ps1 `
  -PackageDirectory $packageDirectory `
  -ExpectedManifestSha256 $trustedManifestSha256 `
  -ScratchDirectory build/rhwp-wrap/jueony-open-with-qa
```

테스트는 신뢰하는 패키지 사본을 한글·공백이 들어 있는 새 임시 경로에 두고 두 `.reg` 파일을 텍스트로 검사한다. 인용과 허용 키 범위, 제거 대상, 잘못된 지문에서 출력이 생기지 않는지, 이미 있는 출력 폴더와 파일의 SHA-256 보존을 확인한다. 별도 Windows 사용자나 VM에서 실제 Open With 표시, 연결로 두 형식 열기, 기존 기본 앱 유지와 제거를 확인하는 검수는 미실행 상태다.

실제 Windows 휴대 패키지를 한글·공백·이모지 경로로 옮겨 등록 파일과 제거 파일을 검증했다. `build/rhwp-wrap/test-native-editor-association.log` SHA-256은 `24fd5bfb4586f68410beb075fccdc97bef7aaa898c11fb3f8308508b605d40ff`다. 이 검증은 생성한 파일의 바이트를 확인했고 레지스트리를 변경하지 않았다.
