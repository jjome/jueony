# NR-25/26 ff477bdc 정규 Windows 설치 재검수

작업 17 · 2026-11-25 · Windows x64 GNU Rust 1.93.1

수정 후보 `ff477bdc65f9fa9b0dd056b67cb1cdee18892417`을 별도 Git 아카이브로 고정했다. 아카이브 SHA-256은 `37350713dcac4faba85a3af4ab1c1ebc14df97c7623a8791dfebf9f61402089e`다. 원 기준 `d7d7deb9`와 비교하면 `document_menu.rs`의 N031 열거형과 ID 검증 두 줄만 `1637 → 1700`으로 바뀌었다. N013은 `1637`이다. 이전 기준의 `E0081`은 별도 기록에 보존했다. [원 기준의 컴파일 차단](nr-26-d7d7deb9-release-menu-id-blocker.md)

준비 엔진 입력 ID `14adbbf83c779371`, 기준 `1a76570e833917d15817415a53c09ad61ab3203f`, 매니페스트 SHA-256 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`을 대조했다. 패치 255개 이름과 해시, 두 준비 스크립트의 입력 지문을 확인했다. 준비 엔진과 오프라인 캐시는 이전 검수의 사본을 사용했다.

## 빌드 조정

작업 17의 별도 Cargo 실행은 `rhwp v0.8.7`을 컴파일하던 중 메모리 경합으로 중단했다. 중단 로그 `build/task17/ff477bdc/release.log`의 SHA-256은 `6128768a3d75048d99394f6fd93672c70e6aa756374035e87d218142a0567920`이다. 이 실행에서 생긴 배포용 바이너리는 없다. 설치 검수에는 조정된 01번 정규 릴리스의 `ff477bdc` 소스 SHA, Git 트리 `1b0c400f89a6c152f6d27261e19eb0a86adbb586`, 준비 엔진 지문 및 패키지의 실행 파일 지문을 대조해 사용한다.

`git get-tar-commit-id`로 작업 17 `checkpoint.tar`와 작업 01 `validation-ff/product.tar`가 모두 정확한 후보 SHA를 담았음을 확인했다. 작업 01 아카이브 SHA-256은 `7d25bd11bcced79d6ab045a7fd4ab6b1803e86d5d2b55815c4adf1da75335dbb`이며, 두 준비 엔진 매니페스트의 SHA-256은 같다.

01번 정규 오프라인 Cargo 릴리스와 패키징은 각각 종료 코드 `0`이었다. `coordinated-release.log`(46분 42초)의 SHA-256은 `354b602b0c4877403783650dab2533e397b3de8b1fea316e963b4c20da298ef8`이다. 01번 패키지 매니페스트 SHA-256은 `6b0ecb26cbc8c8dc3285c3875d3cc186b0e294f2d9c7f2207723e62ac7315897`이고 작업 17에서 다시 패키징한 매니페스트 SHA-256은 `7f7fe2301a3eb88e92659d8743297fecf231b159bf31548438c4b252fa5120b7`이다. 아래 실행 파일은 01번 Cargo 타깃, 01번 패키지, 작업 17 수신본에서 일치했다.

| 실행 파일 | SHA-256 |
| --- | --- |
| `jueony-editor-native.exe` | `a462dd0ff13eb254fe94cd9f779de105d940a8dc0ef4ad96203ac8273a0eb0f7` |
| `jueony-doc.exe` | `9f0d7de472f5c24b9f5d01432f84ef8e6c4d023c3e0a7a64ef3c8239247dfd36` |
| `jueony-workspace.exe` | `b322c11e0f55176131ba0e546cf44adcfc4eef8ab9468605e4f87459a5753491` |

## 재현

```powershell
$run = 'build/task17/ff477bdc'
& $fixedCargo build --release --locked --offline --target x86_64-pc-windows-gnu `
  --jobs 2 --manifest-path "$run/source/apps/editor-native/Cargo.toml" `
  --target-dir "$run/cargo-target" --lib --bins
$fixtures = "$run/source/apps/editor-native/tests/fixtures"
$shared = @{
  PortableTestHelper = "$run/source/scripts/test-native-editor-portable-install.ps1"
  Documents = @("$fixtures/win32-point-memo.hwp", "$fixtures/win32-point-memo.hwpx")
  EditorSha256 = $verifiedEditorHash
}
& ./scripts/Verify-NativeInstalledBookmarkMenu.ps1 @shared `
  -InstallDirectory $installDirectory -ScratchDirectory "$run/installed-menu" `
  -DocumentApprovalMenus -BookmarkDeleteMenu -PrimarySplitMenu `
  -TableJoinPngAndSelectionMenus -SaveAndReopenCopies
# 이 단계는 별도의 빈 폐기 Known Folder 환경에서 실행한다.
$linked = "$run/source/fixtures/rag-evaluation/temporary/temporary-service-meeting-20261012"
$shared.Documents = @("$linked.hwp", "$linked.hwpx")
& ./scripts/Verify-NativeInstalledLocalMenuEntry.ps1 @shared -SearchText '총사업비' `
  -InstalledEditor (Join-Path $installDirectory 'jueony-editor-native.exe') `
  -ScratchDirectory "$run/local-final"
```

