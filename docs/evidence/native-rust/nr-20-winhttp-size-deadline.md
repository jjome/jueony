# NR-20 WinHTTP 응답 크기와 기한 검증

기준 main `24905af8`을 통합한 커밋은 `5dd16032a1507ccbdf250259c193365051abb041`이다. 이 커밋의 Win32 바이너리는 네 공급자, 혼합 인용, 업무 모델 메뉴와 도구 검토 큐의 순차 재실행에서 7개 통과했다. 첫 실행은 검토 큐의 닫기 시나리오에서 모달 동작이 전달되지 않아 6개 통과·1개 실패였다. 두 로그는 각각 `build/rhwp-wrap/nr20-24905af8-win32-retest.log`와 `build/rhwp-wrap/nr20-24905af8-win32.log`다.

## 크기와 기한 분리

작업 17의 `f34a0f3a` 실행 기록에서 4초 예산의 대용량 검사만 묶음 실행 두 차례 `TimedOut`을 반환했고 단독 재실행은 2.56초에 통과했다. 현재 병합 소스의 동일한 4초 검사도 단독 실행에서 4.41초에 실패했고, 순차 묶음에서는 15개가 모두 통과했다. [기존 로컬 하니스](nr-20-openai-chat-wire.md)

WinHTTP 경로는 최대 8 KiB씩 읽고 콜백을 받을 때마다 요청 기한을 확인한다. 받은 본문이 2 MiB를 넘을 때 `ResponseTooLarge`를 반환한다. 따라서 4초 안에 그 지점에 도달하지 못하면 같은 응답도 `TimedOut`이 될 수 있다. 이번 관측은 기한과 크기 검사 사이의 순서를 확인한다. 콜백이 지연된 시스템 원인은 계측하지 않았다.

크기 검사는 합성 전송 예산만 15초로 두고, 별도 테스트는 같은 크기를 광고한 서버가 첫 바이트 뒤에서 멈출 때 2초 요청 기한과 소켓 정리를 검사한다. 제품의 60초 요청 기한, 읽기 청크와 2 MiB 제한은 그대로다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --features model-loopback-tests -- model_runtime::tests:: --include-ignored --test-threads=1 --nocapture
```

진단 전 로그는 `nr20-24905af8-size-isolated.log`, `nr20-24905af8-size-bundle.log`다. 로그와 빌드 출력은 `build/rhwp-wrap`에 있다.

Windows GNU 1.93.1의 `rustc --test`로 분리 검사 두 개와 전체 루프백 16개가 모두 통과했다. 완전한 대용량 응답은 단독에서 약 65 ms, 묶음에서 약 1.70초 후 `ResponseTooLarge`였다. 첫 바이트 뒤 멈춘 응답은 두 실행 모두 약 2.02초에 `TimedOut`이었고 연결과 콜백 버퍼를 해제했다. 로그는 `nr20-24905af8-size-diagnostic.log`와 `nr20-24905af8-size-bundle-retest.log`다.
