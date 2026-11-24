# NR-11 / NR-21 A009 제품 AI 전송 경계 검증

기준은 `94eb875f8a6369c415cccccee62f87e9c9fe0ec3`, 준비 엔진은 `14adbbf83c779371`(255패치)이다.

제품과 동일한 OpenAI Responses 모델 제한, 기관 전송 정책과 Win32 전송 동의 창을 합성 WinHTTP 연결에서 사용한다. 고정 문구만 전송한다. 스타일 ID, 새 이름, 문서 경로와 참조 목록은 앱이 보유한다. 응답은 `rename_paragraph_style` 호출 한 건과 정수 슬롯 0을 요구하며 이름·스타일 ID·문서 및 추가 필드를 거절한다. 편집 적용은 별도의 Win32 확인이 승인된 뒤 사본을 저장·재열고 앱에서 한 번 실행한다.

현재 연결은 테스트 전용이다. 출시 진입점에는 앱의 이름 입력 후 로컬 사본 사전 검증, 활성 탭에 묶인 승인 객체, 기존 제품 승인 큐 소비가 남아 있다. 메뉴 ID를 신규 배정하지 않았다.

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- native_openai_a009_style_rename_winhttp native_openai_a043_line_numbers_winhttp --ignored --nocapture --test-threads=1
```

로그는 `build/rhwp-wrap/a009-wire.log`다. 외부 모델과 실계정은 사용하지 않는다.

모의 WinHTTP 2건 통과. A009와 A043 모두에서 전송 동의, 정책 미설정 시 연결 차단, 유효하지 않은 슬롯·추가 필드·중복 호출 거절을 확인했다. A009의 HWP/HWPX 사본 재열기와 단일 Undo도 통과했다. 같은 테스트 바이너리로 `native_paragraph_style_rename win32_menu_ids_match --nocapture --test-threads=1`를 실행해 수동 입력과 전역 메뉴 ID 검사도 2건 통과했다. 추가 로그는 `build/rhwp-wrap/a009-wire-manual.log`다.
