# NR-25 2a7a4bae 설치본의 배경·번호·누름틀

앱과 래퍼 소스는 `2a7a4bae8851cae88a0e6d9cd1cc243afbe5260a`와 일치했다. 기존 준비 엔진 매니페스트를 확인하고 고정 Windows GNU 도구 및 worktree 캐시로 `cargo build --manifest-path apps/editor-native/Cargo.toml --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu`를 실행했다. 빌드는 2분 34초에 통과했다. 편집기, 문서 CLI, 업무 CLI가 포함된 오프라인 키트의 패키지 매니페스트 SHA-256은 `fc4e007186b453b31340abf219d9ef1ec841977d9ca4ab6cde435acd6b9c800d`이다. [빌드 영수증](nr-25-2a7a4bae/verification-editor-build.json)

## 재현

Windows PowerShell 7의 별도 빈 폐기 Known Folder에서 실행한다. `-BuildRun`에는 오프라인 키트와 `kit-result.json`이 있어야 한다. 설치 키트에는 문서 CLI가 필요하다.

```powershell
pwsh -File scripts/native-verification/Test-InstalledKeyboardNotes.ps1 -BuildRun build/nr25/main-2a7a4bae -ScratchDirectory build/nr25/main-2a7a4bae/document-menus-fresh -Mode DocumentMenus
```

검수기는 합성 레이아웃 문서를 HWP와 HWPX로 준비한다. 파일 메뉴의 홀수 쪽 단색 배경(1525)에는 `#CFE5FA`, 짝수 쪽 단색 배경(1526)에는 `#EBCDB3`을 설정한다. 편집 메뉴의 문단 번호 설정(1524)에는 `1:1`을 입력한다. 각 형식에서 다음으로 **새 이름으로 저장**을 실행하고 다시 연 문서의 세 대화상자가 해당 값을 표시하는지 확인한다.

누름틀은 형식별 전용 합성 문서를 사용한다. Right를 두 번 처리해 캐럿을 누름틀 시작에 둔 뒤 편집 메뉴의 캐럿 위치의 누름틀 편집(1557)을 실행한다. `기존`을 `새🙂`로 저장한 사본을 다시 열고 대화상자의 초기값을 대조한다.

검수기는 파일·편집 메뉴를 니모닉으로 열어 실제 메뉴 모드를 확인하고 항목을 강조한 뒤 Enter를 보낸다. 문서 CLI는 저장된 사본의 형식을 확인한다. 원본과 설치 패키지는 해시로 대조한다.

## 결과

HWP와 HWPX 모두 재열기 뒤 배경 두 값, 문단 번호, 누름틀 값이 일치했다. 설치 CLI 형식 확인과 합성 원본·설치 파일 해시 재검사도 통과했다. 이 검수에서 홀짝 배경은 각 메뉴의 저장 값으로 확인했으며 다중 쪽 픽셀은 계측하지 않았다. [설치 로그](nr-25-2a7a4bae/document-menus.txt) · [HWP 홀수 배경](nr-25-2a7a4bae/hwp-1525-reopened.png) · [HWPX 짝수 배경](nr-25-2a7a4bae/hwpx-1526-reopened.png) · [HWP 문단 번호](nr-25-2a7a4bae/hwp-1524-reopened.png) · [HWPX 누름틀](nr-25-2a7a4bae/hwpx-1557-reopened.png)

이 검수는 Codex 폐기 Known Folder를 사용했다. 업무·보기 설정의 원자 교체를 지원하는 폐기 Windows 프로필과 WinHTTP IPv4 루프백은 기존 환경 대기 조건이다. 실제 사용자 파일 연결, 서명, 외부 배포는 별도 확인을 기다린다.
