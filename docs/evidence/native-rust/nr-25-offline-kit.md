# NR-25 휴대 설치 키트 검수

기준 커밋은 `514ffa844fbbd5320f2db1056ce302f1ef319978`이다. Windows PowerShell 7에서 새 worktree의 `build/nr25` 아래에만 산출물을 기록했다. 릴리스는 기존 준비 폴더의 패키지를 독립적으로 기록된 매니페스트 SHA-256으로 대조해 재사용했다. 엔진과 바이너리 재빌드는 수행하지 않았다.

```powershell
$prepared = 'C:/Users/jjome/Documents/work/projects/jueony/jueony/build/rhwp-wrap'
$fixtures = Join-Path $prepared 'native-portable-install-qa-0307fd33/합성 문서'
$sha = 'ab4ee239b59cebd4719f56b378615ef7d18c947edfc7ed4c2c56eaad78835843'
New-Item -ItemType Directory -Path build/nr25 -Force | Out-Null
./scripts/test-package-native-editor.ps1 -ScratchDirectory build/nr25/package-qa
$kit = ./scripts/New-NativeEditorOfflineKit.ps1 -PackageDirectory (Join-Path $prepared 'Jueony-0.1.0-win-x64-qa-e3e5e42d') -ExpectedManifestSha256 $sha -OutputDirectory build/nr25/kit
Copy-Item scripts/test-native-editor-association.ps1,scripts/test-native-editor-portable-install.ps1 $kit.Directory
Push-Location -LiteralPath $kit.Directory
try {
    ./test-native-editor-association.ps1 -PackageDirectory ./package -ExpectedManifestSha256 $sha -ScratchDirectory ../association-qa
    ./test-native-editor-portable-install.ps1 -PackageDirectory ./package -ExpectedManifestSha256 $sha -ScratchDirectory ../install-qa -HwpFixture (Join-Path $fixtures '테스트 문서.hwp') -HwpxFixture (Join-Path $fixtures '테스트 문서.hwpx')
} finally { Pop-Location }
```

| 검사 | 결과 | 로컬 로그 |
|---|---|---|
| 합성 PE 패키징과 키트 설치 | 통과. 잘못된 지문, 변조, 경로 이탈 레코드, 중복 게시 거부 | `build/nr25/final-package.log` |
| 실제 릴리스 버전별 설치 | 통과. 게시 직전 강제 종료 후 이전 버전 유지, 재시도와 두 버전 해시 확인, 각 CLI에서 HWP·HWPX 2쪽 확인, 합성 문서와 인접 파일 보존 | `build/nr25/install.log` |
| Open With 생성 | 통과. 합성 경로의 HWP·HWPX 등록/제거 파일을 UTF-16LE 텍스트로 읽어 허용된 변경과 정확히 비교 | `build/nr25/association.log` |

설치 검수는 별도 폴더 및 시스템 경로만 포함한 자식 프로세스 PATH를 사용했다. 실제 단절망, 폐기 가능한 Windows 프로필의 GUI, 실사용 파일 연결과 서명은 미검증이다. 이 환경에서 정션 생성이 거부되어 정션 검사 두 건이 미실행으로 기록됐다. 기관 허용 서버와 이전 사용자 프로필 데이터 호환은 통합 검수에서 확인해야 한다.

## 폐기 프로필 재검수

`test-native-editor-portable-install.ps1 -GuiSmoke -DisposableProfileRoot`는 Shell API가 반환한 LocalAppData가 지정한 폐기 경로와 같거나 그 하위에 있는지 확인한다. 이미 Jueony 데이터가 있으면 시작 전에 거부한다. 설치 작업 폴더는 worktree 아래의 새 로컬 폴더로 지정할 수 있다.

Codex 실행 컨테이너에서 호출한 `SHGetKnownFolderPath`는 전용 `#!sandbox.{GUID}` 경로를 반환했다. 해당 경로 아래에 설치 폴더를 둔 첫 실행은 원자적 폴더 이동이 거부됐다. worktree의 `build/nr25/gui-qa`에서 재실행했고 설치와 CLI 검사를 지나 GUI 프로세스를 시작했다. GUI가 20초 안에 기대 문서 제목을 보고하지 않아 테스트가 실패했고 테스트 소유 프로세스를 종료했다. 창 렌더링과 프로필 데이터 읽기는 미확인이다.

