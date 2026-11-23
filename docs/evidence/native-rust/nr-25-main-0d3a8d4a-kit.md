# NR-25 통합 main Windows 키트 검수

앱·래퍼 빌드 기준은 `0d3a8d4a7ad1994925a66c06b0670c08adeec841`이다. 지정 패키징 브랜치에 해당 커밋을 로컬 병합하고 `git diff --quiet 0d3a8d4a -- apps/editor-native engine`로 빌드 소스 일치를 확인했다. 패키징과 검수 스크립트는 배정 브랜치의 버전을 사용했다.

[기준 릴리스의 도구 및 빌드 절차](nr-25-offline-kit.md)를 재사용했다. 복사된 엔진 매니페스트의 SHA-256 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe`와 패치 253개를 다시 대조했다. Cargo 캐시와 컴파일 대상 폴더는 같은 worktree의 `build/nr25/baseline-build`에 있는 복사본을 사용했다. `cargo build --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --target-dir build/nr25/baseline-build/target --manifest-path apps/editor-native/Cargo.toml`은 2분 34초에 완료됐다.

`Package-NativeEditor.ps1 -IncludeCommandLine`과 `New-NativeEditorOfflineKit.ps1`로 버전 `0.1.0-main.0d3a8d4a` 키트를 만들었다. 로컬 산출물의 루트는 `build/nr25/main-0d3a8d4a`다.

| 산출물 | SHA-256 |
|---|---|
| `kit/package/package.json` | `63086fe7e40b307b815edcafe6a00100d5a1350cbd18610a2a666ffd600d2e17` |
| `kit/package/jueony-editor-native.exe` | `df3c9e79aa5cacd1e35e3c90898aeccc6ce3c0ba0f93dd7a152cd6f63a464041` |
| `kit/package/jueony-doc.exe` | `b2d5b2d96d46858c28c78ed1cb58a4a05041e500f0ea8e07c0dd462b15987beb` |
| `verification-editor-build.json` | `00d273f4072fd0d3af817d2ae82801f2a7fc5966bc35dd0c4796ab46dbbff7e4` |
| `build.log` | `0e0a62e1e77c8d85496719e7d635141eceaa22fd8f65536f609506881f347d2d` |
| `release-qa/release-check.json` | `dfc76f2b39f3474fc40ee8ca9dd75692bab5610ae4314493a8b6cc9552ca5cbc` |

`Verify-NativeRelease.ps1 -ProbePage 2`는 `AUTOMATED_PASS`였다. 합성 HWP·HWPX의 2쪽을 검사하고 두 번째 쪽을 1쪽 PDF로 내보냈다. 패키지와 원본 해시를 보존했다. `test-native-editor-association.ps1`은 합성 Open With 등록·제거 파일을 검증했다. 로그는 `association-qa.log`다.

## 설치와 탭·쪽 나누기 GUI

키트에 복사한 `test-native-editor-portable-install.ps1 -GuiSmoke -TabbedPageBreakSmoke -DisposableProfileRoot $profileRoot`에 위 패키지와 신뢰 지문, 합성 HWP·HWPX 및 새 검수 폴더를 지정했다. 첫 실행은 컴파일과 병행하는 동안 설치 게시 직전의 검증본을 기다리는 25초 제한에 도달했다. 해당 제한을 60초로 늘리고 새 작업 폴더에서 다시 실행했다.

재실행은 `PASS`였다. 강제 중단 직후 이전 설치가 계속 열렸고 재시도 후 두 설치판의 해시, HWP·HWPX 창 제목과 정상 종료를 확인했다. 두 설치판은 같은 릴리스 바이트를 사용했다. 실제 탭 컨트롤에서 탭 수 1→2를 확인한 뒤 새 탭에서 쪽 나누기 메뉴를 실행했다. Windows 저장 대화상자에서 새 HWPX를 저장했고 설치 CLI는 2쪽을 보고했다. 새 탭을 닫으니 탭 수가 1로 돌아오고 원문 제목이 나타났다. 두 합성 입력의 해시는 유지됐다.

`gui-retry.log` SHA-256은 `2507a535a6d34725eb351f3c9a8cc747fd57688c22bff463535d9ceebd19726c`, `gui-retry/탭 쪽 나누기.hwpx` SHA-256은 `d88ea85803eff3ea01b87e93c5242d5de0b00c8003746af7f20fd488c2a72527`이다. 정션 생성 제한으로 재분석 지점 두 검사는 `NOT_RUN`이었다.

## 이전 스키마의 저장 경로

Codex에서 얻은 전용 `#!sandbox.{GUID}` Known Folder와 worktree의 새 임시 디렉터리에 동일한 schema 1 합성 파일을 만들었다. 기존 파일을 덮어쓰는 `[IO.File]::Move(stage, target, true)`와 백업 이름을 지정한 `[IO.File]::Replace(stage, target, backup)`는 Known Folder에서 실패해 generation 7을 유지했다. 같은 연산은 worktree에서 성공해 generation 8을 읽었다. `replace-probe/atomic-replace.json` SHA-256은 `45e4db376ad671d6213b020eb0ae8cae658e83a65b5b3fd482cc87b6bbddb3e1`이다.

