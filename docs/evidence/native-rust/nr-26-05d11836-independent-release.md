# NR-26 05d11836 독립 Windows 릴리스 검수

작업 17 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

제품 기준은 `05d11836a4fbdad98ac221ab650f3a27b2c74308`이다. 아카이브의 Git ID를 확인했다. 아카이브 SHA-256은 `d8bce16492aef1ac1f47046173c9ed08ba0f04ee41717af36045f240180c74ba`다. 원래 작업 폴더의 준비 엔진은 패치 253개로 이 기준과 달랐다. 기존 검증 캐시에서 준비 엔진을 별도 경로로 복사하고, 패치 254개와 두 엔진 빌드 스크립트의 입력 지문을 대조했다. 엔진 기준은 `1a76570e833917d15817415a53c09ad61ab3203f`, 입력 ID는 `51a97fdb577378f1`, 준비 매니페스트 SHA-256은 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`이다.

## 재현

기존 오프라인 Cargo 홈과 LLVM MinGW를 사용한다. 고정 아카이브에 포함된 소스와 검증한 준비 엔진을 사용하고, Cargo 출력과 테스트 프로필을 이 작업의 별도 경로에 둔다. [고정 도구와 준비 방식](nr-26-release-checkpoint-probe.md)

```powershell
$root = 'build/task17/05d11836'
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
  -OutputDirectory "$root/desktop" -MingwBinDirectory $mingwBin -QuestionFormattingAndRecovery
