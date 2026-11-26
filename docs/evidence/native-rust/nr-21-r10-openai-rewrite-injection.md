# NR-21 R10 OpenAI 본문 재작성의 구조화 호출 주입

기준 `eeec34dae418b18eb0ac3d5ddf527e07f8e87720`. 제품의 OpenAI 본문 재작성이 기존 창 라우터에서 `ModelJob::spawn_tool_rewrite_with`에 응답 콜백을 전달한다. 같은 포트를 사용하는 기존 메모리/WinHTTP 루프백 시험과 제품이 작업을 시작하는 지점을 공유한다. OpenAI 어댑터 생성과 `generate_body_tools` 실행은 종전과 같이 워커 콜백에서 일어나고 기존 60초 상수를 사용한다.

포트는 기존 `ModelSelection`, 승인된 프롬프트, `NetworkConsent`, 취소 상태로 요청을 구성하고 같은 OpenAI 응답 변형을 반환한다. 어댑터의 목적지 및 동의 확인, 요청·응답 형식, 키 소유권과 승인 큐·기록·취소를 바꾸지 않았다. G086 반복의 어댑터와 예산, 취소, 사용량 처리도 그대로다.

`ProviderPort::generate`는 일반 텍스트 결과이며 별도 승인 참고 데이터 전송을 지원한다. OpenAI 구조화 도구 응답을 이 포트에 그대로 넣으면 반환 의미가 달라지므로 기존 콜백을 사용했다. 다른 OpenAI 편집 명령은 명령별 로컬 대상과 성공 응답이 다르다. 해당 경로까지 옮길 때는 명령별 타입 및 원래 대상의 매핑을 보존할 포트 계약을 먼저 결정해야 한다. 이번에는 본문 재작성 하나만 분리했다.

## 검사와 재현

Windows GNU Rust 1.93.1 및 `035377f54` 검사 영수증의 오프라인 의존성·준비 엔진 `2d33cc40da36477e`(256패치)를 사용했다. 최초에 이전 편집기 라이브러리 RLIB를 재사용했을 때 현재 채팅 너비 API가 빠져 실패했다. 현재 작업트리 소스에서 일반 및 격리 라이브러리 메타데이터를 각각 다시 생성하고, 그 메타데이터를 참조해 일반 앱·R10·격리/루프백 앱을 검사했다. 명령 JSON 및 로그는 이 작업트리의 `build/r10-openai-port`에 있다. `check.ps1`은 기존 검수의 `isolated-lib-command.json` 및 `isolated-app-command.json`에서 의존성 인자를 재사용하고 현재 소스에 `--emit=metadata`로 컴파일한다.

동일 엔진과 오프라인 Cargo 환경에서 다음 표적으로 재현할 수 있다.

```powershell
$common = @('--offline', '--locked', '--jobs', '1', '--target', 'x86_64-pc-windows-gnu', '--manifest-path', 'apps/editor-native/Cargo.toml')
cargo check @common --bin jueony-editor-native
cargo check @common --test native_r10_context_boundary
cargo check @common --tests --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
```

기존 합성 회귀는 `r10_context_permission_and_review_lifetime`, `native_openai_rewrite_wire_integration`, `native_agent_candidate_menu_bounded_calls`다. 이번에는 링크나 실행, 계정 조회, 외부 요청을 수행하지 않았다.

최종 메타데이터 검사 종료 코드 및 로그 SHA-256

- lib-bin 0 40FF23FD1A868DCA4C11CE7CF9082B1D25EC473B97F3A66EADD80646B367F5CE
- lib-isolated 0 40FF23FD1A868DCA4C11CE7CF9082B1D25EC473B97F3A66EADD80646B367F5CE
- bin 0 B82637A948BDDFA2340EF11C0272851BD6A1AA3515C8D13228AF4800BC9E7902
- r10 0 6561BB90189E264C34450E065B41394AB16BBE03BEFA60A3853E1D709D447444
- isolated 0 69DCBFFF55E496A64DC731BECEA3BFC706520B2CC8211D59FA968D69C9A4FAC3
