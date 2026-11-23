# NR-25 af6a8b3a PDF 참고자료와 합성 AI 검수

앱과 래퍼의 빌드 기준은 `af6a8b3a7a0f8346cbd13d6dd5d390bb0485a93b`다. [기존 고정 도구·엔진과 로컬 Cargo 캐시](nr-25-offline-kit.md)를 사용했다. `cargo build --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --target-dir build/nr25/baseline-build/target --manifest-path apps/editor-native/Cargo.toml`은 2분 27초에 완료됐다. 기존 패키저와 키트 생성기로 `0.1.0-main.af6a8b3a`를 만들었다. 로컬 경로는 `build/nr25/main-af6a8b3a/kit`이고 매니페스트 SHA-256은 `bd290891e4530023b023948def4b3c4c577c69b94c93355552be0a9e7826a783`이다. 영수증의 SHA-256은 `5ba75c97175a2d86e94519932f737b544530f4695c43cccd9cc46ac8424e0942`다. [빌드 영수증](nr-25-af6a8b3a/verification-editor-build.json)

## 패키지와 PDF 도구 탐색

패키지는 GUI·CLI, 엔진과 빌드 영수증, Cargo 잠금, 라이선스와 공지를 담는다. Poppler EXE·DLL과 AI 키는 패키지에 없다. PDF 참고자료에는 프로세스의 `JUEONY_PDFTOTEXT`에 지정한 신뢰 로컬 절대 경로 및 Windows 로더가 찾을 수 있는 DLL이 필요하다. 검수에서는 기존 Poppler 26.07.0의 `pdftotext.exe` SHA-256 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`를 대조하고, 기존 런타임의 DLL 경로를 테스트 자식 PATH에 추가했다. [준비 도구 출처](nr-07-cli-pdf-poppler.md)

```powershell
$run = 'build/nr25/main-af6a8b3a'
./scripts/native-verification/Test-InstalledPdfReference.ps1 -BuildRun $run `
  -ScratchDirectory "$run/pdf-reproduction" -PdfFixture $syntheticPdf `
  -PdfTextTool $trustedPdftotext -PopplerDllDirectory $popplerDllDirectory
```

합성 PDF는 기존 Poppler 검수에서 생성한 `check-_p43063o/hwp-1-2.pdf`였다. 새 격리 Known Folder에 합성 업무·채팅과 worktree PDF 연결 폴더를 준비했다. PATH에 도구가 있어도 변수를 제거하면 PDF가 보이지 않았다. 절대 경로를 명시하면 PDF가 표시됐고 검색한 발췌에 합성 검색어가 들어 있었다. 공급자 입력 전에 취소했으며 PDF 원본·사본, 합성 업무 파일의 해시는 유지됐다. 실제 설치본의 확인 버튼을 직접 호출한 재실행이 통과했다. 앞선 자동 조작 중 인용 창 대기, 메뉴 초기화, 검색 버튼 조작에서 시간 초과 또는 실패가 발생했다. [설치 PDF 로그](nr-25-af6a8b3a/pdf-click.txt)

## 합성 AI와 실행 조건

| 경로 | 결과 |
|---|---|
| 설치본 합성 AI 입력 | `Test-InstalledFeatureDialogs.ps1 -BuildRun $run -ScratchDirectory <새 폴더>` 통과. 합성 입력이 외부 전송 확인 창에 나타났으며 전송 전에 취소했다. 자격 증명 폴더가 생성되지 않았다. |
| 같은 소스의 PDF 전송 계약 | `cargo test --lib pdf_only_explicitly_approved_text_crosses_the_sender_contract -- --ignored` 통과. 위 로컬 Poppler, 같은 GNU 대상·캐시와 `--locked --offline --release` 사용. |
| 같은 소스의 합성 OpenAI 도구 요청 | `synthetic_openai_tool_request.rs`를 임시 Cargo example `apps/editor-native/examples/nr25_synthetic_openai_tool_request.rs`로 복사해 동일 도구·대상으로 `cargo run --locked --offline --release --example nr25_synthetic_openai_tool_request` 실행 후 임시 파일을 제거했다. 미승인 거부, 강제 함수 스키마와 단일 슬롯, 합성 응답 해석과 취소를 확인했다. 테스트 전송 클로저만 호출했다. |
| 로컬 WinHTTP 루프백 | `cargo test --lib --features model-loopback-tests openai_chat_approval_controls_real_wire_dispatch_and_cancellation -- --ignored`는 `Transport(12029)`로 실패했다. 승인 뒤 로컬 HTTP 송신을 확인하려면 격리 프로세스의 루프백 연결이 가능해야 한다. |

외부 공급자 송신, 실제 계정·키, 설치본의 실제 업무 저장, 운영 프로필과 전역 환경 설정은 변경하거나 검증하지 않았다. 설치 업무 저장에는 원자적 교체가 가능한 별도 폐기 프로필이 필요하다.
