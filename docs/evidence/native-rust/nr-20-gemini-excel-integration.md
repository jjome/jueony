# NR-20·NR-21 Gemini와 NR-22 XLSX 통합

기준은 main `03701a3c`이다. Gemini 후보 `6058404a`는 중간 커밋 `a5816f6fed9127a7edf23be1b36fa17ddd582bd6`에, XLSX 후보 `0dfd452f`는 별도 병합 커밋에 통합했다.

Gemini 중간 후보에서 일반 텍스트와 구조화 도구를 실제 Win32 메뉴와 WinHTTP 루프백으로 실행했다. 도구 승인, 취소, 문서 변경에 따른 무효화 및 Undo가 통과했다. Claude·OpenAI 메뉴 회귀도 통과했다. 로그 접두사는 `build/rhwp-wrap/nr20-gemini-intermediate-`다.

XLSX는 표시 시트의 저장 값을 검색한다. 숨김·매우 숨김 시트에서 같은 숫자가 있어도 검색 결과에는 표시 시트의 셀 하나만 남는다. 승인하면 `현행!B1`의 저장 값 `48000.00`에서 선택한 `48000` 발췌만 합성 공급자에 전달된다. 취소, 채팅 전환, 동일 채팅에서 모델 변경, 원본 교체 및 시트 누락은 전송을 차단한다. PDF와 DOCX의 검색·승인 경로도 함께 유지했다.

고정 엔진, Windows GNU 도구, 격리 데스크톱 및 PDF 테스트용 Poppler와 합성 자료가 필요하다. [PDF 환경 설정](nr-22-targeted-validation.md)

```powershell
$cargoArgs = '--locked','--offline','--manifest-path','apps/editor-native/Cargo.toml',
    '--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/nr20-target'
foreach ($filter in 'native_excel_reference_dispatch','native_word_reference_dispatch','native_pdf_chat_model_dispatch','native_gemini_rewrite_winhttp_integration') {
    cargo test @cargoArgs --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests $filter -- --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
cargo test @cargoArgs --lib reference -- --include-ignored --test-threads=1
```

Windows GNU 1.93.1과 기존 고정 의존성으로 현재 소스를 컴파일했다. 실제 `rustc --test` 실행에서 Win32 4개와 라이브러리 `reference` 필터 29개가 통과했다. 실행 로그는 `build/rhwp-wrap/nr20-gemini-excel-<필터>.log`에 있다. 합성 키와 로컬 루프백만 사용했다.

## main 6f4eed9a 반영 회귀

병합 커밋은 `1d2b399ce42338b3d7e466862b2a04a9aa9759c6`이다. 첫 8개 실행에서 Claude 테스트의 대화상자 제한 시간과 Gemini 테스트의 요청 전 선택 범위 검사가 실패했다. 하니스의 확인 창 대기를 15초로 늘리고 세 제공자의 도구 시나리오에서 편집기의 기존 선택 복원 API로 동일한 입력 범위를 설정했다. 실제 메뉴, WinHTTP, 검토와 Undo 경로는 그대로 실행했다.

두 번째 실행은 OpenAI·Claude·Gemini, PDF·DOCX·XLSX, 업무 채팅별 모델 메뉴와 도구 검토 큐까지 8개 모두 통과했다. 실패 로그는 `build/rhwp-wrap/nr20-6f4eed9a-win32-regression.log`, 통과 로그는 `build/rhwp-wrap/nr20-6f4eed9a-win32-regression-retest.log`다. 통과 로그의 SHA-256은 `2c463b0d26e566a20ce9c0ec7b461eb417188569814820361904a03302db8b0b`다.
