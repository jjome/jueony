# NR-25 통합 main Windows 키트 검수

앱·래퍼 빌드 기준은 `0d3a8d4a7ad1994925a66c06b0670c08adeec841`이다. 지정 패키징 브랜치에 해당 커밋을 로컬 병합하고 `git diff --quiet 0d3a8d4a -- apps/editor-native engine`로 빌드 소스 일치를 확인했다. 패키징과 검수 스크립트는 배정 브랜치의 버전을 사용했다.

[기준 릴리스의 도구 및 빌드 절차](nr-25-offline-kit.md)를 재사용했다. 복사된 엔진 매니페스트의 SHA-256 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe`와 패치 253개를 다시 대조했다. Cargo 캐시와 컴파일 대상 폴더는 같은 worktree의 `build/nr25/baseline-build`에 있는 복사본을 사용했다. `cargo build --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --target-dir build/nr25/baseline-build/target --manifest-path apps/editor-native/Cargo.toml`은 2분 34초에 완료됐다.

`Package-NativeEditor.ps1 -IncludeCommandLine`과 `New-NativeEditorOfflineKit.ps1`로 버전 `0.1.0-main.0d3a8d4a` 키트를 만들었다. 로컬 산출물의 루트는 `build/nr25/main-0d3a8d4a`다.

| 산출물 | SHA-256 |
|---|---|
| `kit/package/package.json` | `63086fe7e40b307b815edcafe6a00100d5a1350cbd18610a2a666ffd600d2e17` |
| `verification-editor-build.json` | `00d273f4072fd0d3af817d2ae82801f2a7fc5966bc35dd0c4796ab46dbbff7e4` |
| `build.log` | `0e0a62e1e77c8d85496719e7d635141eceaa22fd8f65536f609506881f347d2d` |
| `release-qa/release-check.json` | `dfc76f2b39f3474fc40ee8ca9dd75692bab5610ae4314493a8b6cc9552ca5cbc` |

`Verify-NativeRelease.ps1 -ProbePage 2`는 `AUTOMATED_PASS`였다. 합성 HWP·HWPX의 2쪽을 검사하고 두 번째 쪽을 1쪽 PDF로 내보냈다. 패키지와 원본 해시를 보존했다. `test-native-editor-association.ps1`은 합성 Open With 등록·제거 파일을 검증했다. 로그는 `association-qa.log`다.

## 이전 스키마의 저장 경로

Codex에서 얻은 전용 `#!sandbox.{GUID}` Known Folder와 worktree의 새 임시 디렉터리에 동일한 schema 1 합성 파일을 만들었다. 기존 파일을 덮어쓰는 `[IO.File]::Move(stage, target, true)`와 백업 이름을 지정한 `[IO.File]::Replace(stage, target, backup)`는 Known Folder에서 실패해 generation 7을 유지했다. 같은 연산은 worktree에서 성공해 generation 8을 읽었다. `replace-probe/atomic-replace.json` SHA-256은 `45e4db376ad671d6213b020eb0ae8cae658e83a65b5b3fd482cc87b6bbddb3e1`이다.

해당 main의 저장소 테스트를 동일 Rust·Cargo 설정에서 `--lib`로 빌드했다. `TEMP`와 `TMP`는 worktree의 `storage-qa`로 설정했다. `cargo test`에 빌드와 같은 `--locked --offline --release --jobs 2 --target ... --target-dir ... --manifest-path ...`를 적용하고, 아래 필터별로 `-- --test-threads=1`을 넘겼다.

| 필터 | 결과 |
|---|---|
| `view_preferences::tests` | 6건 통과. 별도 프로세스의 schema 1 저장, 기존 설정과 문서별 보기·선택 상태 복원, 거부 시 파일 보존. 자식용 fixture 테스트는 상위 실행에서 제외되고 부모 테스트가 별도로 실행했다. `storage-qa/view.log`. |
| `workspaces::store::tests` | 6건 통과. 업무·채팅 저장 후 재열기와 충돌·교체 실패 시 기존 파일 보존. `storage-qa/workspace.log`. |

실제 패키지 GUI에서의 업무·보기 설정 저장 재검수에는 원자 교체가 허용되는 별도 Windows 프로필이 필요하다. 사용 중인 Windows 프로필·연결 프로그램 등록은 수정하지 않았다. 망 분리, 서명, 외부 배포는 미검증이다.
