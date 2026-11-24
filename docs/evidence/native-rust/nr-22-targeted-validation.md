# NR-22 Windows 표적 검증

## 혼합 검색의 세션 내 증분 색인

`8a566a23` 기준 후보에서는 실제 Win32 검색 창을 열어 둔 채 DOCX를 바꿨다. 이전 결과를 선택하려 하면 미리보기가 비워지고 선택 단추가 비활성화됐다. 다시 검색해 같은 문단의 새 텍스트를 확인한 뒤 취소했고, 송신 작업은 시작되지 않았다. 세 형식의 인용 ID 재사용을 대조하는 코퍼스와 날짜·판본 테스트를 함께 실행해 3개 통과했다. 로그 `build/rhwp-wrap/nr22-incremental-8a56-final/regression.log`의 SHA-256은 `1a748a210fdefee0e13ff00ffc43adfd9443b738bcd968c58b98486b8de8d881`이다.

검색을 다시 실행하면 선택한 연결 파일의 SHA-256을 확인한다. 그대로인 파일은 이미 추출한 텍스트와 인용 ID를 재사용한다. 바뀐 파일만 다시 추출하고 같은 정렬 위치에서 새 인용 ID를 발급한다. 미리보기와 승인에서는 기존대로 원본을 재검사하며, 이전 판본의 인용을 새 판본에 적용하지 않는다. 이 갱신은 현재 검색 세션에서 동작한다.

Windows GNU 테스트 바이너리에서 아래 세 필터를 실행해 3개 통과, 0개 실패를 확인했다. 로그는 `build/rhwp-wrap/nr22-incremental/regression.log`이며 SHA-256은 `20e15bc6c6a58d4cae2d3db3da18977fee3e0e5f27246c4335fd445b108690fd`다. 기존 Poppler와 로컬 루프백을 사용했다.

신뢰된 로컬 `JUEONY_PDFTOTEXT`가 설정된 Windows에서 `office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits`를 실행한다. 합성 XLSX·PDF·DOCX를 하나씩 바꿔 순서 유지, 바뀐 파일의 이전 인용 거절, 나머지 파일의 인용 재사용과 원본 보존을 검사한다. `native_ranked_office_reference_dispatch`와 `native_version_conflict_and_insufficient_evidence`는 격리 Win32에서 선택한 발췌 한 건의 로컬 송신과 원본 교체·근거 부족의 송신 차단을 검사한다.

