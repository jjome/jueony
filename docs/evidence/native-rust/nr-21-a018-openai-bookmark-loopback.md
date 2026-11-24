# NR-21 A018 OpenAI 점 책갈피 합성 wire 검증

기준은 `35045e6c4fad7d21a5883cfaa24563507a9c2a87`이다. 선행 [A018 내부 승인](nr-21-a018-point-bookmark-agent-approval.md)을 OpenAI Responses 형식의 별도 합성 호출로 검증했다.

## 연결 범위

- 격리 Win32 시험은 사용자가 정한 일반 본문 캐럿을 잡고 점 책갈피 전용 요청을 선택한다. 실제 OpenAI 요청 및 전송 확인 모달을 거치며 기존 기관 승인 검사에는 시험용 정책 경로만 제공한다. 요청에 캐럿 좌표, 문서 본문·이름·경로 또는 참고 자료가 추가되지 않는다.
- 격리 데스크톱과 루프백 테스트 기능이 함께 켜진 경우에만 `OpenAiResponses::generate_bookmark_loopback`을 사용할 수 있다. 이 함수는 내부에서 `127.0.0.1` 목적지만 구성한다. 등록하는 단일 함수는 `add_body_bookmark`이고 인수는 `slot: 0`과 문자열 `name`이다. 저장·스트리밍·병렬 호출은 끈다.
- 축소한 합성 Responses 봉투에서 완료된 함수 호출 하나만 받는다. 알 수 없는 필드, 경로·오프셋·다른 문서 지정, 복수 이름 또는 호출, 슬롯 1, 교체 도구명, 미완료 상태를 거절한다. 이 봉투는 실제 OpenAI 응답 메타데이터의 호환 계약으로 사용하지 않는다.
- 디코딩에 성공한 이름은 기존 `WindowState::review_agent_bookmark`에만 전달한다. 검토 창에 캡처한 위치와 이름을 표시하고, 승인 뒤 기존 원본 보호 및 동일 형식 사본 검사를 거쳐 편집한다. 승인 이후 캐럿이 바뀌면 적용하지 않는다. 정상 적용에서 한 번의 Undo와 명시 저장 후 독립 재열기를 확인한다.

기존 재작성 스키마, 기관 정책 구현, 다른 공급자, 제품 메뉴는 그대로다. 실제 계정·키·외부 호스트·사용자 프로필을 사용하지 않았으며, 실서비스 응답 구조와 제품 메뉴 연동, 전체 릴리스는 미검증이다.

## 재현

준비 엔진 `51a97fdb577378f1`의 패치 254개 이름과 SHA-256을 대조했다. Windows GNU Rust 1.93.1과 캐시를 사용해 `build/rhwp-wrap/n045-app/a018-wirebook-tests.exe`를 빌드하고 비활성 데스크톱에서 실행했다. Cargo로 동일 필터를 실행하는 예는 다음과 같다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/a018-wirebook-target'
Remove-Item Env:JUEONY_INSTITUTION_POLICY -ErrorAction SilentlyContinue
foreach ($filter in @('native_openai_bookmark_loopback_approval', 'native_institution_policy_guards_model_menu_dispatch', 'native_agent_point_bookmark_approval', 'native_openai_rewrite_wire_integration')) {
    cargo test --locked --offline -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --ignored --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

## 결과

두 형식에서 각각 14개 사례가 통과했다. 전송 거절과 정책 파일 부재 사례 모두 로컬 리스너 연결이 없었고, 나머지 요청은 지정한 별도 함수와 인수만 전송했다. 승인 전과 실패 시 문서 버전 및 파일 바이트를 유지했다. 정상 적용은 한 단계로 Undo됐고, 저장 후 재열기에서도 이름·위치와 본문 보존을 확인했다.

로그는 `build/rhwp-wrap/n045-app`에 있다.

| 로그 | 결과 | SHA-256 |
| --- | --- | --- |
| `a018-wirebook-app.log` | A018 OpenAI 합성 WinHTTP 28개 사례 통과 | `1788e393aa90aa855b1df8039208b8f4cbfef35f2a61c6fd481b277ecad2fec2` |
| `a018-wirebook-policy.log` | 기존 기관 정책 회귀 통과 | `188a8bfa04184fae082ae72c6ac462a88da744a3663e04e13d07a62825ca4273` |
| `a018-wirebook-internal.log` | 기존 내부 책갈피 승인 통과 | `747b14d60875b7588b2710e4d1068a81c4bb171dd820afcfc98398f0781b6158` |
| `a018-wirebook-rewrite.log` | 기존 OpenAI 본문 교체 통과 | `c06fe5e1a895bad6ca5f5bc4a85b657a6052d3a764ac448a414de73bdeb9263b` |