기존 합성 문서에는 `Verify-NativeRelease.ps1`에 위 HWP·HWPX 파일을 지정하고 `-HwpExpectedPages 2 -HwpxExpectedPages 2 -ProbePage 2`를 사용했다. 기존 릴리스의 `build/nr25/previous-documents/release-check.json`은 `AUTOMATED_PASS`이며 SHA-256은 `caa467908cb571919bfa3c13dee1e32f78318f018d4a9f392399cacc599e1ac7`이다. 두 원본을 보존하면서 각각 2쪽을 검사하고 두 번째 쪽의 1쪽 PDF를 내보냈다.

구버전 사용자 설정·복구·업무 데이터는 대화형 폐기 Windows 계정 또는 게스트에서 구버전 앱으로 합성 프로필을 만든 뒤 그 스냅샷으로 신버전 테스트를 재개해야 한다. 이 호스트에서 Windows Sandbox 실행 파일이 확인되지 않았고 현재 토큰의 관리자 그룹은 거부 전용이었다. 망 분리는 검증하지 않았다.

체크포인트 `8130bd3d` 릴리스(패키지 SHA-256 `7d8a94ef63ebf19fb7779229fe0fea6728c7573caf376db772803c61c6fe6db4`)를 worktree 안에 별도로 설치했다. 비어 있는 전용 Known Folder로 합성 HWPX를 명시해 시작했으며, 실제 창에서 파일명 제목을 확인하고 정상 종료했다. 동일 릴리스가 이전 HWP·HWPX로 수행한 CLI 검증도 `AUTOMATED_PASS`다. `build/nr25/checkpoint-previous-documents/release-check.json` SHA-256은 `3203ba2b87eb95de615496ca2a2a1940d8b59acb01a3ddd8b06615dbae6151c1`이다.

별도 전용 프로필의 `Jueony/RecentDocuments/recent-documents.json`에 기존 합성 HWP 경로를 UTF-16 단위로 담은 schema 1 항목을 미리 놓고 체크포인트 앱으로 다른 HWPX를 열었다. 창 열기와 종료는 통과했고 파일에 항목 1개가 남았다. 명시 경로 시작으로 최근 목록 병합을 관측하지 못했으므로 기존 상태 읽기·병합의 증거로 채택하지 않았다. 최근 목록의 실제 쓰기 경로는 앱의 열기·저장 동작으로 다시 검수해야 한다.

## 이전 릴리스의 문서 인수와 프로필 저장 격리

패키지 지문 `ab4ee239b59cebd4719f56b378615ef7d18c947edfc7ed4c2c56eaad78835843`를 worktree 아래에 새로 설치했다. 빈 Codex 샌드박스 Known Folder와 시스템 PATH로 같은 실행 파일을 무인수, 합성 HWP 절대 경로, 합성 HWPX 절대 경로 순서로 실행했다. 세 경우 모두 10초 이내에 0이 아닌 창 핸들과 기본 제목 `Jueony`를 보고했다. 자연 종료와 stdout/stderr 출력은 없었다. 테스트가 만든 프로세스만 종료했다. 이 패키지에서 문서 경로 인수를 넘겨도 창은 열렸지만 문서 제목으로 바뀌지 않았다. 재현 시 설치 회귀의 `-GuiSmoke -DisposableProfileRoot`를 사용하면 시간 초과에 실행 파일, 합성 문서, 창 핸들 및 관측 제목이 포함된다. `build/nr25/gui-launch-diagnostic/launch.json` SHA-256은 `7a0aacc4f1bfc41cbe5a6c30828708ce7315f86c145a419f9f2c12025e9eef1e`이다.

체크포인트 릴리스에 격리 Known Folder로 보기 설정 schema 1, generation 7, 137%를 제공한 뒤 실제 문서 창을 열었다. 앱의 현재 배율 저장 메뉴 항목을 찾지 못해 generation 8 게시를 검증할 수 없었다. `git grep -n SaveStartupView 8130bd3d -- apps/editor-native`에서 해당 명령이 나오지 않았으며 보기 설정 기능은 이후 `5db9e9f0`에서 추가됐다. 기준 커밋에 해당 기능을 포함한 Windows 릴리스와 빌드 증거가 있어야 키트 수준의 저장 검수를 재개할 수 있다.

