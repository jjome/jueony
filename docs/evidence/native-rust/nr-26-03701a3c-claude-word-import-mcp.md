# NR-26 03701a3c Claude·Word·업무 가져오기·MCP

작업 17 · R15 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

기준은 `03701a3ce28e5355a2af88ed69c505f9418152d8)다. 앱·래퍼와 합성 참고 코퍼스의 Git 아카이브에서 커밋 ID를 확인했다. 아카이브 SHA-256은 `da4b7f9b3e2a321e14473c77b3768c55a7458f671e1d6906eb3c9720f1765140`이다. 엔진 준비 입력과 패치는 기존 작업 17 캐시와 일치한다. 이번 앱의 `roxmltree` 0.21.1과 `zip` 8.6.0도 기존 잠금 버전 캐시를 사용했다. [고정 도구와 아카이브 절차](nr-26-af6a8b3a-openai-pdf-checkpoint.md#재현)

## 격리 앱 결과

별도 비활성 데스크톱의 자식 4개가 모두 종료 코드 0으로 통과했다.

- 채팅 모델 메뉴는 두 채팅 모델의 분리, 검토 중 바뀐 모델 승인 거절, 합성 응답의 취소·승인·Undo를 확인했다.
- Claude 일반 요청은 WinHTTP 루프백에서 도구 없이 모델과 메시지를 보냈다. 다시 쓰기 요청은 허용 도구와 슬롯, 병렬 도구 비활성화, 거절·잘못된 슬롯·중복 ID·승인 후 취소·오래된 버전·승인 적용과 Undo를 확인했다. 합성 HWPX 원본의 바이트를 각 사례에서 대조했다.
- Word 인용은 3번째 문단에서 선택한 `예산 & 😀`만 승인 화면에 보였다. 승인만 합성 공급자에 도달했고 취소, 채팅 전환, 원본 교체와 잘못된 Word 문서는 디스패치되지 않았다. DOCX 바이트는 고의 교체 사례에서만 변경됐다. 테스트용 Word 드라이버는 소유 창과 제목을 확인하는 타이머를 사용했다.
- 업무 가져오기 미리보기는 취소 시 대상이 생기지 않음을 확인했다. 명시 승인 후 불러온 두 업무를 재열었고 기존 대상에 대한 다시 가져오기는 거절했다. 대상 및 JSON 원본 바이트와 다른 프로필의 상태를 확인했다.

`build/task17/03701a3c/app-children/agent-children.json`의 SHA-256은 `f92960ec780f50d7812ea0301a5423eb871eabc06226d3b28c198180a8eed0c1`이다. 같은 폴더에 자식별 로그와 종료 코드가 있다.

정확한 기준의 라이브러리에서 Word 송신 DTO와 비정상 Word XML 거절 2건, 업무 가져오기 실패 시 원본·캐시·기존 대상 보존 1건도 통과했다. 로그는 `exact-final/word_reference.log`와 `exact-final/legacy_import.log`다.

## MCP stdio 및 Windows 승인

기준 CLI의 `mcp::tests::stdio_requires_local_approval_and_preserves_files`가 통과했다. JSON-RPC 초기화와 도구 목록, 허용 루트 탈출과 승인 위조 필드 거절, 오래된 해시와 기존·선점 대상 거절, 승인 사본 해시와 원문 보존을 검증했다.

실제 MCP 승인 창은 별도 비활성 데스크톱에 연결하는 테스트 부트스트랩을 붙인 CLI에서 확인했다. 부트스트랩은 같은 프로세스의 정확한 승인 창에서만 버튼 메시지를 보냈다. HWP·HWPX 각각 `아니요`를 선택하면 `Local approval was cancelled.` 응답과 함께 대상이 생성되지 않았다. `예`를 선택한 양방향 사본은 응답 SHA-256이 파일의 실제 값과 일치했고, 기존 대상 해시가 유지됐다. 네 프로세스 모두 종료 코드 0이었다.

| MCP 합성 원본 | SHA-256 |
| --- | --- |
| HWP | `340ff1147320563921414c77236f4f98a904eea8c25ed901aa37f76ee05fcf1e` |
| HWPX | `9f77415ff36f854119a28681e82ac1e2eaa10cf87aef32416d7eaaf456fa6419` |

`build/task17/03701a3c/mcp-desktop/mcp-desktop.json`의 SHA-256은 `ca97139a162429098733d026e5206b132587fcb6c6271530c4a488638f6eebac`이다. 실제 stdio 응답과 버튼 로그는 각 사례 폴더의 `stdout.jsonl`과 `desktop.log`에 있다. `exact-claude/mcp-stdio.log`의 SHA-256은 `0196a98ae494d07cd26e752ffb1f38c685742b476563121909d7cf8188ec7751`이다.

정확한 기준 CLI와 Poppler로 승인된 두 사본을 다시 열어 `승인 사본`을 추출했다. 읽기 후 사본 지문도 같았다. PDF 생성에서 `D2Coding` 대체 글꼴 경고가 있었다. 증거는 `exact-final/mcp-readback.log`다.

## 격리 앱 재현

`$rustToolchain`과 `$mingwBin`은 고정 도구 경로다. 앱의 Claude 테스트와 로컬 전송 코드를 컴파일하기 위해 두 테스트 기능을 지정한다. 제품 소스는 기준을 유지하고 테스트용 아카이브 사본에서만 창 드라이버를 연결한다.

```powershell
$root = 'build/task17/03701a3c'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact-final" `
  -IsolatedDesktopTests -ModelLoopbackTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/claude-word-source" -ClaudeWord
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/claude-word-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/claude-word-build" `
  -ExistingCheckpointBuild "$root/exact-final" -IsolatedDesktopTests -ModelLoopbackTests
& ./scripts/Verify-NativeAgentChildren.ps1 `
  -TestExecutable "$root/claude-word-build/editor-app-tests.exe" `
  -OutputDirectory "$root/app-children" -ClaudeWord
```

## MCP 재현

아카이브의 `src/bin/jueony-doc.rs`와 `src/bin/jueony_doc_mcp`를 독립 폴더에 복사한다. `scripts/native-verification/mcp_desktop_bootstrap.rs`를 같은 위치에 두고 Windows `main`의 `cli::run()` 직전에 `attach_mcp_verification_desktop();`를 추가한다. Windows 조건의 `include!("mcp_desktop_bootstrap.rs")`로 함수를 포함한다. 같은 체크포인트의 라이브러리, `windows`, `serde`, `serde_json`, `tempfile`, `sha2`, `rhwp_wrap`을 링크하고 `CARGO_PKG_VERSION`에 매니페스트 값 `0.1.0`을 지정한다. [Rust 연결 명령의 공통 옵션](nr-26-0d3a8d4a-checkpoint.md#재현)

```powershell
& ./scripts/Verify-NativeMcpDesktop.ps1 -IsolatedCli $isolatedCli `
  -FixtureDirectory build/task17/0d3a8d4a/cases-final -OutputDirectory "$root/mcp-desktop"
```

## 실환경 상태

설치된 한글 2024와 상호 편집, 외부 실계정, 실제 두벌식·화면 읽기, 물리 장치와 실제 인쇄, 최종 출시는 환경 응답 대기로 `NOT_RUN`이다.