준비 엔진은 원래 작업 폴더의 `build/rhwp-wrap/pinned-rhwp`에서 현재 worktree의 같은 상대 경로로 복원한다. 기준 커밋의 엔진 패치 253개를 준비 매니페스트의 이름·SHA-256과 대조했다. 복원한 `.jueony-prepared.json`의 SHA-256은 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe`다.

```powershell
pwsh -NoProfile -File scripts/test-native-reference.ps1 -ToolsRoot 'C:/Users/jjome/Documents/work/projects/jueony/jueony/.tools'
```

빌드 산출물과 임시 테스트 프로필은 worktree의 `build/rhwp-wrap/nr22-validation`에 둔다. `-Window`를 붙이면 기존 Windows 앱의 외부 원문 변경 재검사도 실행한다. 두 경로 모두 오프라인이며 모델 호출이 없다.

이전 WebView 코퍼스 평가기는 Git 이력 `3c35a1e8:scripts/verify-rag-corpus.mjs`에 있다. 그 평가는 당시 TypeScript 어댑터와 WASM 엔진을 사용한다. Rust 코퍼스 테스트는 현행 `fixtures/rag-evaluation`의 정답 질문 중 HWP·HWPX 근거가 있는 9개 질문에서 정답 문자열이 원문 좌표에서 정확히 인용되는지 검사한다. 검색어로 정답 문자열을 사용하므로 자연어 검색 순위, 판본 결정, 무응답 판정은 별도 평가가 필요하다.

## 표적 실행 결과

- Windows GNU Rust 1.93.1에서 현재 `reference_index.rs`와 `reference_transfer.rs`를 직접 컴파일하고, 원래 작업 폴더의 기존 네이티브 라이브러리 캐시에 연결했다. 업무 격리, 다중 문서의 정확한 문단·셀 인용, 새 색인·갱신·첨부 해제 시 인용 무효화, 승인 전송과 HWP·HWPX 코퍼스를 포함한 7개 테스트가 통과했다. 로그는 `build/rhwp-wrap/nr22-validation/cached-reference-tests.log`에 있다.
- 변경한 `reference_selection_dialog.rs`의 Windows 메타데이터 컴파일이 통과했다. Windows 대화상자 조작은 별도 확인이 필요하다.
- 현재 `window.rs`의 원본 검사 함수와 기존 회귀 테스트를 표적 하니스에 가져와 변경한 선택 창 모듈과 함께 컴파일했다. 파일 교체와 다른 프로세스의 업무 전환을 거절하고 복원한 원문 바이트를 보존하는 테스트 1개가 통과했다. 로그는 `build/rhwp-wrap/nr22-validation/cached-fingerprint-test.log`에 있다.

## 임시 첨부의 채팅 격리 계약

- `temporary_references::TemporaryReferences` 포트는 첨부와 색인을 메모리에 보관한다. 현재 스냅샷을 다시 읽어 프로필 경로, 활성 업무, 활성 채팅을 검증하며, 첨부 ID도 발급한 세션에서만 사용할 수 있다.
- 사용자가 고른 HWP·HWPX를 등록하고, 검색·원본 읽기·검토 캡처·승인 소비에서 파일의 SHA-256을 확인한다. 개정된 파일은 다시 첨부해야 한다. 인용 열기는 지문 확인에 사용한 바이트를 반환한다.
- 앱 연결부는 채팅별로 세션을 소유하고 채팅이 끝날 때 포트를 닫거나 폐기한다. 인용문과 전송 목적지를 표시하고 사용자가 승인하면 토큰을 발급한다. 이 단계에서 Window나 모델 wire 변경은 없다.
- Windows GNU `rustc --test` 캐시 연결 하니스에서 신규 3개를 포함한 25개 테스트를 통과했다. 합성 HWPX로 같은 업무의 다른 채팅, 같은 ID의 다른 프로필, 다른 세션의 첨부 ID, 파일 교체, 첨부 제거와 세션 종료를 검증했다. 로그는 `build/rhwp-wrap/nr22-validation/cached-temporary-final.log`에 있다.

- 등록 시 활성 `WorkspaceId`와 `ThreadId`를 한 쌍으로 기록하고, 대화에 종속된 메모리에서 첨부와 색인을 소유한다.
- 목록, 검색, 인용 재열기, 모델 전달 승인 및 승인 소비 단계에서 활성 쌍과 첨부 소유 쌍을 각각 대조한다. 같은 업무의 다른 채팅에서도 첨부와 인용은 조회할 수 없다.
- 첨부 해제 또는 원본 개정으로 첨부 세대가 바뀌면 기존 인용과 그 인용을 포함한 승인을 거절한다. 채팅 종료로 색인을 폐기하면 해당 색인의 인용을 모두 무효화한다.
- 검증은 같은 업무의 두 채팅, 다른 업무의 한 채팅, 채팅 전환 후 승인 소비, 첨부 해제 후 기존 인용 및 정확한 원문 위치를 포함한다. 연결 폴더의 자료는 별도의 업무 권한 경계를 따른다.

## G126 PDF 텍스트 추출과 색인

`pdf_reference::PopplerPdfExtractor`는 앱이 구성한 로컬 `pdftotext.exe`에 원본 바이트의 임시 복사본을 전달한다. 페이지별 UTF-8 텍스트를 색인하고, 인용에 1부터 시작하는 페이지 번호와 해당 페이지의 바이트 범위를 제공한다. 인용 읽기 전에 현재 원문 SHA-256을 확인한다. 같은 SHA-256이면 색인을 재사용하고, 바뀐 원문의 추출이 성공하면 해당 PDF의 색인만 교체한다. 이미지 PDF에는 OCR을 적용하지 않는다.

```powershell
$root = 'C:/Users/jjome/Documents/work/projects/jueony/jueony'
$probe = "$root/build/rhwp-wrap/native-cli-pdf-poppler-probe"
pwsh -NoProfile -File scripts/test-native-reference.ps1 -ToolsRoot "$root/.tools" -PdfTextTool "$probe/poppler/Library/bin/pdftotext.exe"
```

실행에는 기존 시험용 Poppler 26.07.0을 사용했다. `pdftotext.exe` SHA-256은 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`다. Windows GNU `rustc --test` 표적 하니스에서 3개 테스트를 통과했다. 생성한 PDF에서 빈 중간 페이지 보존, 정확한 인용 범위, 원문 교체와 실패한 갱신, 빈 검색 결과를 검사했다. 기존 합성 한영 PDF의 두 번째 페이지에서 한글 인용과 원본 바이트 보존을 추가로 확인했다. 로그는 `build/rhwp-wrap/nr22-validation/pdf-reference-tests.log`에 있다.

## PDF와 HWP·HWPX 혼합 조회 연결 계약

