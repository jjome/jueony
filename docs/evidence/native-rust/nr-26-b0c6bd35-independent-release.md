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

## 기본 Cargo 회귀

`--all-targets --no-fail-fast -- --test-threads=1` 종료 0. **58개 타깃, 439건 통과, 실패 0건, 기본 제외 29건**이었다. 타깃별 최종 요약을 집계하고 자식 결과 9개를 제외했다. 기본 제외는 대화형 Windows, PDF 도구·자료, 링크 권한과 전용 자식 진입점 등을 포함한다. `default-tests.log` SHA-256은 `71c5601326c520b51c0320989661fe795d17c7e13a5569cc94cbb6584a9f4473`이다.

## 격리 Win32 및 A020 범위

G003 **3/3**과 표적 **11/11**이 종료 0이었다. 두 실행기에 사용한 `editor-app-tests.exe` SHA-256은 `5bd503962cd8797a407f4013906fbb8903826d495b64441832c50d77244a4589`다. 합성 공급자 요청은 로컬 루프백이었으며 사용 자료는 전용 경로의 합성 사본이다.

| 표적 | 확인 |
| --- | --- |
| A018·A019 출시 메뉴 경로 | 양형식에서 합성 OpenAI 추가·이름 변경 승인, 거절·오래된 대상·취소, 원본 보존과 Undo·재열기 |
| 내부 A020 | 직접 승인과 합성 wire 별도 통과. 양형식 각각 11개 wire 사례의 정책·잘못된 응답·오래된 위치 거절, 원본 및 이웃 책갈피, 승인 삭제·Undo·재열기. 삭제 wire 설명 문자열이 테스트 PE에 있고 설치 PE에는 없음을 별도 대조. |
| 쪽 삭제·문단 실선 | 양형식 1620에서 표시 쪽/캐럿과 오래된 확인·취소 보호, 1613에서 기존 채우기와 이웃 보호, Direct2D 픽셀, 저장·재열기·Undo |
| 선택 자료 프로필 | 동일 업무·폴더 ID와 개정 번호의 타 합성 프로필에서 원문 읽기 0회. 선택 자료 2개에서 변경·삭제를 찾아 옛 인용을 철회했고 재추가 후 선택 순서·새 원문 승인 확인. Windows 연결 자료 새로 고침과 승인 원본 재검사도 통과. 저장소·세션 재개 시험 범위이며 GUI 프로세스 재시작은 별도다. |
| N045·G003 | 합성 기관 정책 허용·거절·미설정, 양형식 쪽 나누기, 중첩 셀 캐럿·F5, Direct2D 대상 재생성 |

| 로그 및 영수증 | SHA-256 |
| --- | --- |
| `featured.log` | `e3d96a71d6e458cb0796d07c5fe759a22a96eb378b42835b4609b311e8b76b1f` |
| `g003/result.json` | `c7c59235c2c3f198865396759581bcbd06b662f4177922a6f27c624ba79f6c74` |
| `desktop/result.json` | `a7b4920581c3ea34399cb465c97cbdee8d9378654a213d9035bed997b7a2ae3e` |
| `a020-artifact-boundary.json` | `ed2af3382565c712e93c34a5170042f192f98af4e1086b898169c1d830fbaad2` |

## 실환경과 출시

한컴 한글, 물리 입력·접근성·인쇄, 외부 실계정·기관망, 클린 Windows 설치는 `NOT_RUN`이다. 사용자 문서·키·프로필을 시험에 사용하지 않는다. 실제 OS 클립보드는 이전 전용 창 스테이션 권한 오류를 근거로 반복하지 않는다. 최종 출시는 보류다. [환경별 재착수 조건](nr-26-69bee461-memo-view-release.md#최종-출시-판정)
