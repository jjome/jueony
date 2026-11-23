# NR-26 af6a8b3a OpenAI 도구 요청과 PDF 승인

작업 17 · R15 · 2026-11-24 · Windows x64 GNU Rust 1.93.1

앱 기준은 `af6a8b3a7a0f8346cbd13d6dd5d390bb0485a93b`다. 커밋 ID를 확인한 앱·래퍼 아카이브의 SHA-256은 `86f9397b6ba8d123d959991ce9c382e8215cb51c672586f30abff335fa30167b`다. 엔진 준비 입력과 패치는 기존 검증 캐시와 같다. [기준 아카이브와 고정 도구](nr-26-ae5f0b50-checkpoint.md#재현)

## OpenAI 루프백 도구 승인

`agent_review::tests::openai_wire`는 3건 통과했다. 요청의 구조화된 호출은 로컬 승인 전 편집할 수 없고, 잘못된 실행·범위·완료 상태를 거절한다. 승인된 편집은 한 번의 Undo로 돌아갔다.

별도 비활성 데스크톱에서 합성 OpenAI WinHTTP 서버를 `127.0.0.1`에 바인딩했다. `POST /v1/responses`, 합성 키의 인증 헤더, 선택 모델과 본문, 허용된 단일 도구의 정확한 스키마와 슬롯, `parallel_tool_calls/store/stream` 값이 모두 거짓임을 대조했다. 거절, 오래된 편집, 작업자 취소, 미완료 호출, 알 수 없는 도구, 범위 밖 슬롯에서는 승인 메시지를 게시하지 않았다. 승인 사례는 적용 뒤 Undo로 돌아갔다. 각 HWPX 원본의 전체 바이트를 확인했다.

## PDF 발췌 한도

합성 PDF 여섯 개와 로컬 Poppler로 승인 한계값을 재현했다. 8개 인용은 승인 검토가 가능했고 9개는 거절됐다. 개별 발췌는 4096바이트가 허용됐고 4097바이트가 거절됐다. 4096바이트 발췌 4건은 문서 이름을 합친 승인 예산 16KiB를 넘겨 거절됐다. 원본 PDF 바이트는 유지됐다.

기준의 `pdf_only_explicitly_approved_text_crosses_the_sender_contract`를 로컬 Poppler로 실행해 1건 통과했다. PDF 두 개의 세 검색 결과 중 명시 선택한 세 번째 쪽의 단일 발췌만 JSON에 담겼다. 다른 쪽, 다른 파일, 행의 나머지와 원본 PDF가 송신 데이터에서 제외됐고 빈 승인·중복 승인·모델 변경·타 채팅 스코프·원본 교체를 거절했다.

## 채팅 전환·취소와 자식 프로세스

채팅 모델 메뉴 1건, OpenAI 루프백 7건, PDF 검토 6건을 별도 비활성 데스크톱과 자식 프로세스로 실행했다. 14개 자식이 모두 종료 코드 0으로 통과했다. PDF 검토의 승인 사례만 합성 공급자에게 도달했다. 취소, 다른 채팅으로 전환, 모델 변경, 목적지 변경, 선택 원본의 고의 교체는 디스패치를 차단했다. 열어 둔 HWP와 미선택 PDF 원본을 바이트 단위로 확인했고, 선택 PDF는 고의 교체 사례에서만 교체 시험 바이트를 담았다. 공용 합성 PDF와 `pdftotext.exe`의 지문은 실행 전후 같았다.

초기 격리 실행에서 테스트 드라이버의 Win32 훅 등록이 액세스 거부를 반환했다. 최종 테스트 소스는 소유 창과 정확한 제목으로 PDF 대화 상자를 찾는 타이머를 사용한다. 제품 소스와 사용자 데스크톱에는 변경이 없었다.

| `build/task17/af6a8b3a` 아래 증거 | SHA-256 |
| --- | --- |
| `children-timer/agent-children.json` | `581b6b23c1c72ae36466d863870905d9265be7a976a4fec3bf9c6bad526c71b4` |
| `openai-pdf-timer-build/editor-app-tests.exe` | `51f5a3754643a6bbe2afcf838f27e5ba08e3e221cb535cb7693f2e85c31e9fe4` |
| `openai-pdf-build/openai-tool-contract.log` | `80b99201b76050724598d61dce9931a6753c5f656fa22561ddb2166fb223ce46` |
| `exact/pdf-approval-limits.log` | `9d4e4cc2b2df3e542a9529cc4b7efaaf3d2076e73a84204f5e91d3dab6e5c18a` |
| `exact/pdf-sender-contract.log` | `bc8b09cbda57ecd6e1b08b8a71549bbccd7284df55f3d1ce6bbb555c67b89f13` |
| `synthetic-two-pages.pdf` | `bc4818624c12f1a6bfdea877dae9a22b83d000fd0601fbb5c603ac02b5be97f0` |

## 재현

위 기준을 아카이브할 때 `apps/editor-native`, `engine/rhwp-wrap`, `apps/editor/src-tauri/src/storage.rs`, `fixtures/rag-evaluation`을 포함한다. 엔진의 기존 Cargo 개발 타깃을 사용한다. `$rustToolchain`, `$mingwBin`, `$pdfToText`에는 고정 도구의 경로를 지정한다. PDF 입력 `$fixture`는 앞선 합성 A4·Letter 검수의 `hwpx-1-2.pdf` 사본이다. [합성 PDF 입력과 Poppler](nr-07-cli-pdf-poppler.md)

```powershell
$root = 'build/task17/af6a8b3a'
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/exact" `
  -IsolatedDesktopTests -ModelLoopbackTests
& ./scripts/New-NativeAgentVerificationSource.ps1 -SourceDirectory "$root/source" `
  -OutputDirectory "$root/openai-pdf-timer-source" -OpenAiPdf
& ./scripts/Build-NativeCheckpointProbe.ps1 -SourceDirectory "$root/openai-pdf-timer-source" `
  -CargoTargetDirectory build/task17/target -RustToolchainDirectory $rustToolchain `
  -MingwBinDirectory $mingwBin -OutputDirectory "$root/openai-pdf-timer-build" `
  -ExistingCheckpointBuild "$root/exact" -IsolatedDesktopTests
& ./scripts/Verify-NativeAgentChildren.ps1 `
  -TestExecutable "$root/openai-pdf-timer-build/editor-app-tests.exe" `
  -OutputDirectory "$root/children-timer" -OpenAiPdf -PdfToText $pdfToText -PdfFixture $fixture
```

`pdf_approval_limits.rs`는 같은 기준의 라이브러리에 링크한다. 인수는 Poppler `pdftotext.exe`의 절대 경로와 새 합성 출력 폴더다. [Rust 연결 명령의 공통 옵션](nr-26-0d3a8d4a-checkpoint.md#재현)

## 실환경 상태

외부 Agent 실계정, 한글 2024, 실제 IME와 화면 읽기, 물리 인쇄 및 최종 출시는 `NOT_RUN`이다.