- 채팅 연결부는 기존 `TemporaryReferences` 세션에 해당 채팅에서 고른 파일을 등록한다. PDF는 앱에서 구성한 신뢰된 로컬 도구로 `attach_pdf`를 호출하고, HWP·HWPX는 기존 `attach`의 반환 ID를 `MixedReferenceId`로 변환한다.
- `mixed_attachments`로 목록을 구성하고, 선택한 ID로 `find_mixed`를 호출한다. PDF는 `pdf()`의 1 기반 페이지와 바이트 범위를, HWP·HWPX는 `native()`의 문단 또는 셀 주소를 표시한다. 결과의 정확한 인용문은 `read_mixed`, 다시 열 원본 바이트는 `load_mixed_source`에서 가져온다.
- 활성 프로필·업무·채팅과 발급 세션을 대조한다. 파일 교체가 감지되면 인용과 로드를 거절한다. 제거한 첨부를 다시 등록하면 새 ID로 검색해야 한다. 채팅 종료 시 기존 세션과 함께 PDF 색인을 폐기한다.
- PDF 송신 시 `capture_pdf_review`에 사용자가 선택한 PDF 인용만 전달한다. UI에 모델, 목적지, 파일명, 페이지 및 정확한 발췌를 표시하고, 명시 승인을 받으면 `approve`와 `consume_pdf_approval`을 호출한다. 소비 단계에서 활성 업무·채팅, 모델·목적지, 문서 지문과 발췌를 다시 검사한다. 기존 HWP·HWPX 승인 경로는 유지한다.
- 소비 결과는 기존 `ModelReferenceData`다. PDF 위치는 `{"kind":"pdf_page","page":3}` 형태의 1 기반 페이지 번호다. 인용에는 파일명, 페이지 내 UTF-8 바이트 범위와 승인한 발췌만 들어간다. 기존 공급자 어댑터는 이 JSON을 사용자 메시지의 참고 자료 데이터로 전달한다. 공용 Window의 승인 UI 연결은 통합 범위다.
- Windows GNU `rustc --test --target x86_64-pc-windows-gnu`로 작업공간과 참고 자료의 현재 소스를 기존 엔진 캐시에 연결하고, `--include-ignored`와 위 로컬 Poppler로 실행했다. 28개가 통과했다. 신규 합성 PDF·HWPX 혼합 테스트에서 정확한 3쪽 인용과 원본 바이트, 타 업무·타 채팅 및 타 세션의 접근 거절, 원본 교체와 첨부 제거 뒤 인용 무효화를 확인했다. 로그는 `build/rhwp-wrap/nr22-validation/cached-scoped-pdf-tests.log`에 있다.
- 동일한 방법으로 현재 송신 DTO 모듈까지 연결한 Windows 하니스에서 30개가 통과했다. 같은 근거가 있는 PDF 두 개와 페이지 세 곳 중 사용자가 고른 단일 인용 1건만 직렬화되는지 실제 JSON을 대조했다. 빈 승인, 중복 인용, 모델 변경, 타 업무, 같은 인용문을 남긴 원문 교체를 거절했다. 네트워크 요청은 없었다. 로그는 `build/rhwp-wrap/nr22-validation/cached-pdf-approval-tests.log`에 있다.

## Win32 PDF 선택과 명시 승인

`81d2abc5`를 반영한 작업 브랜치에서 기존 참고 파일 선택 창과 인용 확인 창을 연결했다. 실행 환경의 `JUEONY_PDFTOTEXT`에 신뢰된 Poppler 절대 경로를 설정하면 연결 폴더에 PDF를 표시한다. PDF와 한글 문서는 각각 선택한다. PDF를 검색하면 파일명과 페이지를 표시하고, 선택한 발췌와 페이지를 모델·목적지와 함께 기존 명시 승인 창에 표시한다. 검색과 승인에서는 업무에 연결된 폴더 읽기 경로를 사용하고 현재 파일 지문을 확인한다.

아래 명령은 Win32 대화상자를 열고 테스트 자체가 컨트롤에 메시지를 보낸다. 기존 한영 합성 PDF를 읽고 테스트용 임시 폴더에 복사한다. 공급자 요청은 실행하지 않는다.

```powershell
$root = 'C:/Users/jjome/Documents/work/projects/jueony/jueony'
$probe = "$root/build/rhwp-wrap/native-cli-pdf-poppler-probe"
$env:JUEONY_PDFTOTEXT = "$probe/poppler/Library/bin/pdftotext.exe"
$env:JUEONY_PDF_UI_FIXTURE = (Get-ChildItem "$probe/check-*" -Filter 'hwpx-1-2.pdf' -Recurse | Select-Object -First 1).FullName
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'build/rhwp-wrap/nr22-validation/target'
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test win32_pdf_reference_dialog -- --include-ignored --test-threads=1
```

실제 확인에는 변경된 대화상자·참고 자료·업무 소스를 기존 네이티브 엔진 캐시에 연결한 Windows GNU `rustc --test` 하니스를 사용했다. **32개 통과, 0개 실패**. Win32 시험은 연결 폴더에서 PDF 선택, 둘째 쪽 검색 결과, 한글 발췌 미리보기, 확인 창의 미선택 텍스트 제외, 취소와 명시 승인, 원본 바이트 보존을 확인했다. 로그는 `build/rhwp-wrap/nr22-validation/win32-pdf-dialog-tests.log`에 있다. 전체 앱 Cargo 빌드는 이 검증에 포함하지 않았다.

## 64033d63 채팅 모델과 PDF 송신 통합 후보

별도 후보 브랜치에 main `64033d63`과 Win32 PDF 후보 `7b74c88a`를 병합했다. 실제 편집기의 ‘참고 자료와 AI 요청’ 메뉴를 호출하며, 테스트용 프로필·로컬 Poppler·합성 공급자만 사용한다. 한글·영문 합성 PDF를 두 첨부로 등록해 둘 다 선택하고, 두 검색 결과 중 한 발췌만 승인 화면에 전달한다.

위 Win32 PDF 환경 변수와 캐시를 준비한 뒤 다음 테스트를 실행한다.

```powershell
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests native_pdf_chat_model_dispatch -- --include-ignored --test-threads=1
```