```

N045는 고정 아카이브의 `Package-NativeEditor.ps1 -IncludeCommandLine -IncludeWorkspaceCommandLine`과 `test-native-editor-institution-policy-kit.ps1`로 실행한다. 합성 정책과 HWP·HWPX 입력은 이전 재현 계약을 사용한다. GUI 단계는 설치한 정규 편집기 실행 파일을 사용하며, Windows Known Folder의 폐기 프로필 조건을 검사한다. [N045 재현 계약](nr-25-main-62f0c52a-policy-install.md)

## 정규 Windows 릴리스와 설치 GUI

정규 Windows 릴리스 빌드는 종료 0이었다. 편집기 진단은 경고 19건이다. 제품 바이너리 3개의 SHA-256은 빌드 출력, 패키지, GUI 검수용 설치 경로에서 일치했다. `release.json`에 함께 집계된 진단 도구는 복사한 캐시의 파일이다. 아래 세 파일이 이번 배포 검수 범위다.

| 배포 파일 | SHA-256 |
| --- | --- |
| `jueony-editor-native.exe` | `70e2f87bc960340c846f7c92efbb98d2a9dfd1f5cf8da83789570fff8b6ae372` |
| `jueony-doc.exe` | `41c29411be9bdb0314286e7a337c30cbbf34b7590e657ea1f62d69a178dfa903` |
| `jueony-workspace.exe` | `730e19db792af6b2641d227fc1a5970ca8798cc24fae2b8882f5d4498fb8af8f` |

N045 CLI와 실제 설치 GUI는 각각 종료 0이었다. 무정책 기본 키트, 자산 변조·누락과 미선언 목적지 거절, 설치 정책 해시, 고지 파일 8개와 설치 인벤토리를 확인했다. 설치 CLI는 HWP·HWPX 각각 2쪽을 읽었고, 실제 설치 GUI는 폐기 Known Folder에서 두 형식을 열고 정상 종료했다. 원본과 임시 문서 사본의 해시는 유지됐다. 패키지 매니페스트 SHA-256은 `578ac5306bc70ab42293f29898c973363616dd16784b23ce42d63386eceb1c0a`이다.

| `build/task17/05d11836/` 로그 | SHA-256 |
| --- | --- |
| `release.log` | `91b9765e1dadb8c5271170729583a8ab461e4ec2d1e820f3dcb4e3bac1b7be54` |
| `n045-cli.log` | `8abc8f05600ec83e1bf20de0d47ebb04f3676ce1c59d2aab4aa14d924a949a3e` |
| `n045-gui.log` | `a7b83787c0ee3d3672bba7433db4f38653da761358e1368c39b0898a40c72f73` |

## 기본 Cargo 회귀

`--all-targets --no-fail-fast -- --test-threads=1` 종료 0. Windows Cargo 타깃 54개에서 **407건 통과, 0건 실패, 27건 기본 제외**였다. 타깃별 최종 결과를 사용해 자식 프로세스가 출력한 중간 요약 9개를 뺐다. 기본 제외 27개에는 대화형 창, 신뢰된 로컬 PDF 도구·자료, 링크/전용 데스크톱 권한과 전용 자식 테스트가 포함된다. 질문 검색 코퍼스·독립 변형·판본 및 원본 재검사, 양형식 그러데이션 저장·재열기·Undo, 각주 보기의 업무·문서·버전 범위 검사와 WinRT PDF 래스터가 통과했다.

직접 로그는 `default-tests.log`이며 SHA-256은 `ee0cb0f7beff800bbec53a1f8312583cb4111e6a49c04ddb8c41b8e032a8bd0e`다. 타깃별 집계 영수증은 `default-targets.json`이다.

## 격리 Windows 프로브

기능 플래그를 켜서 같은 기준을 컴파일한 `editor-app-tests.exe`의 SHA-256은 `6e9bc9c89999b83773fe78261aac376a1ac07f8cdb23169002c13baafc6e0f55`다. `featured.log` SHA-256은 `be4558cdf1f5320afa25d9b949f868eab1be0a1d9ae65fddf4e343939d88e821`이다. G003과 표적은 같은 실행 파일을 사용했고 케이스별 자식에 임시 프로필을 지정했다.

| 표적 | 결과 |
| --- | --- |
| G003 | 3개 통과. 양형식 쪽 나누기, 중첩 셀 캐럿·F5, Direct2D 대상 재생성 |
| 질문 검색 | Win32 참고 선택·검토에서 HWP·HWPX·TXT·Markdown 승인과 취소, 탭/채팅/업무 전환, 참조 교체를 포함한 11개 시나리오 |
| 표 여백·두 색 그러데이션·머리말/꼬리말 | 기본 여백 상속 셀만 재배치, 그러데이션 메뉴의 적용·Undo·다시 열기, 직접/상속 스토리의 가운데 정렬·삭제·본문 포커스 복원 |
| 읽기 전용 채팅 패널 | 키보드·드래그로 너비 조절, 초점과 탭 동작, 재시작 후 복원 및 채팅 기록 저장의 별도 승인 |
| 각주 | 양형식 모달의 소유자·캐럿 복원, 방향 있는 선택과 캐럿의 재시작 복원 |
| G068 | 도메인과 Preview에서 양형식의 오래된 복구 바이트·문서·버전 거절, 사본 쓰기 실패 시 원본·현재 선택·Undo 보호. 디스크 복구 원본·초안·승인 사본 SHA-256은 `desktop/recovery_preview.log`에 있다. |
| N045 | 격리 창에서 합성 기관 정책의 허용·차단·미설정 확인. 별도 정규 설치 GUI 결과는 위에 있다. |

G003 3개와 표적 실행기 14개가 모두 종료 0이었다. `g003/result.json`의 SHA-256은 `0f678bb562334b97c22ba57053b68707f059fb87a67d406761cb3738c9d0d401`, `desktop/result.json`은 `431aca56b47e8ecce8f52c0a64e803e58f1ee9c9322ef96421312ab5a62468f6`이다. 표적 JSON에는 개별 로그의 SHA-256도 있다.

## 실환경과 출시

실제 한컴 한글 상호 편집, 물리 두벌식·접근성·인쇄, 외부 실계정·기관망 및 클린 Windows 설치는 `NOT_RUN`이다. 실제 파일 클립보드는 이전 전용 창 스테이션의 접근 거절을 근거로 이번 기준에서 반복하지 않았다. 최종 출시는 보류다. [이전 권한 오류](nr-26-780f029d-approval-input-release.md) · [환경별 재착수 조건](nr-26-69bee461-memo-view-release.md#최종-출시-판정)
