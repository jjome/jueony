# NR-20·NR-21 HyperCLOVA와 NR-22 혼합 인용 통합

기준은 main `f34a0f3a`다. 먼저 HyperCLOVA 후보 `7614857c`를 통합해 `f0472857e6d96951eb8a6eae0626e560bc637734`에서 네 공급자의 실제 Win32 메뉴·WinHTTP를 로컬 루프백으로 검증했다. HCX-005, HCX-007, HCX-DASH-002의 일반 텍스트와 HCX-005의 구조화 도구, 검토 취소·승인·Undo를 확인했다. 네 공급자 4개 통과, 0개 실패. 로그는 `build/rhwp-wrap/nr20-hcx-four-providers.log`에 있다.

별도 커밋에서 혼합 검색·순위 후보 `86a1e1f7`를 병합했다. PDF·DOCX·XLSX는 하나의 검색 경로에서 순위를 정하고, 최종 승인과 송신은 선택한 발췌 한 건만 사용한다. 기존 단일 형식 회귀와 같은 채팅에서 모델이 바뀌면 XLSX 요청이 차단되는 검사를 유지했다.

## 재현

고정 엔진, Windows GNU, 격리 데스크톱과 로컬 루프백이 필요하다. PDF 합성 자료와 Poppler 구성은 [참고 자료 검증](nr-22-targeted-validation.md)에 있다.

```powershell
$cargoArgs = '--locked','--offline','--manifest-path','apps/editor-native/Cargo.toml',
    '--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/nr20-target',
    '--bin','jueony-editor-native','--features','native-isolated-desktop-tests,model-loopback-tests'
cargo test @cargoArgs -- native_ranked_office_reference_dispatch office_ranked_corpus_checks_exact_ranges_and_rejects_old_batch_hits office_batch_rejects_duplicate_sources_and_duplicate_approved_citations native_excel_reference_dispatch native_word_reference_dispatch native_pdf_chat_model_dispatch --include-ignored --test-threads=1
```

Windows GNU 1.93.1 `rustc --test` 빌드에서 위 필터와 원본 교체 검사, 네 공급자 회귀를 함께 실행해 11개 통과, 0개 실패를 확인했다. 혼합 검색에서 결과 순위·범위와 승인된 발췌 한 건의 정확한 루프백 JSON을 대조했다. 취소, 타 업무·채팅, 원본 교체는 전송을 막았다. 실계정 키와 외부 호출은 사용하지 않았다.

최종 로그는 `build/rhwp-wrap/nr20-hcx-mixed-win32-regression.log`이며 SHA-256은 `89d783c61c39e82c375eb4e9169d498fdf7b45a71f7d3a53427a7e83436cd132`다.