승인, 취소, 같은 업무의 다른 채팅으로 전환, 같은 목적지에서 모델명 변경, 같은 모델명에서 공급자와 공식 목적지 변경, 승인 중 선택한 PDF 원본 교체를 대조한다. 승인 사례는 공급자의 참고 자료 요청 메서드에 도달해야 한다. 나머지 사례에서는 모델 작업자와 합성 요청이 모두 없어야 한다.

현재 후보의 래퍼, 라이브러리와 전체 편집기 테스트 바이너리를 Windows GNU Rust 1.93.1의 `rustc` 및 캐시된 의존성으로 다시 컴파일했다. 기본 실행은 격리 데스크톱 생성에서 `0x80070005`를 반환했다. 격리 Win32 데스크톱 생성이 허용된 실행에서 아래 검사가 통과했다. 배포용 Cargo 빌드는 별도 검증이다.

| 테스트 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| `native_pdf_chat_model_dispatch` | 1 테스트 및 여섯 시나리오 통과 | `31c2356bd7f217d546ca6b6238a1a39d3aaa06dcf1a5aa71ccb76a450fec4959` |
| `native_model_agent_menu_integration` | 1 통과 | `59eea751ae48f3b424b9230be5b14c0140bd78cd19bd06cf493eeae98cb5477f` |
| `approved_workspace_source_is_rechecked_for_external_changes` | 1 통과 | `a89303608f64065556444199639aa00ff0335ddce36cb6c115aa2af5091ffe32` |

로그는 이 worktree의 `build/rhwp-wrap/nr22-candidate/<테스트 이름>.log`에 있다. 테스트 바이너리 `nr22-pdf-chat.exe`의 SHA-256은 `64c382544ccade20b0fc8cc2d572c39fab3c71f750e2d615cc756c9ea178b51c`이다.

## G126 Word 읽기 전용 추출과 문단 인용

`temporary_references::WordReference`는 사용자가 고른 DOCX 하나를 현재 프로필·업무·채팅에 등록한다. 기존 로컬 Rust 의존성 `zip 8.6.0`과 `roxmltree 0.21.1`을 사용해 `word/document.xml`만 읽는다. 문단 주소는 표 안의 문단과 빈 문단을 포함한 1 기반 XML 순번이다. 인용 바이트 범위는 해당 문단에서 추출한 UTF-8 문자열을 기준으로 한다. 테스트는 합성 DOCX를 ZIP으로 생성하며 외부 파일이나 모델을 사용하지 않는다.

원문 열기와 승인 소비 전에 파일 SHA-256 및 활성 채팅을 다시 확인한다. 송신 DTO의 `word_paragraph` 위치에는 문단 번호와 UTF-8 범위가 들어가며, 명시 승인한 발췌만 직렬화한다. 적용 범위는 UTF-8 본문 파트의 텍스트 런, 탭, 줄바꿈과 표 안 문단이다. 머리말·각주·텍스트 상자, 임의 위치의 본문 파트, 시각적 페이지 위치와 Word UI 연결은 별도 범위다.

```powershell
cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --lib word_reference
```

오프라인 잠금 메타데이터 검사가 통과했다. Windows GNU Rust 1.93.1에서 현재 라이브러리를 캐시된 의존성과 연결해 `nr22-word-tests.exe reference --include-ignored --test-threads=1`을 실행했고 26개가 통과했다. 신규 Word 2개는 표 안 3번째 문단의 한글·이모지 발췌, XML 엔티티, 탭·줄바꿈, 미선택 문단 제외, 타 업무·채팅·첨부 세션, 원문 교체·종료와 비 Word XML·DTD 거절을 확인했다. 기존 PDF·HWP·HWPX 참고 자료 회귀도 통과했다. 로그는 `build/rhwp-wrap/nr22-word/reference-regression.log`에 있다.

## Word Win32 선택과 명시 승인

오프라인 Word 포트 `b1c4a106` 위에 별도 Win32 후보를 구성했다. 기존 ‘참고 자료와 AI 요청’ 메뉴에서 업무에 연결된 폴더의 DOCX 파일을 하나씩 선택한다. 검색 결과에는 파일명과 본문 문단 번호가 표시된다. 선택한 발췌만 승인 창에 표시되고, 승인 뒤 연결 폴더 권한, 현재 채팅, 원본 지문을 확인해 송신 DTO를 생성한다. Word 경로에는 Poppler가 필요하지 않다.

```powershell
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests native_word_reference_dispatch -- --include-ignored --test-threads=1
```

테스트는 합성 DOCX를 격리 테스트 폴더에 생성한다. 같은 텍스트가 있는 두 문단 중 표 안 3번째 문단을 골라 정확한 한글·이모지 발췌를 확인한다. 승인만 합성 공급자에 도달해야 하며 취소, 다른 채팅 전환, 같은 발췌를 남긴 원본 교체 및 Word 네임스페이스가 없는 DOCX는 송신을 시작하지 않아야 한다.

Windows GNU Rust 1.93.1에서 현재 라이브러리와 편집기 테스트 바이너리를 기존 로컬 엔진·의존성 캐시로 컴파일했다. 격리 Win32 데스크톱에서 Word 통합 테스트의 5개 시나리오와 기존 PDF 송신·원본 지문 회귀가 모두 통과했다. 외부 공급자와 사용자 자료는 사용하지 않았다. 로그는 `build/rhwp-wrap/nr22-word-win32/<테스트 이름>.log`에 있다.

