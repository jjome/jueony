# NR-26 780f029d 승인·입력·설치 독립 검수

작업 17 · NR-26/R15 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

제품 기준은 `780f029d8cea3a0f189ccf80a31fb9a2ede19f64`다. Git 아카이브 SHA-256은 `bdc839071acf59fa0c7176a33fca9098ff1c2fd52669b1b187a9365e3f9a83ee`다. `b3d0c0a6`의 준비 엔진을 별도 복사하고 패치 254개의 이름과 해시를 기준과 대조했다. 엔진 기준은 `1a76570e833917d15817415a53c09ad61ab3203f`, 입력 ID는 `51a97fdb577378f1`, 매니페스트 SHA-256은 `9b94613637f85d89e9cff01b2e426965887528a7447e86f23c3475b31994ae30`다.

## 실행 범위

제품 소스와 Windows 시험용 소스는 같은 아카이브를 사용했다. 정규 바이너리는 Cargo 기본 기능으로 빌드하고, 격리 Win32 프로브는 별도 테스트 기능을 사용해 컴파일한다. 실제 설치 GUI는 N045의 설치본 실행 단계로 구분한다. [고정 도구 환경](nr-26-release-checkpoint-probe.md)

```powershell
$root = 'build/task17/780f029d'
$cargoArgs = '--release','--locked','--offline','--target','x86_64-pc-windows-gnu',
  '--jobs','2','--manifest-path',"$root/source/apps/editor-native/Cargo.toml",
  '--target-dir',"$root/cargo-target"
& $fixedCargo build @cargoArgs --lib --bins
& $fixedCargo test @cargoArgs --all-targets --no-fail-fast -- --test-threads=1
& $fixedCargo test @cargoArgs --no-run --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests --message-format=json
# 위 Cargo JSON의 편집기 테스트 실행 파일을 editor-app-tests.exe로 복사한다.
& "$root/source/scripts/Verify-NativeWindowsMinimum.ps1" -Probe "$root/editor-app-tests.exe" `
  -OutputDirectory "$root/g003" -MingwBinDirectory $mingwBin
& ./scripts/Verify-NativeR15Desktop.ps1 -Probe "$root/editor-app-tests.exe" `
  -OutputDirectory "$root/desktop-repeat" -MingwBinDirectory $mingwBin -ApprovedCopiesAndInputs
```

N045는 같은 기준의 정규 바이너리를 `Package-NativeEditor.ps1 -IncludeCommandLine -IncludeWorkspaceCommandLine`으로 패키징하고, 같은 기준의 `test-native-editor-institution-policy-kit.ps1`을 합성 정책과 HWP·HWPX 자료로 실행한다. 설치 GUI 실행은 스크립트에서 비어 있는 폐기 Windows Known Folder를 확인한 경우에만 진행한다. [N045 재현 계약](nr-25-main-62f0c52a-policy-install.md)

## 정규 릴리스와 실제 설치 GUI

- 정규 Windows 릴리스 `cargo build … --lib --bins` 종료 0. 편집기와 두 CLI를 생성했다. `release.log` SHA-256 `f5836ac4f95663aa5d79818959020b9a0f21e0a77a7b35f3eeccdae7308a8244`, 편집기 EXE SHA-256 `ad2d189587b3842490d9c16b2012194464e0ed4c7f555873fd3d70d97eb18512`.
- N045 설치 CLI와 실제 설치 GUI 모두 종료 0. 무정책 기본 키트, 변조·누락 자산과 미선언 URL 거절, 고지 파일 8개와 설치 목록, 설치 정책 해시, HWP·HWPX 각각 2쪽의 CLI 검사, 원본·임시 문서 사본 해시를 확인했다. 실제 설치된 `jueony-editor-native.exe`가 폐기 Known Folder에서 두 형식을 열고 정상 종료했다.
- 패키지 매니페스트 SHA-256 `09faa8bf96659fd00065e2a6475ed7350048829cb145071ba7b6ac887d01f2c1`. `n045-cli.log` SHA-256 `433d6b3f08edf84397e1799da1e7cba096761cce3b634e7374f26c7a314851c8`. `n045-gui.log` SHA-256 `922871bf6a768b34be808f0092662caf78c8be39d1846265f6aaffdadcd5fb48`. 로그와 JSON 영수증은 `build/task17/780f029d/`에 있다.

