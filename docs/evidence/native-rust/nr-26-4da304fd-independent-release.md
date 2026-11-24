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

## 기본 Cargo 회귀

`--all-targets --no-fail-fast -- --test-threads=1` 종료 0. 타깃 **56개, 424건 통과, 0건 실패, 28건 기본 제외**였다. 타깃별 최종 요약을 집계하고 자식 프로세스 요약 9개를 제외했다. G067 원복, PNG HGLOBAL 게시 확인, 양형식 PNG 배경 재열기와 WinRT PDF 래스터가 통과했다. 기본 제외에는 대화형 창·전용 데스크톱, PDF 도구·자료, 링크 권한과 전용 자식 진입점이 포함된다. `default-tests.log` SHA-256은 `f47923f36c0dd91d3532bb6d5cd42c73107d280abd57e925e657e215a42a6b98`이다.

## 격리 Windows 프로브

G003 **3/3**, 보호 편집 표적 **11/11** 통과. 각 자식과 실행기가 모두 종료 0이었다. 같은 기능 플래그 테스트 바이너리 `editor-app-tests.exe`를 사용했으며 SHA-256은 `e98be6419b00c01b5e54a2c96de3a8509c7daef45e729a89ab6609265e5e28d9`다.

| 범위 | 판정 |
| --- | --- |
| G003 | 양형식 쪽 나누기, 중첩 셀 캐럿·F5, Direct2D 대상 재생성 |
| 책갈피 | 출시 메뉴 경로에서 양형식 합성 `gpt-4.1-mini`의 명시적 승인·Undo·재열기. 타 공급자·모델, 보호 범위, 전송·기관 정책 거절, 잘못된 도구 응답과 오래된 대상에서 요청 또는 적용을 막고 원본 보존. 별도 WinHTTP 루프백과 탭 보호 시험도 통과. |
| G067 | 후보 캐럿 쪽과 첫 쪽의 렌더 실패를 주입해 더티 상태, 화면·선택·캐럿, Undo/Redo와 양형식 원본을 보존하고 재승인·저장 후 재열기를 확인. |
| 표 삭제·인라인 PNG 잘라내기 | 양형식 행·열 삭제 후 남은 셀 및 히스토리, 복합/최소 범위 거절. 말단 PNG의 합성 게시가 성공한 뒤에만 자르고 잠김·게시 미확인·지원 밖 개체는 유지. HGLOBAL 게시 검사에서 바이트와 핸들 확인. |
| PNG 배경·출력 | 파일 선택·취소, 두 형식 첫 쪽의 Direct2D 다시 그리기·배경 픽셀·재열기·Undo. PDF 8개를 생성하고 별도 프로세스의 WinRT 인쇄 래스터에서 첫 쪽 픽셀, 뒤 쪽과 Undo의 보존을 확인. |
| N045 | 합성 기관 정책 허용·거절·미설정의 격리 메뉴 검사를 통과. 설치된 정규 GUI의 메뉴 ID와 양형식 열기·닫기 및 원본 보존은 별도 설치 실행에 기록. |

| 증거 | SHA-256 |
| --- | --- |
| `featured.log` | `6582d4f48c9501cbd92c8f7db391ecbab2e5f0995045975d8ab055b1ed97fcbb` |
| `g003/result.json` | `6cc17faf0e677ef5dba7521d11895ab07a105f21aa09b2195281876c6d633af8` |
| `desktop/result.json` | `7dbd9ac8bdaf0ec7bd8df39f76547dbe23f99bf3b90b5dd0812d20857e0f0e9d` |
| `desktop/png-artifacts.json` | `cc2e0db98b3e382e26270cf7332ef0fbbc35f7165f7386ae5578ffd52b6e0416` |

## 실환경과 출시

한컴 한글, 실제 모델 계정과 기관망, 물리 입력·접근성·인쇄, 클린 Windows는 `NOT_RUN`이다. 실제 파일/OS 클립보드는 이전 전용 창 스테이션의 접근 거절을 근거로 이번 기준에서 반복하지 않았다. 합성 게시와 HGLOBAL 검증은 별도로 기록한다. 최종 출시는 보류다. [이전 권한 오류](nr-26-780f029d-approval-input-release.md) · [환경별 재착수 조건](nr-26-69bee461-memo-view-release.md#최종-출시-판정)
