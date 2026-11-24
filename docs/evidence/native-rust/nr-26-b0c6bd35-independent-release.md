# NR-26 b0c6bd35 독립 Windows 릴리스 검수

작업 17 · 2026-11-25 · Windows x64 GNU Rust 1.93.1

제품 기준 `b0c6bd354d7cafa2a095927a8505db968a36aeb2`의 아카이브 Git ID를 확인했다. 아카이브 SHA-256은 `4bce872205de93b437ed4b917b950893ddf07ba88808721948de662d502fee72`다. 직전 독립 기준 `4da304fd`의 준비 엔진과 오프라인 캐시를 전용 경로에 복사했다. 패치 254개의 파일명·SHA-256 및 두 엔진 빌드 스크립트의 입력 지문을 대조했다. 엔진 기준 `1a76570e833917d15817415a53c09ad61ab3203f`, 입력 ID `51a97fdb577378f1`, 매니페스트 SHA-256 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`.

## 재현

고정 Rust·LLVM MinGW와 오프라인 Cargo 홈을 사용한다. 정규 실행 파일과 기능 플래그 테스트 바이너리는 별도로 빌드한다. [도구 준비](nr-26-release-checkpoint-probe.md)

```powershell
$root = 'build/task17/b0c6bd35'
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
  -OutputDirectory "$root/desktop" -MingwBinDirectory $mingwBin -DocumentApprovalsAndReferences
```

고정 아카이브의 `Package-NativeEditor.ps1 -IncludeCommandLine -IncludeWorkspaceCommandLine`으로 배포본을 만들고 `test-native-editor-institution-policy-kit.ps1`을 합성 정책으로 실행한다. 실제 GUI는 `-GuiSmoke`와 폐기 Known Folder에서 열고 닫는다. 실제 설치 메뉴 조회는 `Verify-NativeInstalledBookmarkMenu.ps1 -DocumentApprovalMenus`의 읽기 전용 Win32 조회를 사용한다. [N045 재현 계약](nr-25-main-62f0c52a-policy-install.md)

파일 수명주기는 같은 정규 바이너리로 만든 오프라인 키트와 `kit-result.json`을 사용한다. `Test-InstalledKeyboardNotes.ps1 -BuildRun $root`를 각각 빈 폐기 Known Folder를 가진 별도 샌드박스에서 실행한다. 모드는 `-Mode FileDialogs -FileErrorProbe`, `-Mode Recovery -RecoveryFormat hwp`, `-Mode Recovery -RecoveryFormat hwpx`이며 각각 새 `-ScratchDirectory`를 지정한다. [G107 재현 계약](nr-25-g107-fc9a53c9.md)

## 정규 릴리스와 N045 설치

정규 Windows 릴리스 종료 0. 편집기 컴파일러 경고 24건을 기록했다. N045 합성 키트 감사와 CLI·GUI 실행이 종료 0이었다. 자산 위변조·누락과 미선언 도착지 거절, 설치 인벤토리와 정책 해시, 실제 창에서 양형식 열기·닫기 및 원본 보존을 확인했다. 실제 설치 메뉴 조회도 종료 0이었다. HWP·HWPX 모두 **A018 1599, A019 1610, 쪽 삭제 1620, 문단 실선 1613**이 등록됐고 OpenAI 점 책갈피 삭제 제안 메뉴는 관찰되지 않았다.

| 빌드·패키지·설치에서 일치한 파일 | SHA-256 |
| --- | --- |
| `jueony-editor-native.exe` | `245afbf6d1164098c30dfba1c04f0c73108d7270e28084cc8b6246be0bc3ed8c` |
| `jueony-doc.exe` | `b005f9f140c44ca71b4b37fbaacde6b71eb63459c4fb83df57952f5b74dd663a` |
| `jueony-workspace.exe` | `79464ba6dbba955e54bbcb6b4d879e2ecfb52141160b32f1110cad06928bddd6` |
| `package/package.json` | `293dab8ccce62a55080e40c71ef9c24c411ef2d6aea0fe0dd3e77b8f47a955cd` |

| `build/task17/b0c6bd35/` 로그 | SHA-256 |
| --- | --- |
| `release.log` | `38e60c7edf2b4eb5e2d6fa0a9b9d8b33725139c7090032396b8323311ef77184` |
| `n045-cli.log` | `5d031bd986df3f0a1a1abb9e10410050f0b3f5ba1efd6915acb5af2c185b77d5` |
| `n045-gui.log` | `7be33a94feb1b45a1d7dc41abb845700bf97fbf3daa40e7f55b0f5132fa9048e` |
| `installed-menu.log` | `0be2054594851e59cac37108ffad0d8e5608706d64937f8f42e24b4a4900aee3` |

## 실제 설치본 G107 파일 수명주기

별도 폐기 Known Folder에서 형식별로 종료 0을 확인했다. 실제 Windows Shell 열기에서 취소 후 열기, 손상 파일의 소유 오류 창과 기존 문서 바인딩, 새 이름 저장 취소, 승인 사본을 CLI/GUI로 재열기, 정상 종료 및 원본·설치 해시 보존을 확인했다. 초기 양형식 연속 실행은 HWP를 완료한 뒤 HWPX에서 Shell 버튼 1을 누른 대화상자가 닫히지 않아 종료 1이었다. 새 격리 프로필의 형식별 재실행은 모두 통과했다.

두 형식에서 각각 합성 업무 1·3의 복구 취소와 저장 취소, 해당 업무 본문만 재개, 스냅샷 바이트 보존, 정상 종료를 확인했다. 합성 복구 스냅샷을 미리 배치한 시작 경로다. 이 실행의 강제 종료와 자동 저장 타이머는 `NOT_RUN`이다.

| 실행 로그 | SHA-256 |
| --- | --- |
| `file-dialogs.log` (첫 실패) | `3ec8c30f25eba4ca293feb1ae8bf8195a018f1363b7f9a3748c83546b564ec2f` |
| `file-dialogs-hwp-retry.log` | `87efebc11c5a4aee0f05f4f682b5d085b36c54ea648680c5648a05be0fb9eb02` |
| `file-dialogs-hwpx-retry.log` | `df5302963ebccb24aa3c09cd494715bf1ea6fb0c803e0b2665fab3cfd14cf813` |
| `recovery-hwp.log` | `bcb61030115fecf244c39f8275c660cbb80a61dabc240cf24b7052d3fc36b3e9` |
| `recovery-hwpx.log` | `762f9a9ac924d1d9b2155d24d3b1bb81b486930603be2d9fed6b8791f94b3b51` |

## 실환경과 출시

한컴 한글, 물리 입력·접근성·인쇄, 외부 실계정·기관망, 클린 Windows 설치는 `NOT_RUN`이다. 사용자 문서·키·프로필을 시험에 사용하지 않는다. 실제 OS 클립보드는 이전 전용 창 스테이션 권한 오류를 근거로 반복하지 않는다. 최종 출시는 보류다. [환경별 재착수 조건](nr-26-69bee461-memo-view-release.md#최종-출시-판정)