## 기본 Cargo 회귀

`cargo test --release --locked --offline --all-targets --no-fail-fast -- --test-threads=1` 종료 0. Cargo가 실행한 51개 타깃 모두 요약을 남겼다. 394건 통과, 실패 0건, 기본 제외 27건. WinRT PDF 래스터와 메모리 DC의 선택 쪽 순서·색상 검사가 통과했다. 기본 제외에는 대화형 Windows, 신뢰된 로컬 PDF 도구·자료, 링크 권한과 전용 자식 테스트가 포함된다. `default-tests.log` SHA-256 `44fcd92e4e72df42f8382932f6b72e5cfc86d3f6ee934eea7d3c183389caa985`.

## 격리 Win32 테스트 실행 파일

두 실행기에 동일한 `editor-app-tests.exe`를 사용했다. SHA-256은 `4145609856bad679fc5c1f303783e9680993c2fe2dace0add02288162ac086c2`다. 각 자식에 격리 임시 프로필을 지정했다. 전체 검수 뒤 정규 릴리스 바이너리 3개의 해시가 빌드 직후와 일치했다.

- **G003 3/3 통과, 종료 0.** 두 형식 쪽 나누기와 재열기, 중첩 셀 캐럿과 F5 복원, Direct2D 대상 재생성 및 다시 그리기를 확인했다. `g003/result.json` SHA-256 `2ef765296bb83df0dcc7ea1b412bd6c6f1f643d0ff5901681cf545ce80f0b714`.
- **R15 8/9 통과, 실행기 종료 1.** 양형식 승인 양식 사본의 취소·기존 대상·원본 SHA-256 보호, 합성 OpenAI 범위 삭제 승인, 책갈피의 오래된 선택·탭·문서 끝 보호, 네 공급자의 합성 키 DPAPI 저장·재시작·저장 거절, 기관 정책, 파일 선택과 Win32 드롭, 합성 클립보드 참조 붙여넣기가 통과했다. 합성 붙여넣기는 HWP·HWPX·TXT·Markdown의 승인 및 취소·참조 교체·채팅/업무 전환 등 11개 시나리오를 통과했다. `desktop-repeat/result.json` SHA-256 `062a936573db088f6457a720b43ada8ead1c0714e939cbafc3e2ab02aea97aa1`.
- **실제 파일 클립보드 입력은 환경 차단.** 전용 창 스테이션을 만드는 `CreateWindowStationW`가 권한 오류 `0x80070005`를 반환했다. 작업자는 붙여넣기 이전에 중단했고 자식은 종료 101이었다. 일반 샌드박스에서도 같은 창 스테이션 권한 오류가 재현됐으며 다른 격리 프로브도 권한으로 중단됐다. 실제 파일 클립보드 동작 재검수에는 전용 창 스테이션을 생성할 수 있는 별도 Windows 세션이 필요하다. `desktop-repeat/reference_clipboard.log` SHA-256 `e574ac9ccb7100275bd0ec30cea47bc1be825644d2c406d9fd14ba15e54d5e0d`. 초기와 일반 샌드박스 영수증은 각각 `desktop/result.json`, `desktop-sandbox/result.json`에 보존했다.

## 실환경과 출시

**보류.** 실제 한컴 상호 편집, 클린 Windows 설치, 실제 공급자 계정·기관 네트워크와 정책 배포, 실제 입력·접근성·물리 장치는 `NOT_RUN`이다. [실환경 진입 조건](nr-26-69bee461-memo-view-release.md#최종-출시-판정)
