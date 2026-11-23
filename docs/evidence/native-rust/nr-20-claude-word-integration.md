# NR-20 Claude 모드와 NR-22 DOCX 승인 통합

기준은 main `af6a8b3a`다. Claude 후보 `2941760f`를 먼저 병합하고, DOCX 후보 `5074af87`은 별도 단계로 연결했다. 합성 키와 127.0.0.1만 사용했다.

## Claude 중간 후보

`6bd6daebf069fd23c9fbe7390eda77e323b66b95`에서 실제 Win32 Claude 메뉴의 일반 응답과 본문 다듬기의 구조화 응답을 같은 Messages 어댑터와 WinHTTP 루프백으로 실행했다. 일반 요청에는 도구 필드가 없었고 텍스트 응답이 반환됐다. 도구 모드에서는 거절, 범위 밖 요청, 중복 호출, 적용 대기 중 취소, 문서 변경, 승인·적용·Undo를 확인했다. HWPX 파일은 원본 바이트를 유지했다. Claude 및 OpenAI 도구 회귀 각 1개가 통과했다.

로그는 `build/rhwp-wrap/nr20-intermediate-native_claude_rewrite_winhttp_integration.log`, `build/rhwp-wrap/nr20-intermediate-native_openai_rewrite_wire_integration.log`에 있다.

## PDF·DOCX 승인 범위

격리 Win32 데스크톱에서 실제 참고 자료 메뉴를 사용한다. PDF는 선택된 페이지 발췌와 현재 채팅·모델·대상 서버의 일치를 검사한다. DOCX는 표 안 세 번째 문단에서 선택한 발췌만 승인 대상으로 삼는다. 취소, 다른 채팅, 원본 교체, 잘못된 DOCX를 거부한다. 자세한 로컬 PDF 도구 및 자료 설정은 [참고 자료 검증](nr-22-targeted-validation.md)에 있다.

```powershell
$cargoArgs = '--locked','--offline','--manifest-path','apps/editor-native/Cargo.toml',
    '--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/nr20-target'
foreach ($filter in 'native_claude_rewrite_winhttp_integration','native_openai_rewrite_wire_integration','native_pdf_chat_model_dispatch','native_word_reference_dispatch') {
    cargo test @cargoArgs --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests $filter -- --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
cargo test @cargoArgs --lib reference -- --include-ignored --test-threads=1
```

Windows GNU 1.93.1과 캐시된 고정 의존성으로 래퍼·라이브러리·테스트를 다시 컴파일했다. `rustc --test` 실행에서 위 Win32 필터 4개와 라이브러리 `reference` 필터 27개가 통과했다. 로그는 `build/rhwp-wrap/nr20-word-claude-<필터>.log`에 있다. 배포 빌드와 실제 계정 호출은 별도 범위다.