별도로 준비된 Windows 테스트 실행 파일을 새 `build/nr25/schema-storage-qa` 폴더에서 실행했다. 자식 TEMP/TMP도 그 폴더로 제한했다. 저장소 하네스의 결과는 아래와 같다.

| 테스트 실행 파일 및 필터 | 결과와 로컬 로그 |
|---|---|
| `jueony_editor_native-4cb6031144b88087.exe workspaces::store::tests --nocapture` | 5건 통과. 업무·스레드·메시지 쓰기와 다시 열기, 미래 스키마 거부, 기존 데이터 보존. `workspace.log` |
| 같은 실행 파일에 `view_preferences::tests::a_missing_preference_is_read_only_and_every_mode_survives_reopening --exact --nocapture` | 1건 통과. schema 1 설정 읽기·저장과 재열기. `preferences.log` |
| `native_recovery_flow-6ffe07d6c786b4b1.exe --nocapture` | 1건 통과. 임시 HWP·HWPX 복구본 재열기와 별도 저장. `recovery.log` |

패키지에서 업무·복구 프로필을 열고 저장하는 검수는 남았다. 망 분리, 실제 사용자 파일 연결, 서명 및 외부 배포는 수행하지 않았다.

## 작업 프로필의 읽기와 복구 저장

기존 체크포인트 `8130bd3d`에서 별도 격리 Known Folder에 schema 1 복구 스냅샷을 넣었다. 편집기의 시작 복구 대화상자에서 복구를 선택하고, 실제 Windows 저장 대화상자에서 worktree의 새 HWPX를 지정했다. 설치 CLI에서 복구 문서와 합성 입력 각각 2쪽을 보고했고 CLI 결과 전체가 일치했다. 저장 후 원래 복구 스냅샷 해시를 보존했으며 GUI는 정상 종료했다. 산출물은 `build/nr25/checkpoint-recovery-qa/복구 검수.hwpx`다.

다른 격리 프로필에서 schema 1 업무 목록에 `이전 업무 · 현재`가 표시되는 것을 확인했다. 이름 변경은 오류 `업무 저장 데이터를 읽거나 쓸 수 없습니다.`를 표시했고 revision 7을 보존했다. 합성 파일 교체 비교에서 동일 유형의 격리 Known Folder 아래 `[IO.File]::Move(원본, 대상, $true)`가 접근 거부됐고 worktree에서는 성공했다. 로그는 `build/nr25/checkpoint-workspace.log`, `build/nr25/profile-rename.log`다.

`test-native-editor-portable-install.ps1 -GuiSmoke -ProfileSmoke -DisposableProfileRoot $profileRoot`로 동일한 합성 schema 1 업무·복구·보기 저장 경로를 검사할 수 있다. 문서는 기존 HWP/HWPX 검수용 입력을 사용하며 프로필은 기존 Jueony 데이터 없이 시작해야 한다.

## 기준 514ffa84 Windows 릴리스 입력

`git diff --quiet 514ffa844fbbd5320f2db1056ce302f1ef319978 -- apps/editor-native engine`로 빌드 소스가 기준과 동일함을 확인했다. 준비 매니페스트 SHA-256 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe` 및 매니페스트의 정렬된 패치 253개 이름과 개별 해시를 작업 트리와 대조했다. 준비 소스는 이 worktree의 `build/rhwp-wrap/pinned-rhwp`에 복사했다. `apps/editor-native/Cargo.lock` SHA-256은 `df9ef9e5d8cf14e6748651aabaa4e8e26863d0f8e5716b31c713b28e71a603a2`다.

원래 작업 폴더의 `.tools`에서 Rust 1.93.1 GNU 도구·LLVM-MinGW를 읽었다. Cargo 레지스트리 인덱스와 압축 캐시는 별도 `build/nr25/baseline-build/cargo/registry`에 복사했다. 아래 명령의 `$rust`는 `rustup/toolchains/1.93.1-x86_64-pc-windows-gnu`, `$mingw`는 `downloads/llvm-mingw-20261117-ucrt-x86_64/bin`이다. 프로세스 환경에서 `RUSTC`는 이 도구의 `rustc.exe`, `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER`와 `CC_x86_64_pc_windows_gnu`는 `$mingw/x86_64-w64-mingw32-gcc.exe`, `AR_x86_64_pc_windows_gnu`는 같은 폴더의 `x86_64-w64-mingw32-ar.exe`, `LIBRARY_PATH`는 `$rust/lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained`로 지정했다.

```powershell
$run = 'build/nr25/baseline-build'
$env:CARGO_HOME = (Resolve-Path "$run/cargo").Path
$env:PATH = "$mingw;$rust/bin;$env:PATH"
& "$rust/bin/cargo.exe" build --locked --offline --release --jobs 2 `
  --target x86_64-pc-windows-gnu --target-dir "$run/target" `
  --manifest-path apps/editor-native/Cargo.toml
