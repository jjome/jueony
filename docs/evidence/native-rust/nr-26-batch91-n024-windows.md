# NR-20 N024 Google 계정 연결의 합성 Windows 검수

91차 고정 소스 `299779fad16194bb3b1eed798bfe5d096d5a30bf`, 트리 `6b03681ffa7886cffe2d3d3fd675645d8986c6d2`. Windows GNU 일반·격리 타입 검사와 `--lib --features model-loopback-tests` 독립 링크가 종료 0이었다. 아래 11개 exact는 각각 한 건을 실행했고 모두 종료 0이었다.

| 범위 | 통과 | 검증 |
| --- | ---: | --- |
| 데스크톱 콜백 | 5/5 | 등록·동의 사전 검사, PKCE, state 일치 및 단회 소비, 취소·시간 만료, Windows 난수와 실제 127.0.0.1 수신. |
| 등록별 DPAPI 저장 | 2/2 | 슬롯 분리, 늦은 세대·재사용·손상 거절, 기존 API 키 유지. |
| 토큰 교환과 재열기 | 3/3 | 주입한 합성 응답과 등록별 원자 저장, 잘못된 응답·취소·등록 변경의 무저장, 재열기 후 만료와 암호문 보존. |
| Gemini API 키 저장 대조 | 1/1 | 공급자 교차 복호화 거절 및 기존 슬롯 보존. |

검수 범위는 합성 인증과 폐기 저장소다. 등록된 실제 계정, 실제 브라우저 인증 및 Google TLS 교환, 제품 인증 메뉴와 갱신은 별도다. `build/nr26/preserved-batch91/n024-loopback/results.json`에 명령·출력 지문을 기록했다. SHA-256 `82c6ee57531761a7446ceb413d46fdf7f76643bb4cc0aa24ca49ee03d7bcd94c`. 합성 원본 62개와 이전 자료 963개의 지문이 실행 전후 일치했다. [같은 고정본의 앱 검수](nr-26-batch91-app-windows.md)
