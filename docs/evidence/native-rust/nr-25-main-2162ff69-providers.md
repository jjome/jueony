# NR-25 2162ff69 네 공급자와 혼합 인용 설치 검수

앱과 래퍼의 빌드 기준은 `2162ff699bd6ea07cce5a1a0f4fba0f470a675a4`다. [고정 Windows GNU 도구와 worktree 캐시](nr-25-offline-kit.md)로 `cargo build --locked --offline --release --jobs 2 --target x86_64-pc-windows-gnu --target-dir build/nr25/baseline-build/target --manifest-path apps/editor-native/Cargo.toml`을 3분 10초에 완료했다. 기존 패키저로 두 CLI와 선택 Poppler를 포함했다. 키트는 `build/nr25/main-2162ff69/kit`에 있고 매니페스트 SHA-256은 `73a430fa3f04b67a91d0f2e0d36bf3d187ccc256dde4275a256e41c3338802e5`다. [빌드 영수증](nr-25-2162ff69/verification-editor-build.json)

합성 자료는 `apps/editor-native/tests/support/office_ranking_corpus.rs`의 `workbook()`, `pdf()`, `document()`를 임시 Cargo example로 호출해 각각 `a.xlsx`, `b.pdf`, `c.docx`로 생성했다. 생성기에도 같은 `--locked --offline --release` 및 GNU 대상·캐시를 적용했다. 검수는 실제 설치 EXE와 폐기 Known Folder를 사용했다.

```powershell
$run = 'build/nr25/main-2162ff69'
./scripts/native-verification/Test-InstalledProvidersAndMixedReferences.ps1 `
  -BuildRun $run -ScratchDirectory "$run/gui-reproduction" -CorpusDirectory "$run/corpus"
```

- OpenAI, Claude, Gemini, HyperCLOVA X 메뉴에서 각각 합성 입력을 받아 외부 전송 확인 화면에 표시했으며 송신 전에 취소했다.
- 연결된 PDF·DOCX·XLSX를 함께 선택하고 `CITE-48000`을 검색했다. XLSX 셀 3개, PDF 쪽 2개, DOCX 문단 2개의 위치와 순서를 비교했다. PDF 1쪽 발췌를 선택해 내용을 확인하고 공급자 입력 전에 취소했다.
- 세 원본·사본, 합성 업무, 설치 파일의 해시를 유지했고 자격 증명 폴더가 생성되지 않았다. [설치 GUI 로그](nr-25-2162ff69/gui.txt)

실제 전송은 이번 설치 검수 범위에 포함하지 않았다. 동일 호스트의 이전 진단에서 IPv4 루프백 연결에 Winsock `10013`이 발생했다. 이번에는 재시도하거나 정책을 수정하지 않았다. 원자적 파일 교체가 가능한 폐기 LocalAppData가 필요한 설치 GUI 업무·보기 저장도 남아 있다. [이전 진단](nr-25-optional-poppler.md) · [공급자·혼합 인용 소스 통합 근거](nr-20-hyperclova-mixed-citations.md)