| 테스트 | 로그 SHA-256 |
| --- | --- |
| `native_word_reference_dispatch` | `9f4ecef4806bf6037359b49557206d441006201db1a5550f2cd7d9c57369de7f` |
| `native_pdf_chat_model_dispatch` | `8af4a6d6a012b7fd5b9966c5978f24a50fedf9b7990ccf4283218b5a4423cc73` |
| `approved_workspace_source_is_rechecked_for_external_changes` | `35c880c8308af5638ec4261c2068a7b5fc8af1ed122ede237417c73157516bab` |

## G126 Excel 저장 값과 셀 인용 포트

`temporary_references::ExcelReference`는 사용자가 고른 XLSX 하나를 현재 프로필·업무·채팅에 등록한다. Word에서 사용한 로컬 `zip 8.6.0`과 `roxmltree 0.21.1`로 패키지 선언, 워크북, 내부 시트 관계 및 공유 문자열을 읽는다. 각 시트의 정확한 이름과 명시된 A1 주소를 사용한다. 인용 바이트 범위는 추출한 저장 값의 UTF-8을 기준으로 한다. 표시 서식과 수식 계산은 적용하지 않으며, 수식의 캐시와 오류·빈 셀에서는 인용을 만들지 않는다. 기존 XLS 형식과 Win32 UI 연결은 별도 범위다.

조회, 원본 열기, 승인 소비 전에 현재 채팅과 파일 SHA-256을 확인한다. 승인한 한 셀만 `excel_cell` 위치, 시트 이름, 셀 주소, 바이트 범위와 값으로 직렬화한다. 링크가 외부 대상이거나 시트가 누락·중복된 경우와 잘못된 ZIP을 거절한다.

```powershell
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --lib excel_reference
```

새 의존성 설치 없이 `cargo metadata --locked --offline`이 통과했다. Windows GNU Rust 1.93.1에서 최종 라이브러리를 기존 캐시와 연결해 `nr22-excel-final-tests.exe reference --include-ignored --test-threads=1`을 실행했다. 28개 통과, 0개 실패. 신규 Excel 테스트 2개는 합성 시트 두 곳의 동일 B1 주소, 숫자와 공유 문자열, 정확한 단일 셀 승인 JSON, 잘못된 ZIP과 시트 관계, 빈 셀과 수식 캐시 무응답, 타 채팅·업무와 원본 교체 및 SHA-256 보존을 확인했다. PDF·Word·HWP·HWPX 회귀도 통과했다. 로그는 `build/rhwp-wrap/nr22-excel/reference-final.log`에 있다.

## Excel Win32 시트·셀 검색과 명시 승인

오프라인 Excel 포트 `d3d962fe`를 기준으로 별도 Win32 후보를 구성했다. 기존 ‘참고 자료와 AI 요청’ 메뉴에서 연결 폴더의 XLSX를 한 번에 하나씩 선택한다. 리터럴 검색은 표시 시트의 저장 값에서 일치한 범위를 찾고, 파일명과 `시트!셀`을 결과에 표시한다. 숨김·매우 숨김 시트의 값은 색인과 직접 조회에서 제외한다. 승인 창에는 선택된 시트, 셀, 범위와 정확한 발췌가 표시된다. 승인 뒤 연결 폴더 권한, 채팅과 원본을 재검사한 다음 선택한 발췌만 송신 DTO로 만든다.

```powershell
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --lib excel_reference
cargo test --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native --features native-isolated-desktop-tests native_excel_reference_dispatch -- --include-ignored --test-threads=1
```

합성 통합 문서에서 표시 시트와 두 종류의 숨김 시트에 같은 값이 있어도 Win32 검색 결과는 하나다. 승인 화면은 `현행!B1`의 저장 값 `48000.00`에서 선택한 `48000`만 표시한다. 승인 시에만 합성 공급자가 참고 자료 요청을 받으며, 취소, 타 채팅 전환, 같은 발췌를 유지한 원본 교체, 시트 누락은 송신을 시작하지 않는다.

Windows GNU Rust 1.93.1에서 최종 라이브러리와 편집기 테스트 바이너리를 기존 엔진·의존성 캐시로 컴파일했다. Excel 포트 테스트 2개, 격리 Win32 Excel 통합 테스트의 5개 시나리오, 기존 PDF 송신과 HWP·HWPX 원본 지문 회귀가 통과했다. 외부 공급자 호출은 없었다. 로그는 `build/rhwp-wrap/nr22-excel-win32`에 있다.

| 로그 | SHA-256 |
| --- | --- |
| `excel-cell-tests.log` | `988c130ef388f6c6c1ea390c649e0cad5b87cc446d695ec2ed47e1bc44678fd5` |
| `native_excel_reference_dispatch.log` | `4c7af284b335d64928a4d9f78eb77114202aecd677db4f7a9195ec4736301ea6` |
| `native_pdf_chat_model_dispatch.log` | `14a15de35ea5b72d55ab4ae41012ccfd7da5e57689a4f541f1ce2439a7512358` |
| `approved_workspace_source_is_rechecked_for_external_changes.log` | `2dc16ef2aa63f3e313643592cf405890f533f610c4196c028450ba00299218e4` |

