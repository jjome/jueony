# NR-22 G011 · 로컬 채팅 작업자

기준 `b19d6ce4ead7e4aafc498d932f569420f4b31a10`. [로컬 어댑터 근거](nr-22-g011-openai-compatible-loopback.md)의 고정 주소와 전송 계약을 재사용한다.

`ModelJob::spawn_local_text`는 현재 업무·채팅·모델·포트에 대한 일회성 `ChatModelApproval`을 소비하고, 설정된 기관 정책 확인을 거쳐 기존 모델 작업자에서 텍스트 요청을 시작한다. 요청 데이터는 질문과 선택된 인용이다. API 키를 받지 않으며 성공 결과는 `ModelOutput::Text`로만 전달한다. 기존 작업자의 취소와 시간 제한을 사용한다.

다음 통합 단계는 Win32 제공자 메뉴, 포트·모델 입력, 정확한 목적지와 선택 발췌의 검토, 채팅 송신 분기다. 호출자는 대화상자 종료 후 실제 활성 채팅·설정과 탭·자료의 수명을 재검증해서 현재 설정과 승인 자료를 제공해야 한다. 작업자의 어댑터는 그 뒤 모델·목적지 인용 바인딩을 재확인한다. 이 단계에서 앱 HWND나 문서 편집 흐름은 실행하지 않는다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features model-loopback-tests -- local_text_worker_rejects_stale_chat_or_port_before_spawn --test-threads=1
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --bin jueony-editor-native --features model-loopback-tests -- local_text_worker_returns_only_text_and_cancels_in_flight --ignored --test-threads=1
```

실행은 폐기 프로필과 임의 할당된 두 개의 `127.0.0.1` 포트만 사용한다. 업무·채팅·포트 불일치는 작업 시작 전 거절되어야 한다. 로컬 서버에서 실제 요청의 인증 헤더 부재, 정확한 질문·경로, 텍스트 결과, 응답 대기 중 취소를 확인한다. 인용 및 307 미추적은 기존 어댑터 시험 근거를 인용한다.

기존 준비 엔진 Windows GNU 캐시로 제품 테스트 바이너리를 `--no-run` 빌드했다. 첫 빌드에서 정책 오류의 `io::Error` 변환을 바로잡은 뒤 통과했다. 허용된 로컬 소켓 환경에서 바이너리를 직접 실행해 `model_job::tests::` 3건과 별도 루프백 1건이 통과했다. `build/nr22-g011-local-worker/worker-localhost.log`의 SHA-256은 `5bf439f2dfb0d06b3aa86322c1709c694d92933d5dedf6a367ec3a7390926997`이다.
