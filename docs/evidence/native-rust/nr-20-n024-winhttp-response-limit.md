# NR-20 WinHTTP 응답 크기 제한 검수

98차 Windows GNU 검수의 소스는 `3836155156574bddea9a548d2747a9024eb3016d`, 트리는 `256d827cb5052b83e7c911a713fb6f6e0ea5b96c`다. 일반과 격리 앱의 전체 타입 검사, 격리 앱과 모델 라이브러리 링크가 통과했다.

- 모델 라이브러리의 `model_runtime::winhttp::response_body_tests::response_limit_rejects_overflow_before_growing_the_body`가 통과했다. 내부에 지정한 8 KiB 한도까지는 수신할 수 있고, 첫 조각 또는 다음 조각이 한도를 넘을 때 바이트를 추가하거나 벡터 용량을 늘리기 전에 거절했다. 실제 WinHTTP 요청 경로는 기존 2 MiB 한도를 전달한다. 시험 로그 SHA-256 `f7b7e4ee193241ababe7765a661db5bfe3e1d9c1e1080b92f6edcb9b19912da6`.
- 격리 Win32의 `native_claude_rewrite_winhttp_integration`이 로컬 합성 제공자로 통과했다. 모델 응답 처리와 승인 뒤 문서 편집을 확인했다. 표준 출력 SHA-256 `49a5c7d0112ee95e65b1e90623b2b1ec2bfab735a437c7984be9b0667413f175`.

이 범위는 WinHTTP 응답 처리다. 실제 브라우저 로그인과 계정 연결은 N024의 남은 구현이다.