## OCR 배포 확인과 PDF·DOCX·XLSX 동시 검색

기존 네이티브 앱 코드·패키징 스크립트, 프로젝트 도구 캐시, Windows 실행 경로와 Program Files를 확인했다. 현재 앱에 연결된 OCR 실행 파일·언어 데이터 또는 배포 구성을 찾지 못했다. 확인된 로컬 Poppler는 `pdftotext.exe`의 텍스트 추출 경로다. 이 후보에서 OCR 다운로드나 이미지 텍스트 판독은 수행하지 않았다.

기존 ‘참고 자료와 AI 요청’ 창에서 같은 연결 폴더의 PDF·DOCX·XLSX를 함께 선택할 수 있다. 결과에 파일명과 PDF 페이지, Word 문단, Excel 시트·셀 주소를 표시한다. 승인 창과 송신 DTO에는 클릭한 인용 한 건이 전달된다. 각 원본은 연결 폴더 권한, 업무·채팅과 SHA-256을 확인하며, 같은 선택 경로를 중복 등록하거나 같은 인용을 승인 목록에 중복 넣으면 거절한다.

기존 Win32 PDF 환경의 `JUEONY_PDFTOTEXT`와 `JUEONY_PDF_UI_FIXTURE`를 설정한 뒤 아래 필터를 실행한다.

```powershell
$referenceTestArgs = '--locked','--offline','--target','x86_64-pc-windows-gnu',
  '--manifest-path','apps/editor-native/Cargo.toml','--bin','jueony-editor-native',
  '--features','native-isolated-desktop-tests'
foreach ($filter in 'native_mixed_office_reference_dispatch','office_batch_rejects_duplicate_sources_and_duplicate_approved_citations') {
  cargo test @referenceTestArgs $filter -- --include-ignored --test-threads=1
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
```

현재 라이브러리와 편집기 테스트 바이너리를 Windows GNU Rust 1.93.1과 기존 캐시로 컴파일했다. 격리 Win32 데스크톱에서 같은 검색 문자열의 3개 형식별 주소가 함께 표시되는지 검사했다. PDF·Word·Excel 각각을 선택해 승인한 경우 합성 공급자가 요청을 받았고, 취소·타 채팅·선택한 Word 원본 교체에서는 작업자와 송신이 없었다. 별도 테스트에서 타 업무의 검색과 미리보기, 중복 선택 경로와 중복 승인 인용을 거절했다. 기존 Excel·PDF 송신과 HWP·HWPX 원본 지문 회귀도 통과했다. 외부 요청은 없었다.

| 로그 경로 `build/rhwp-wrap/nr22-mixed-office` | SHA-256 |
| --- | --- |
| `native_mixed_office_reference_dispatch.log` | `b00cca654f237af047b47ff326b2f4c805025a8ddeb183e5f4731a3e99f4aea1` |
| `office_batch_rejects_duplicate_sources_and_duplicate_approved_citations.log` | `aa8c4d359ab991e0746bf97d4ea544805f062af497c3f652fcc510dbfc2a57ea` |
| `native_excel_reference_dispatch.log` | `2b5cc2bcee33f95e9666ab15d2b3b24618524dc9270196d538817ed919726f9b` |
| `native_pdf_chat_model_dispatch.log` | `115bc1cd2b380dc39207d20cbd30b7d1637a260be1ccde28a5cfe5dd034a2c86` |
| `approved_workspace_source_is_rechecked_for_external_changes.log` | `b692f8c3224504d66793e1f9fd099024c9996a3beb3c884311761172e3b8a519` |

## 최신 main의 혼합 참고 자료 순위 코퍼스

후보는 로컬 main `34f1b7da`와 다중 선택 후보 `c406bc05`를 포함한다. 기준 입력·정답은 `apps/editor-native/tests/support/office_ranking_corpus.rs`에 있다. 동일한 `CITE-48000`을 XLSX 3개 셀, PDF 2개 페이지, DOCX 2개 문단에 넣었다. 타 업무 DOCX와 Excel 숨김 시트에도 같은 문자열을 넣었다.

검색 결과는 연결 폴더의 상대 파일명 순으로 묶고, 각 파일 안의 문서 위치와 일치 범위 순으로 표시한다. Excel은 시트 이름, 숫자 행·열, 시작 바이트 순이다. 이 규칙은 형식이나 근거 신뢰도에 점수를 부여하지 않는다. 테스트는 선택 경로 순서를 바꿔도 아래의 순위와 0 기반 UTF-8 바이트 범위가 유지되는지 대조한다.

| 순위 | 위치 | 범위 |
| --- | --- | --- |
| 1 | a.xlsx · 현행!C1 | 0..10 |
| 2 | a.xlsx · 현행!C2 | 7..17 |
| 3 | a.xlsx · 현행!C10 | 7..17 |
| 4 | b.pdf · 1쪽 | 0..10 |
| 5 | b.pdf · 3쪽 | 0..10 |
| 6 | c.docx · 1번째 문단 | 0..10 |
| 7 | c.docx · 3번째 문단 | 22..32 |

