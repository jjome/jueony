# NR-20/22 G011 · 로컬 인용 응답의 승인 시점

기준 `8ebaa5c5f17833cad27c9fa768597853f6855d37`. 정규 메뉴 1819의 기존 127.0.0.1 검증은 HWP/HWPX 승인 발췌, 미승인·교체·업무 변경의 무전송, 인증 헤더 없음과 리디렉션 차단을 확인했다. 호환 응답의 도구 혼합 거절과 64차의 별도 인용 편집 검증은 재사용한다. [제품 루프백](nr-22-g011-local-citation-e2e.md), [64차](nr-26-batch64-windows.md)

남은 제품 경계는 **시작한 요청을 기다리는 동안 업무 A→B→A로 돌아오는 경우**다. 응답을 표시하기 전의 검사는 업무·채팅 ID만 보므로 다시 돌아온 경우 이전 인용 답변을 표시할 수 있었다. 같은 개정까지 확인하는 기록 저장은 이미 이를 거절했다. 로컬 참고 발췌를 보낸 요청의 표시에도 승인 개정을 요구한다. 인용 없는 요청의 기존 ID 검사는 유지한다.

기존 정규 메뉴 표적에 합성 응답을 보류한 뒤 업무를 왕복하는 사례를 추가했다. 응답·채팅 저장 창을 열지 않고 상태 안내를 표시하며 문서·자료·업무 파일을 보존해야 한다. 기존 정상 인용 응답 저장과 정확한 목적지 검사가 대조군이다.

```powershell
& $testExe --exact window::window_model_agent_test::window_local_chat_test::native_local_reference_wire_rejects_stale_sources_and_keeps_roles_separate --include-ignored --test-threads=1 --nocapture
```

`git diff --check`를 통과했다. 이 후보의 Cargo·링크·HWND, 실제 계정·토큰·외부 호출은 수행하지 않았다.
