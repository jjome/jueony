# NR-25 f71f6bae 오프라인 키트와 설치 GUI

빌드 기준은 `f71f6bae3e2a8f7ab5c6d71443886e1aa2f509c1`이다. `git diff --quiet f71f6bae -- apps/editor-native engine`로 앱과 래퍼가 기준 소스와 같은지 확인했다. 키트 생성기와 검수 스크립트는 `9a386939d0af7a5442bac01825b14aca27037301`의 바이트와 일치했다. 이전과 같은 Rust 1.93.1 GNU·LLVM-MinGW와 worktree Cargo 캐시를 재사용했다. 준비 매니페스트 SHA-256 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe` 및 패치 253개를 확인했다. 환경 설정은 [기존 빌드 재현 기록](nr-25-offline-kit.md)을 따른다.

```powershell
cargo build --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu `
  --target-dir build/nr25/baseline-build/target --manifest-path apps/editor-native/Cargo.toml
./scripts/native-verification/Test-InstalledFeatureDialogs.ps1 `
  -BuildRun build/nr25/main-f71f6bae `
  -ScratchDirectory build/nr25/main-f71f6bae/features-reproduction
```

빌드는 3분 11초에 완료됐다. `Package-NativeEditor.ps1 -IncludeCommandLine`과 `New-NativeEditorOfflineKit.ps1`로 `0.1.0-main.f71f6bae`를 묶었다. 로컬 키트는 `build/nr25/main-f71f6bae/kit`에 있다.

| 파일 | SHA-256 |
|---|---|
| `kit/package/package.json` | `602877e9bef5f84ffde74ba61adba87fa38adae9f1a05926441f04f5c8883f0b` |
| `kit/package/jueony-editor-native.exe` | `6279207d3d4a69c2bb64da78964b790758ae89a04d8a0d3309a2c6c395f9b517` |
| `kit/package/jueony-doc.exe` | `f8c761ef83b7d127d50f34864161283b15c36b5a28b5ba3e2e4bf71a6e00574e` |
| [빌드 영수증](nr-25-f71f6bae/verification-editor-build.json) | `7b7fea9d9f2dd6a0731948cdec1a640214f690e81d0be5676a3aac89c06b939e` |
| [빌드 로그](nr-25-f71f6bae/build.txt) | `f66656b6ed7959d4aafa2403b1089a144ea7b1788b175e52ab6856c38999e4c9` |

위 해시는 로컬 산출물 바이트 기준이다.

| 설치 검사 | 결과 |
|---|---|
| 다중 탭 | 원문과 새 문서가 별도 탭에 존재했다. 새 탭 저장 후 닫으면 원문 제목과 탭 수 1을 확인했다. |
| 문단 탭 설정 | 실제 대화상자에서 자동 탭 플래그와 오른쪽 4500 HWPUNIT 탭을 입력했다. 새 HWPX를 다시 열어 동일한 플래그·정렬·채움 값을 읽었다. |
| 중첩 검색 | 합성 HWPX에서 중첩 표 셀을 선택해 찾기와 한 건 바꾸기를 실행했다. 저장본의 XML에서 합성 표식이 표 안의 중첩 표 하나에만 포함됐음을 확인했다. |
| 합성 AI 대화상자 | 실제 키 대신 일회용 합성 문자열을 입력해 외부 전송 확인 화면에 도달했다. 합성 프롬프트를 대조하고 취소했다. 폐기 프로필에 자격 증명 폴더가 생성되지 않았다. |
| 원본 보존 | 입력 원본 두 개와 GUI가 연 사본의 SHA-256을 유지했다. 키트 패키지도 검수 후 동일 매니페스트 지문으로 재검증했다. |
| CLI·PDF | `Verify-NativeRelease.ps1 -ProbePage 2`가 `AUTOMATED_PASS`였다. 합성 HWP·HWPX를 검사하고 페이지 2를 PDF로 내보냈다. 보고서 SHA-256은 `dee6559d3c3f3c22ceca0d21153402b6fe34256c9118ed2e01fd8df204a5b583`이다. |

실행 결과는 [설치 GUI 로그](nr-25-f71f6bae/features-qa.txt)와 [CLI 검수 로그](nr-25-f71f6bae/release-qa.txt)에 있다. 실제 프로필, 파일 연결 등록, 기존 키에 대한 쓰기는 수행하지 않았다. 설치본의 업무 저장은 원자 교체 가능한 외부 폐기 Windows 프로필이 필요하다. 해당 차단과 대체 하네스 증거는 [기존 프로필 검수](nr-25-main-0d3a8d4a-kit.md)에 기록했다. AI 실제 송신·응답, 물리적 망 분리, 파일 연결 등록, 서명은 검증하지 않았다.