격리 Win32 테스트는 검색어를 바꿔 이전 행과 미리보기가 사라지고 선택이 비활성화되는지 확인한다. PDF 3쪽, DOCX 3번째 문단, XLSX C10을 각각 승인한 경우 로컬 루프백에서 사용자 메시지와 별도 인용 JSON을 받는다. 인용 JSON은 선택한 파일·위치·범위·발췌 한 건과 정확히 일치해야 한다. 취소, 타 채팅·타 업무 전환, 일치 문자열을 유지한 원본 교체는 송신 작업을 차단해야 한다. 새 색인에서 이전 인용을 읽는 동작도 거절해야 한다.

```powershell
$rankingTestArgs = '--locked','--offline','--target','x86_64-pc-windows-gnu',
  '--manifest-path','apps/editor-native/Cargo.toml','--bin','jueony-editor-native',
  '--features','native-isolated-desktop-tests'
foreach ($filter in 'native_ranked_office_reference_dispatch','office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits','office_batch_rejects_duplicate_sources_and_duplicate_approved_citations') {
  cargo test @rankingTestArgs $filter -- --include-ignored --test-threads=1
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
```

Windows GNU Rust 1.93.1과 로컬 엔진·의존성 캐시로 현재 래퍼, 라이브러리, 편집기 테스트 바이너리를 컴파일했다. **7개 테스트 통과, 0개 실패**. 격리 Win32 혼합 테스트의 7개 시나리오 중 승인한 세 경우에만 127.0.0.1로 요청을 보냈다. 요청 본문에서 사용자 메시지와 정확한 인용 한 건을 비교했다. 외부 서비스 요청은 없었다. 포트 테스트는 7개 결과의 위치와 범위, 입력 순서 독립성, 신규 색인에서 이전 인용 거절을 확인했다. Word·Excel·PDF 송신과 HWP·HWPX 원본 지문 회귀도 통과했다.

| 로그 경로 `build/rhwp-wrap/nr22-ranking-main/final` | SHA-256 |
| --- | --- |
| `native_ranked_office_reference_dispatch.log` | `369bbee395624b3b89a873dfcd62bec99340e986c4e2e652076b7ae46cf537c7` |
| `office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits.log` | `6cf5c0ca114d549ad91b011bc29ee1414d92ddc15e17fdaacb562656b0f8c98c` |
| `office_batch_rejects_duplicate_sources_and_duplicate_approved_citations.log` | `435d39f98ddc7fe6ba9a809930d82b40e4f20bbe808b09a39018defd47210df5` |
| `native_excel_reference_dispatch.log` | `5d33f3a122666201291050e824202c96952b7cbe208cd3a21cb8c35b591611c4` |
| `native_word_reference_dispatch.log` | `9902a7fc49cc1692301cc715e70e76a3234ffd08bcec8d78b75b6c8600c8cacf` |
| `native_pdf_chat_model_dispatch.log` | `a7bc1f0a989112c425484238f64aaf8a2b4b040b54560f36876b76204c213b08` |
| `approved_workspace_source_is_rechecked_for_external_changes.log` | `ea0b66cf304262a586f283c564ba5e4395814ea8006ca104187a79a8b77ca713` |

## N033 판본 확인, 근거 부족과 원본 교체

