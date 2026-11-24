# NR-26 1fd5fe4f 독립 Windows 설치·복구 검수

작업 17 · 2026-11-25 · Windows x64 GNU Rust 1.93.1

고정 제품 기준 `1fd5fe4f33734d15f6e2a3e500836f4675b60456`에는 `0be6e25a50d8a8ff128a504404a530d11f8f77b2`가 포함된다. 두 커밋 사이 편집기·래퍼·엔진 패치 경로의 내용 차이는 없었다. 고정 아카이브의 Git ID를 확인했고 SHA-256은 `f402d92082e00ef7565451261cbe3525cd92ca1a4acb7d17761d96269e57228e`다.

직전 독립 기준의 준비 엔진과 오프라인 Cargo 캐시를 별도 경로로 복사했다. 엔진 기준 `1a76570e833917d15817415a53c09ad61ab3203f`, 입력 ID `51a97fdb577378f1`, 패치 254개와 두 준비 스크립트의 입력 지문, 준비 매니페스트 SHA-256 `257dce029a660b5349844b5831c5ebdbc6892c6e895764647a9047b38ca35e97`를 대조했다.

## 재현

```powershell
$root = 'build/task17/1fd5fe4f'
& $fixedCargo build --release --locked --offline --target x86_64-pc-windows-gnu `
  --jobs 2 --manifest-path "$root/source/apps/editor-native/Cargo.toml" `
  --target-dir "$root/cargo-target" --lib --bins
```

고정 아카이브의 `Package-NativeEditor.ps1 -IncludeCommandLine -IncludeWorkspaceCommandLine`과 `test-native-editor-institution-policy-kit.ps1 -GuiSmoke`를 사용한다. 설치 파일은 패키지·빌드 출력과 해시를 대조하고, 정규 GUI의 메뉴 ID는 `Verify-NativeInstalledBookmarkMenu.ps1 -DocumentApprovalMenus -BookmarkDeleteMenu`에서 읽는다. 메뉴 조회에서 모델 요청은 발생하지 않는다. [고정 도구](nr-26-release-checkpoint-probe.md) · [N045 재현 계약](nr-25-main-62f0c52a-policy-install.md)

이전 복구 스키마는 별도의 빈 폐기 Windows Known Folder에서 시험한다. 패키지와 시험 산출물은 이 워크트리의 별도 경로에 둔다. 빌드·패키지·복구의 TEMP/AppData를 분리하고 설치 GUI 세션은 직렬로 실행한다.

```powershell
$sources = "$root/source/apps/editor-native/tests/fixtures"
& ./scripts/Verify-NativeInstalledRecoverySchemas.ps1 -SourceScripts "$root/source/scripts" `
  -PackageDirectory "$root/package" -ManifestSha256 $manifestSha -EditorSha256 $editorSha `
  -Documents @("$sources/win32-point-memo.hwp", "$sources/win32-point-memo.hwpx") `
  -ScratchDirectory "$root/installed-recovery"
```

## 정규 릴리스·N045·A020 배포 메뉴

정규 빌드와 N045 CLI·GUI, 설치 메뉴 조회가 각각 종료 0이었다. 두 합성 형식을 설치 CLI에서 읽고 GUI에서 열고 닫았다. N045는 키트 정책 해시, 고지 8개와 설치 인벤토리, 자산 위변조·누락과 미선언 목적지 거절, 원본·임시 사본 바이트 보존을 확인했다. 설치 GUI 두 개에서 A020 **OpenAI 점 책갈피 삭제 제안…** ID `1611`을 조회했다. A018 `1599`, A019 `1610`, 쪽 삭제 `1620`, 문단 실선 `1613`도 확인했다.

| 정규 빌드·패키지·설치에서 일치한 파일 | SHA-256 |
| --- | --- |
| `jueony-editor-native.exe` | `248c298a9ca420546901e82d8bcc85441072e5d9527b229f45c3ece6f961eccb` |
| `jueony-doc.exe` | `b02ae5879c692e575abab35d76250786df6dd006d6a0abfd20dfeeb655115b3f` |
| `jueony-workspace.exe` | `7a6e13069d8aff5d7a9eadaa4c7fd5e4593d87f3d8635ace7fd8aa52f85da401` |
| `package/package.json` | `528a1dca5019ff3dbbdff8da18a1dd7c2f59d7edf7d98616f9f33ac43a415cd7` |

| `build/task17/1fd5fe4f/` 로그 | SHA-256 |
| --- | --- |
| `release.log` | `01c4dd96360e243f232725217a30a9cb388e3c777c5ac5440ca6ea915e2a60d7` |
| `n045-cli.log` | `d366a9d2089bb0e8f10e7120fa97cdae0ebf11e3c2a2227e2f9e526144a3118d` |
| `n045-gui.log` | `e1778442c323ff5488923b52fe09b7f7fdf9049c12df7e23f23df59b8e40571e` |
| `installed-menu.log` | `132b76da517625a5683116a912b53836aefd94e9f47269b84fa02856801ac60d` |

첫 빌드는 실행 세션 갱신으로 중단됐다. 중단 로그는 `release-interrupted.log`에 있으며, 같은 아카이브와 준비 엔진에서 재개한 종료 0 빌드만 위 결과에 사용했다.

## 실제 설치본의 schema 1·2와 제거

정규 설치 편집기에서 **HWP·HWPX 각각 schema 1·2, 총 4/4**가 복구 창을 열고 승인 후 새 이름으로 저장됐다. 설치 CLI가 각 저장본의 원본 형식과 2쪽을 확인했고, 설치 GUI에서 저장본을 다시 열어 종료 0을 확인했다. 두 형식의 합성 원본, 초기 스냅샷, 저장 사본 바이트를 보존했다. schema 2는 봉투에 포함된 글상자 메타데이터가 본문과 일치하지 않을 때 문서 복구가 유지되는 기본 호환 경로를 확인했다.

복구 검수용 설치 폴더는 패키지 검증 후 그 폴더 안의 일반 파일만 제거했다. 인접 합성 파일, 원본 자료, 복구 증거, 저장 사본, 배포 패키지 해시는 유지됐다. N045 검수용 별도 설치본은 로그의 해시를 재현할 수 있게 보존했다.

첫 복구 검수는 HWP schema 1 저장 뒤 폐기 Known Folder에서 워크트리로 증거를 이동할 때 접근 거절로 종료 1이었다. 증거를 복사한 뒤 해시를 대조하고 해당 폐기 프로필의 합성 파일만 제거하도록 바꿨다. 별도 빈 폐기 프로필에서 전체 재실행은 종료 0이었다.

| 로그 | SHA-256 |
| --- | --- |
| `installed-recovery.log` (첫 실행) | `5f85f75b272ad51f982300573006a430ab63f6a6d1d8894d2b50592eef4bc57b` |
| `installed-recovery-retry.log` | `3cc56529ffb0d9d78a564726384e7d0eae8d2db6289bb79c8e9b229077394849` |

## 실환경과 출시

이번 작업은 고정 기준의 정규 바이너리와 설치 검수다. 현재 통합 중인 G101 v3, 외부 한글 2024, 물리 프린터·입력, 실계정과 기관망은 `NOT_RUN`이다. 사용자 설치·문서·키는 사용하지 않는다. 최종 출시는 실환경 검수 대기다.
