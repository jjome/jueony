# NR-20·NR-21·NR-22 종합 AI 후보

기준 main은 `f71f6bae`다. 구조화 OpenAI 후보 `a3f1f0e8`와 승인 PDF 후보 `5b15a994`를 통합했다. 기존 일반 OpenAI 전송 하니스 `d37fc0eb`를 유지했다.

## 구조화 OpenAI 중간 후보

`e434308a0078695b7336f04a532c849ca388922e`에서 실제 편집기의 본문 다듬기 메뉴를 호출했다. 테스트가 연결 주소를 127.0.0.1로 지정하며, 어댑터의 실제 직렬화와 WinHTTP 전송을 사용한다. 서버는 `POST /v1/responses`, 합성 Bearer 키, 선택 모델과 단일 슬롯 도구 스키마를 검증했다.

응답 승인·거절, 수신 중 취소와 소켓 해제, 문서 변경으로 인한 무효화, 불완전·미지원·범위 밖 도구 호출, Apply 및 Undo를 확인했다. 모든 시나리오의 HWPX 원본 바이트가 유지됐다. 1개 통과, 0개 실패. 로그 `build/rhwp-wrap/nr20-structured-wire-intermediate.log`의 SHA-256은 `5c0f355ac9ca03132dac7f3d624006947216598cc699cacaddd1d0c9b20b98e2`다.

## 종합 후보 재현

고정 엔진과 Windows GNU 도구, 격리 Win32 데스크톱 및 루프백 연결이 가능한 Windows에서 실행한다. [PDF 합성 자료 및 Poppler 설정](nr-22-targeted-validation.md)

```powershell
$runtime = '--offline','--locked','--manifest-path','apps/editor-native/Cargo.toml',
    '--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/nr20-target'
foreach ($filter in 'native_openai_rewrite_wire_integration','native_pdf_chat_model_dispatch','native_model_agent_menu_integration','native_agent_review_queue_integration') {
    cargo test @runtime --bin jueony-editor-native --features native-isolated-desktop-tests $filter -- --include-ignored --test-threads=1
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
cargo test @runtime --lib --features model-loopback-tests model_runtime -- --include-ignored --test-threads=1
```

PDF 메뉴에서는 승인된 발췌만 합성 공급자 요청으로 전달한다. PDF 취소, 채팅 전환, 같은 목적지의 모델 변경, 공급자·목적지 변경, 승인 중 원본 교체는 전송을 차단한다. 열린 HWP 원본과 선택하지 않은 PDF 원본의 바이트를 대조한다. 개인 자격증명과 외부 연결 없이 테스트한다.

최종 후보에서는 Windows GNU 1.93.1과 기존 고정 엔진 의존성으로 래퍼·라이브러리·테스트 바이너리를 다시 컴파일했다. 실제 검증은 `rustc --test` 빌드로 실행했다. 아래 로그는 `build/rhwp-wrap/`에 있다.

| 검사 | 결과 | 로그 SHA-256 |
| --- | --- | --- |
| 구조화 메뉴 및 WinHTTP | 1 통과 | `56b7622f64bf7885d43aca7b1e75f3291967406cc229d8a23d5d8f62b49a0e2e` |
| PDF 승인 및 채팅·모델 전환 | 1 통과 | `6c3b1190fa555f385acd0508d3b53aa01e0342a27258054c19e456a05a93f222` |
| 일반 모델 메뉴 | 1 통과 | `278ad10631b64eadb1e4c37e83414b7d32f3bbc2baaf56505e8d037e4b2d8534` |
| 도구 검토 큐 | 1 통과 | `3ed1667adb4b00ecd7b6531d2369db2dfef306153329f5b6fdcbcb8c61158e9d` |
| 모델 런타임과 PDF 발췌 직렬화 | 43 통과 | `3477b4ad70cbe56a721588331d9be5122ae71415e6d4c327a5135a57259f54b0` |