기준은 고정 후보 `86a1e1f7`이다. 기존 평가 규칙은 사용자가 묻는 연도·개정의 근거와 수치·단위가 일치해야 정답으로 인정한다. 근거가 없는 질문에는 추정값이나 인용을 만들지 않고 확인이 필요하다고 답한다. 문자열 일치만으로 정답을 입증할 수 없다. [평가 규칙](../../45-rag-evaluation-corpus.md#5-평가-질문과-판정-방법)과 이전 평가기 `3c35a1e8:scripts/verify-rag-corpus.mjs`에서 이 기준을 확인했다.

Win32 참고 자료 창은 여러 파일에서 일치할 때 판본과 근거 위치 확인을 요청한다. 일치가 없으면 ‘자료 부족’을 표시한다. 결과가 있어도 근거가 부족하면 ‘근거 부족’을 선택할 수 있다. 이 선택은 인용을 닫고 편집기에 자료 부족 및 미송신 상태를 표시한다. 이 흐름은 사용자가 판본과 근거를 선택하는 리터럴 검색이며 자동 최신판 결정이나 자연어 무응답 평가를 수행하지 않는다.

| 합성 입력 | Win32 기대 결과 |
| --- | --- |
| 구본 PDF 36000, 확정 DOCX 48000, 재공고 XLSX 51000의 공통 키 | 판본 확인 문구, 명시 선택 전 승인 불가, 근거 부족 선택 시 송신 없음 |
| 자료에 없는 시행일 | 결과 0개, 자료 부족 및 미송신 |
| 정책 제목만 일치하며 상세 근거가 없는 PDF | 문자열 결과 1개, 근거 부족을 선택하면 미송신 |
| 확정 DOCX의 48000을 정확히 선택 | 명시 승인한 확정판 문구만 표시하고 합성 송신 시작 |
| PDF·DOCX·XLSX 각각의 원본 교체, 인용문 값은 동일 | SHA-256 재검사에서 거절하고 송신 작업 미생성 |

기존 로컬 `JUEONY_PDFTOTEXT`를 설정한다. 합성 PDF는 테스트가 생성한다. OCR 환경과 스캔 PDF 인식은 미검증 상태다. 새 다운로드나 외부 서비스 호출은 없다.

```powershell
$evidenceTestArgs = '--locked','--offline','--target','x86_64-pc-windows-gnu',
  '--manifest-path','apps/editor-native/Cargo.toml','--bin','jueony-editor-native',
  '--features','native-isolated-desktop-tests'
foreach ($filter in 'native_version_conflict_and_insufficient_evidence','native_ranked_office_reference_dispatch','office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits') {
  cargo test @evidenceTestArgs $filter -- --include-ignored --test-threads=1
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
```

고정 후보의 로컬 래퍼·라이브러리 캐시를 재사용해 Windows GNU Rust 1.93.1에서 최종 편집기 테스트 바이너리를 컴파일했다. 격리 Win32에서 **7개 테스트 통과, 0개 실패**. 판본·근거 검사 4개 시나리오와 혼합 순위·송신 검사 9개 시나리오를 포함한다. 세 형식의 파일 교체 사례에는 승인 대상 문구를 유지하고 원본 바이트만 바꿨다. 기존 중복·이전 색인·Word·Excel·PDF 회귀도 통과했다. 로그는 `build/rhwp-wrap/nr22-version-evidence`에 있다.

| 로그 | SHA-256 |
| --- | --- |
| `native_version_conflict_and_insufficient_evidence.log` | `e5edce144cf57e4e2be02a4878e8f46441002c469d7e77539fad4f57df685b2e` |
| `native_ranked_office_reference_dispatch.log` | `f97f19c450d8c7dcf052438a49212d5f9292b1deb3eb5f116baa8661232a8df7` |
| `office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits.log` | `4ed351627ec093f11fadd4466760043133fe40de6eb71dbdd69d871f5c511b7f` |

## 24905af8과 fa6dfd07의 N033 통합 후보

N033 후보 `d64aae30`에 혼합 인용·공급자 후보 `fa6dfd07`과 기준 `24905af8`을 각각 병합했다. 판본 검색의 세 행을 구본 PDF 1쪽, 확정 DOCX 첫 문단, 재공고 XLSX C1로 고정했다. 같은 검색 키의 충돌, 시행일 무일치, 정책 제목만 일치하는 경우에는 ‘근거 부족’을 누른 뒤 편집기에 미송신 상태가 표시돼야 한다. 개별 판본을 명시 선택한 세 경우에는 각각 해당 자료의 정확한 값과 위치 한 건만 127.0.0.1에서 수집한 송신 JSON에 들어가야 한다. 혼합 순위 회귀는 PDF·DOCX·XLSX 각각의 원본을 교체했을 때 송신 이전에 거절하는지도 확인한다.

```powershell
$integratedEvidenceArgs = '--locked','--offline','--target','x86_64-pc-windows-gnu',
  '--manifest-path','apps/editor-native/Cargo.toml','--bin','jueony-editor-native',
  '--features','native-isolated-desktop-tests,model-loopback-tests'
foreach ($filter in 'native_version_conflict_and_insufficient_evidence','native_ranked_office_reference_dispatch','office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits') {
  cargo test @integratedEvidenceArgs $filter -- --include-ignored --test-threads=1
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
```

검증은 기존 신뢰된 로컬 Poppler와 합성 문서를 사용한다. OCR 로컬 의존성은 미확보 상태다.

`cargo metadata --locked --offline`을 통과했다. Windows GNU Rust 1.93.1과 기존 캐시로 현재 래퍼·라이브러리·편집기 테스트 바이너리를 컴파일했다. **12개 테스트 통과, 0개 실패**. 판본·근거 부족, 개별 형식과 원본 지문, OpenAI·Claude·Gemini·HyperCLOVA 루프백을 각각 4개씩 나눠 실행했다. 구본 PDF 36000, 확정 DOCX 48000, 재공고 XLSX 51000의 개별 승인에서 해당 위치와 UTF-8 범위, 발췌 한 건만 실제 요청 본문에 포함됐다. 근거 부족 세 사례와 세 형식의 원본 교체에서 송신 작업은 생성되지 않았다. 실제 외부 요청은 없었다.

| 증거 경로 `build/rhwp-wrap/nr22-version-integrated` | SHA-256 |
| --- | --- |
| `evidence.log` | `9873fcbdef2bfa7b54c1f12e5f7f1a2c3cdefcc97fe364fec7512052cd0f391e` |
| `sources.log` | `2bef958583ffe4de6170a079a0242a48cb05157765812fbe24797a791095ed43` |
| `providers.log` | `49c7eb82d8912b3f5d8703175f19f962c78ddf604b5e179467e229adf158dae7` |
| `nr22-version-integrated.exe` | `48e37474c3ebc99909b5073e98ac6d28c3d0b52caf8cdd907b596046109f26c3` |
