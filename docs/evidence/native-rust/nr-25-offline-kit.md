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
