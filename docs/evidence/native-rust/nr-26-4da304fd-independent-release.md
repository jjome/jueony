# NR-26 4da304fd 독립 Windows 릴리스 검수

작업 17 · Windows x64 GNU Rust 1.93.1

제품 기준 `4da304fdde12b57c26363e1d490f3ef8b18be66f`의 Git 아카이브 ID를 확인했다. 아카이브 SHA-256은 `d42a84762641ee057ded395208ad47e5c81d74397132c2ad656efdb3a560c3d2`다. 이전 독립 기준 `05d11836`의 준비 엔진과 오프라인 캐시를 전용 경로에 복사했다. 패치 254개의 이름과 SHA-256, 두 엔진 빌드 스크립트의 입력 지문을 대조했다. 엔진 기준 `1a76570e833917d15817415a53c09ad61ab3203f`, 입력 ID `51a97fdb577378f1`, 준비 매니페스트 SHA-256은 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`이다.

## 재현

고정 Rust·LLVM MinGW와 기존 오프라인 Cargo 홈을 사용한다. 제품, 격리 테스트 실행 파일, 설치 검수는 모두 같은 Git 아카이브에서 빌드한 기준을 사용한다. [도구 준비](nr-26-release-checkpoint-probe.md)

```powershell
$root = 'build/task17/4da304fd'
$cargoArgs = '--release','--locked','--offline','--target','x86_64-pc-windows-gnu',
  '--jobs','2','--manifest-path',"$root/source/apps/editor-native/Cargo.toml",
  '--target-dir',"$root/cargo-target"
& $fixedCargo build @cargoArgs --lib --bins
& $fixedCargo test @cargoArgs --all-targets --no-fail-fast -- --test-threads=1
& $fixedCargo test @cargoArgs --no-run --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests --message-format=json
# Cargo JSON의 편집기 테스트 실행 파일을 editor-app-tests.exe로 복사한다.
& "$root/source/scripts/Verify-NativeWindowsMinimum.ps1" -Probe "$root/editor-app-tests.exe" `
  -OutputDirectory "$root/g003" -MingwBinDirectory $mingwBin
& ./scripts/Verify-NativeR15Desktop.ps1 -Probe "$root/editor-app-tests.exe" `
  -OutputDirectory "$root/desktop" -MingwBinDirectory $mingwBin -BookmarkAndProtectedEditing
```

N045는 고정 스크립트 `Package-NativeEditor.ps1 -IncludeCommandLine -IncludeWorkspaceCommandLine`과 `test-native-editor-institution-policy-kit.ps1 -GuiSmoke`를 사용한다. 무정책 설치와 합성 정책의 감사·검증을 하고, 폐기 Known Folder 조건에서 실제 설치본으로 두 형식을 열고 닫는다. `Verify-NativeInstalledBookmarkMenu.ps1`은 같은 설치 바이너리의 SHA-256을 대조하고, 같은 폐기 프로필에서 두 형식의 Win32 메뉴 등록을 조회한다. [N045 재현 계약](nr-25-main-62f0c52a-policy-install.md)

## 정규 Windows 릴리스와 실제 설치 GUI

정규 릴리스 빌드, N045 설치 CLI·GUI, 설치 메뉴 독립 조회가 모두 종료 0이었다. 합성 정책의 무정책 기본값, 자산 변조·누락과 미선언 도착지 거절, 정책·고지·설치 인벤토리, 원본·임시 사본 해시를 확인했다. 실제 편집기 창에서 두 형식의 **책갈피 1599·행 삭제 1751·열 삭제 1752**를 조회했다. GUI는 두 형식을 정상 종료했고 원본 바이트를 보존했다.

| 빌드·패키지·설치본에서 일치한 파일 | SHA-256 |
| --- | --- |
| `jueony-editor-native.exe` | `d9ff8847ae036e388065e4e6ff3e290dc2a05a231144b7177587dda2efc4e2f7` |
| `jueony-doc.exe` | `92800e56eac37f9e4269d7cb08055759524317fa14620d8d424c4c30f2835424` |
| `jueony-workspace.exe` | `43ec8ba6a8445be02ccbe13a9bc7203a58826258f3e3f62c1ab59ba1004f7478` |
| `package/package.json` | `57705f38f8a55ae5fb84f1bcc1294ae8012022d714494065958682c81caff56f` |

| `build/task17/4da304fd/` 로그 | SHA-256 |
| --- | --- |
| `release.log` | `5fb47509bad705301975644c40134bb5d74e2da1dbac47c443b29b37f24bcd4f` |
| `n045-cli.log` | `9dd55e4579e7dc3b793b5a77b993434caf257f15e7d2396c1d5f9c4631b48b34` |
| `n045-gui.log` | `06415749595274c97280b47c5613f72676181eac1bd94b32fb16d9b4e4efc183` |
| `installed-menu.log` | `5b7ac722eee2ed7f1536936cf2ec8c034b74308eb56f36b6cab76f4dcf0c0264` |

## 실환경과 출시

한컴 한글, 실제 모델 계정과 기관망, 물리 입력·접근성·인쇄, 클린 Windows는 `NOT_RUN`이다. 실제 파일/OS 클립보드는 이전 전용 창 스테이션의 접근 거절을 근거로 이번 기준에서 반복하지 않았다. 합성 게시와 HGLOBAL 검증은 별도로 기록한다. 최종 출시는 보류다. [이전 권한 오류](nr-26-780f029d-approval-input-release.md) · [환경별 재착수 조건](nr-26-69bee461-memo-view-release.md#최종-출시-판정)