```

오프라인 release 빌드는 15분 29초에 완료됐다. 해당 실행의 실제 영수증으로 `Package-NativeEditor.ps1 -IncludeCommandLine`을 실행한 뒤, 패키지 지문을 `New-NativeEditorOfflineKit.ps1`에 전달했다. 패키지 버전은 이 기준 빌드임을 표시하기 위해 `0.1.0-baseline.514ffa84`를 사용했다.

| `build/nr25/baseline-build` 아래 산출물 | SHA-256 |
|---|---|
| `build.log` | `63071103226ac068d26724f5fc7c22a5f0cc2c9c2c8cc904087ee7c882867cc2` |
| `verification-editor-build.json` | `661d8beddafb8fcee78ca83b0647e79e3377cf527675f5eb04eedfe452fdd059` |
| `kit/package/package.json` | `ebe537319afe1957064fdaabd0595d8175e9c669045ddaffece48fc19f90080f` |
| `kit/package/jueony-editor-native.exe` | `20625544edd677d6acc28e64f163fb12540c8c4c23a037ede85f6ee4198db5cd` |
| `kit/package/jueony-doc.exe` | `cf8e6abc4a890281a284bb36129212e2bfb4df9249b0ca20f88f0a53d0641a0b` |

### 기준 키트 실행 결과

검수 대상은 `$run/kit/package`, 신뢰 지문은 위 매니페스트 SHA-256이다. 스크립트는 별도 임시 폴더와 빈 Codex 샌드박스 Known Folder를 사용했다. 버전별 설치 검증의 두 설치 디렉터리는 동일한 기준 릴리스 바이트를 사용한다.

| 검사 | 결과 및 `$run` 아래 증거 |
|---|---|
| `Verify-NativeRelease.ps1 -ProbePage 2` | `AUTOMATED_PASS`. 두 형식의 2쪽 검사, 1쪽 PDF 내보내기, 범위·기존 출력 거부와 입력 보존. `release-qa/release-check.json` SHA-256 `b462159e6cc47b4ced41a1255477a248378ed80c7050ba6ab64e735bcf85b16f`. |
| `test-native-editor-association.ps1` | `PASS`. 합성 Open With 레지스트리 파일을 텍스트로 비교했다. `association-qa.log`. |
| `test-native-editor-portable-install.ps1 -GuiSmoke -DisposableProfileRoot $profileRoot` | `PASS`. 게시 직전 강제 중단과 재시도, 이전·새 설치판 CLI, 두 형식의 실제 GUI 창과 정상 종료를 확인했다. 정션 생성 제한으로 두 재분석 지점 검사는 `NOT_RUN`이었다. `gui-qa.log` SHA-256 `8bf99952d7858d430506f99603d0edcb2ae8059fd5939b704f0e16130abe4ea9`. |
| `test-native-editor-portable-install.ps1 -GuiSmoke -ProfileSmoke -DisposableProfileRoot $profileRoot` | 두 설치판에서 HWP·HWPX GUI 제목과 정상 종료를 확인했다. 합성 schema 1 업무 행 `이전 업무 · 현재`를 읽었다. 복구 대화상자에서 schema 1 초안을 열어 새 HWPX에 저장했고 CLI 결과가 원본과 일치했다. 업무 이름과 보기 설정 저장은 revision/generation 7에 머물러 프로필 전체 명령은 종료 코드 1을 반환했다. `profile-qa.log` SHA-256 `42bd9b6b28479fbc30d7687126929a988cf4c8b3cf7d4dd2abf8e0c63e7e0b49`. |

환경 호환 재검수에는 합성 파일의 원자 교체를 허용하는 폐기 Windows 프로필이 필요하다. 보기 저장 명령을 호출했으며 기존 배율이 적용됐는지는 이번 검수에서 별도로 관측하지 않았다. 망 분리, 실제 파일 연결 등록, 서명, 외부 배포는 시행하지 않았다.
