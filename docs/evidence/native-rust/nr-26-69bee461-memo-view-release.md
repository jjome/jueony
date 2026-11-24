# NR-26 69bee461 점 메모·보기 백업·정규 릴리스

작업 17 · NR-08/NR-26 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

앱 기준은 `69bee461b139caf555960a6c5474e9afb3ce6587`이다. 검증 대상은 정규 기본 기능 릴리스와 동일 기준의 비활성 Win32 테스트 바이너리다.

## 격리 Win32

Git 아카이브 SHA-256은 `ec80ac6be86cc7d344ab1f97be4745045caf9574d82512af54cd2c6b09968ceb`이며 준비 엔진 ID는 `1bf746d86ab660f6`이다. 실제 격리 Win32 자식 2개가 모두 종료 코드 0으로 통과했다.

- HWP·HWPX 점 메모의 취소·빈 값 거절·승인과 본문 포커스·캐럿 복귀를 확인했다. 편집 사본과 Undo 사본을 별도로 저장·재열고 원래 본문·원본 바이트·이웃 메모 및 메모 주소·작성자를 대조했다.
- 실제 Shell 파일 선택기에서 내보내기·가져오기 취소, 기존 대상·손상된 입력 보존과 175% 설정 가져오기를 확인했다. 양형식 열린 문서의 현재 보기, 문서 본문·리비전·원본 바이트는 유지됐다. 새 창에서 가져온 시작 보기를 확인했고, 백업 및 기존 파일의 바이트를 대조했다.

`build/task17/release-69bee461/memo-results/agent-children.json`의 SHA-256은 `d36ea92bb9e0464b9b02cabcc75821cf9ef7222c09734017a2b9178c767958cf`다. 검수용 사본에는 메모 편집본·Undo본의 별도 저장과 추가 바이트 단언을 적용했다.

## 정규 비테스트 릴리스

기본 기능 Cargo 최적화 빌드가 종료 코드 0으로 통과했다. 독립 출력 경로에 이전 `2a7a4bae` 의존성 캐시를 복사했으며 고정 엔진·래퍼와 앱을 새 기준에서 컴파일했다. 편집기·문서 CLI·업무 프로그램을 생성했으며 편집기 경고 18개를 기록했다.

`build/task17/release-69bee461/release-results.json`의 SHA-256은 `295fbd36ae5aa4b137eff20161c0f965897e872b8637cfa8773a016e2468c87f`다. 세 실행 파일의 해시가 포함돼 있다. `release-build.log`의 SHA-256은 `f48b7dec9aab30d30715246730e3a008c37144c1d1e0cc6686ba60d8415c7b7a`다.

## 재현

`$tools`, `$rustToolchain`, `$mingwBin`은 기존 고정 도구 경로다. [오프라인 도구와 엔진 준비](nr-26-release-checkpoint-probe.md)

```powershell
$root = 'build/task17/release-69bee461'
& ./scripts/Verify-NativeReleaseCheckpoint.ps1 `
  -Commit 69bee461b139caf555960a6c5474e9afb3ce6587 `
  -ToolsDirectory $tools -OutputDirectory $root -PrepareOnly
# 고정 Cargo/GNU 환경에서 수행
& "$rustToolchain/bin/cargo.exe" build --release --locked --offline `
  --target x86_64-pc-windows-gnu --jobs 2 --lib --bins `
  --manifest-path "$root/source/apps/editor-native/Cargo.toml" --target-dir "$root/cargo-target"
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/memo-source" -MemoViewBackup
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/memo-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/memo-build" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 -TestExecutable "$root/memo-build/editor-app-tests.exe" `
  -OutputDirectory "$root/memo-results" -MemoViewBackup
```

## 최종 출시 판정

**보류.** 아래는 모두 `NOT_RUN`이며 실환경 제공과 확인을 기다린다.

| 검수 | 재착수에 필요한 환경과 확인 |
| --- | --- |
| 한글 2024 상호 편집 | 한글 2024가 설치·활성화된 Windows의 제품 빌드 정보 및 같은 글꼴. 새 A4 양형식을 양쪽 앱에서 열고 본문·표·머리말, 쪽 배치 및 재저장 결과를 대조한다. |
| 실제 입력·화면 읽기 | 사용자 전용 Windows 세션, Microsoft 두벌식과 실제 키보드, 지정 화면 읽기 프로그램과 버전. 조합·확정·취소와 탭 전환, 문서·메뉴·대화상자 포커스 및 발화를 확인한다. |
| 실제 모델·기관 환경 | 승인된 시험 계정과 모델, 외부 송신이 허용된 망·프록시, 비민감 합성 자료. 네 공급자의 일반·도구·인용과 승인·취소를 실서비스에서 확인한다. 기관 검수는 허가된 서식·글꼴 정책, 관리 폴더·ACL, 실제 MCP 클라이언트 환경이 필요하다. |
| 물리 인쇄 | 프린터·드라이버·용지와 제출 허가. 물리 치수, 여백·잘림, 홀짝·역순·모아 찍기와 취소를 실물로 대조한다. |
| 오프라인 클린 설치 | 기존 Jueony 프로필과 개발 도구가 없는 대상 Windows 세션 또는 VM. 최종 배포 패키지와 SHA-256을 고정하고 설치·첫 실행·양형식 저장·재열기 및 제거를 확인한다. |