해당 main의 저장소 테스트를 동일 Rust·Cargo 설정에서 `--lib`로 빌드했다. `TEMP`와 `TMP`는 worktree의 `storage-qa`로 설정했다. `cargo test`에 빌드와 같은 `--locked --offline --release --jobs 2 --target ... --target-dir ... --manifest-path ...`를 적용하고, 아래 필터별로 `-- --test-threads=1`을 넘겼다.

| 필터 | 결과 |
|---|---|
| `view_preferences::tests` | 6건 통과. 별도 프로세스의 schema 1 저장, 기존 설정과 문서별 보기·선택 상태 복원, 거부 시 파일 보존. 자식용 fixture 테스트는 상위 실행에서 제외되고 부모 테스트가 별도로 실행했다. `storage-qa/view.log`. |
| `workspaces::store::tests` | 6건 통과. 업무·채팅 저장 후 재열기와 충돌·교체 실패 시 기존 파일 보존. `storage-qa/workspace.log`. |

실제 패키지 GUI에서의 업무·보기 설정 저장 재검수에는 원자 교체가 허용되는 별도 Windows 프로필이 필요하다. 사용 중인 Windows 프로필·연결 프로그램 등록은 수정하지 않았다. 망 분리, 서명, 외부 배포는 미검증이다.

## 설치 실행 파일의 프로필 경계 재확인

`0d3a8d4a` 출시 진입점은 Windows `SHGetKnownFolderPath(FOLDERID_LocalAppData)`를 사용한다. 임시 경로를 직접 받는 `ProfileDirectory::from_local_app_data`는 내부 생성 경로이며, 설치본의 실행 인자나 환경 설정으로 노출되지 않는다. 반복 가능한 조회는 설치 검수 스크립트의 `Get-EffectiveLocalAppData`를 새 PowerShell 프로세스에서 호출하는 방식으로 수행했다. 자식의 `LOCALAPPDATA`, `TEMP`, `TMP`를 새 worktree 폴더로 설정해도 Shell API는 Codex 격리 Known Folder를 반환했다. `build/nr25/profile-boundary-qa/boundary.log` SHA-256은 `d922cd7da91a436ecd8a16e94d30a80ef43adcf8606d9358d6c074778a5d5217`이다. Windows Sandbox 실행 파일은 이 호스트에서 확인되지 않았다.

새 격리 프로필에서 같은 키트의 `-GuiSmoke -ProfileSmoke`를 다시 실행했다. 업무 행 읽기와 복구 대화상자를 통한 새 HWPX 저장은 통과했다. 보기 설정은 generation 7, 업무는 revision 7을 유지했고 앱이 업무 저장 오류를 보고했다. `profile-repeat.log` SHA-256은 `fb8a6256ec93ed02414df459c8d725a42445b268decac06eb100dbf3ae385eb1`이다. 설치본의 업무·보기 저장을 확인하려면 원자 교체가 가능한 별도 Windows 계정이나 게스트의 정상 Known Folder에서 같은 키트와 검수 명령을 실행해야 한다.

