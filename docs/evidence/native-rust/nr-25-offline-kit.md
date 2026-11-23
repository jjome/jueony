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