고정 소스의 `Package-NativeEditor.ps1 -IncludeCommandLine -IncludeWorkspaceCommandLine`로 배포 패키지를 만든다. 같은 아카이브의 합성 HWP·HWPX, 합성 정책 및 별도의 폐기 Known Folder를 사용한다. 첫 설치 검수 결과가 기록된 뒤 별도 빈 프로필의 메뉴 진입 검수를 실행한다. [N045 재현 계약](nr-25-main-62f0c52a-policy-install.md)

N034 **원본 확인**은 주 메뉴가 아닌 연결 참고 자료 검색 결과 창의 버튼 `117`이다. 실제 모델 요청·외부 계정 및 기관망, 독립 한글 2024, 물리 입력·인쇄와 N038 Known Folder 재시도는 범위 밖이다.

## 실제 설치 결과

로그와 JSON 영수증은 작업 17의 `build/task17/ff477bdc/`에 있다. CLI와 GUI의 N045 시험 및 정규 메뉴·저장 시험에서 사용한 설치 파일 3종도 위 바이너리 지문과 일치했다.

| 검수 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| N045 정규 CLI, `n045-cli.log` | 종료 `0`. 합성 정책 기본·설치, 잘못된 SHA·누락 자산·미선언 대상 거절, HWP/HWPX 각 2쪽 확인 및 입력 보존 | `8625caf54a10365e8469829c8ad3a8886c12a2d6a0b2b9ba2b7e2e6b011ea806` |
| N045 정규 GUI, `n045-gui.log` | 종료 `0`. 같은 조건에서 폐기 Known Folder의 양형식 실제 창 열기·닫기, 정책과 입력 사본 보존 | `bcb35aa8becaa40428cdc1fea6c8e4934b69c92d9e6f4b9d5ee0112a8b9a3f7f` |
| 정규 Win32 메뉴·저장, `installed-menu.log` | 종료 `0`. 두 형식 편집 메뉴에서 A049 `1782`, PNG `1030/1625/1626`, N013 `1637`, N031 `1700` 확인. 두 형식 새 이름 저장, CLI 각 2쪽 대조, 정규 GUI 재열기 및 입력 바이트 보존 | `fcbe4d79e88101063f99b2ddb34f0483b2804c0760707f98f69eb64706738fb8` |
| 정규 Win32 메뉴 실행, `local-final.log` | 종료 `0`, 양형식 총 8건. PNG 삽입 파일 선택기와 N013 번호 입력 창의 올바른 창 소유자·취소, N031 읽기 취소 후 승인 결과 `총사업비`, N034 선택한 원본 문단 읽기 전용 보기와 인용 승인 전 취소. 편집 사본·연결 문서·합성 업무·원본 해시 보존 | `150aaf6756d7f771c350df61b024f129f3d928a5333e7c6ac565c66e31b54e62` |

재열기 전후 저장 사본 SHA-256은 HWP `573b46fab89e45244043cdec2e927a41276a6ee4d085fe3a0ec687ee0e827ce3`, HWPX `0e31e3afe2f45d22d17a3fd50d32dea9446864097ff3feb8b0f2c582d14ff75d`였다.

초기 메뉴 실행 검수에서는 합성 연결 경로의 Windows 정규 표기와 단추 핸들이 빠졌고 본문에 메모 컨트롤이 있는 문서를 선택했다. 초기 실패 로그를 같은 폴더에 보존했다. `\\?\` 연결 경로, 실제 단추 HWND, 고정 합성 회의록으로 고친 뒤 같은 설치 실행 파일에서 두 형식이 통과했다.

`NOT_RUN`은 A049의 HWPX 실제 표 결합과 Undo, PNG 앱 전용 복사·붙여넣기 및 파일 선택 후 삽입, N013의 최종 번호 배정 및 단축키 적용이다. A049는 두 형식에서 메뉴 ID를 확인했으며 제품 소스의 실제 결합 대상은 HWPX다. 외부 한글 2024, 클린 Windows, 실제 계정·기관망·물리 입력·인쇄는 `NOT_RUN`이다.