같은 `0d3a8d4a` 소스의 기존 GUI 테스트 하네스는 worktree 임시 경로에서 두 검사 모두 통과했다. `cargo test --locked --offline --release --bin jueony-editor-native`에 위 빌드의 대상·캐시를 사용하고, `TEMP`와 `TMP`를 `supported-gui-harness`로 지정했다. 각 필터에 `-- --ignored --test-threads=1`을 지정한다. `window::tests::direct2d_draws_and_ui_automation_finds_the_native_window`는 실제 시작 보기 메뉴의 저장과 재로드를 확인했다. `workspace_dialog::tests::modal_commands_restore_and_edit_exact_workspace_and_thread_ids`는 실제 모달 업무 대화상자의 편집과 저장을 확인했다. 로그는 각각 `supported-gui-harness/view-rerun.log`, `supported-gui-harness/workspace.log`다. 이 경로는 테스트가 주입한 임시 저장소를 사용한다.

## 81d2abc5 통합 후보

로컬 후보 커밋 `1817aac6b7337043886943510b4065d1d5064324`의 부모는 `81d2abc5fa886362090fc178f4889d2f0aaf2c29`다. 부모 대비 변경은 `scripts/New-NativeEditorOfflineKit.ps1`, `scripts/test-native-editor-portable-install.ps1`, `scripts/test-package-native-editor.ps1` 세 파일이다. 별도 임시 Git 인덱스에서 검증한 후보이며, main 참조와 사용자 설치 상태를 바꾸지 않았다.

`git archive`로 꺼낸 해당 부모의 스크립트·잠금·고지 파일에 패치를 적용한 뒤 `test-package-native-editor.ps1 -ScratchDirectory <새 폴더>`를 실행해 `PASS`를 확인했다. 후보 패치는 `build/nr25/integration-81d2abc5/nr25-packaging.patch`에 있고 SHA-256은 `85f57f64f7479f6ab46719ba3351d5c2826399e6023c49e5ead74c2dff723e82`다. 후보 위에서 앱을 새로 빌드하는 검수는 수행하지 않았다.

## 64033d63 통합 후보와 로컬 보존

| 로컬 브랜치 | 후보 커밋 | 직접 부모 |
|---|---|---|
| `codex/jueony-parallel-16-packaging-81d2abc5` | `1817aac6b7337043886943510b4065d1d5064324` | `81d2abc5fa886362090fc178f4889d2f0aaf2c29` |
| `codex/jueony-parallel-16-packaging-64033d63` | `9a386939d0af7a5442bac01825b14aca27037301` | `64033d632d10a478f51bf5d4ce926368a7a78d9e` |

새 후보의 차이는 위와 같은 키트 생성기와 검수 스크립트 두 개다. `git diff --check 64033d63 codex/jueony-parallel-16-packaging-64033d63`를 통과했다. 후보에서 `git archive --format=tar <후보> -- scripts LICENSE.txt THIRD_PARTY_NOTICES.md apps/editor-native/Cargo.lock`으로 꺼낸 파일로 `test-package-native-editor.ps1 -ScratchDirectory <새 폴더>`를 실행했다. 합성 패키지 생성·키트 설치·해시 거부 회귀가 `PASS`였으며 `build/nr25/integration-64033d63/package-qa.log` SHA-256은 `7838d963500272fa36c45a89b21e28838b70333a29f27d8446ff21759a2581d1`이다.

업무·보기 설정 GUI 하네스 통과와 설치본 Known Folder의 원자 교체 차단 증거는 위의 `0d3a8d4a` 실행에 해당한다. `64033d63` 후보에서 앱을 다시 빌드하거나 실제 사용자 프로필을 사용하지 않았다.
